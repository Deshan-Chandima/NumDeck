use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::{cpal, Decoder, OutputStream, Sink};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Cursor;
use std::sync::{Arc, Barrier, Mutex, Weak};
use std::thread;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

#[derive(Clone, Default)]
pub struct AudioEngine {
    active_sinks: Arc<Mutex<Vec<Weak<Sink>>>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        Self {
            active_sinks: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn list_output_devices() -> Vec<AudioDeviceInfo> {
        let host = cpal::default_host();
        let default_name = host
            .default_output_device()
            .and_then(|d| d.name().ok());

        let mut devices = Vec::new();
        if let Ok(iter) = host.output_devices() {
            for dev in iter {
                if let Ok(name) = dev.name() {
                    let is_default = default_name.as_deref() == Some(name.as_str());
                    devices.push(AudioDeviceInfo { name, is_default });
                }
            }
        }
        devices
    }

    fn resolve_device(name: Option<&str>) -> Option<cpal::Device> {
        let host = cpal::default_host();
        match name {
            Some(target) if !target.trim().is_empty() && target != "default" => {
                if let Ok(mut iter) = host.output_devices() {
                    if let Some(found) = iter.find(|d| d.name().ok().as_deref() == Some(target)) {
                        return Some(found);
                    }
                }
                host.default_output_device()
            }
            _ => host.default_output_device(),
        }
    }

    /// Plays a local audio file (MP3, WAV, OGG) synchronously to the primary
    /// device and (optionally) a secondary device (e.g. VB-Audio Virtual Cable).
    pub fn play_sound(
        &self,
        file_path: &str,
        volume_percent: u8,
        primary_device: Option<String>,
        secondary_device: Option<String>,
    ) -> Result<(), String> {
        let raw_bytes = fs::read(file_path)
            .map_err(|e| format!("Failed to read audio file '{file_path}': {e}"))?;
        let data: Arc<[u8]> = Arc::from(raw_bytes);
        let volume = (volume_percent.min(100) as f32) / 100.0;

        // Build target list: primary always plays; secondary plays if set and distinct.
        let mut targets: Vec<Option<String>> = vec![primary_device.clone()];
        if let Some(sec) = secondary_device {
            let sec_trimmed = sec.trim().to_string();
            let is_same = primary_device
                .as_deref()
                .map(|p| p == sec_trimmed)
                .unwrap_or(false);
            if !sec_trimmed.is_empty() && sec_trimmed != "none" && !is_same {
                targets.push(Some(sec_trimmed));
            }
        }

        let barrier = if targets.len() > 1 {
            Some(Arc::new(Barrier::new(targets.len())))
        } else {
            None
        };

        for target_name in targets {
            let data_clone = Arc::clone(&data);
            let sinks_clone = Arc::clone(&self.active_sinks);
            let barrier_clone = barrier.clone();

            thread::spawn(move || {
                let device = match Self::resolve_device(target_name.as_deref()) {
                    Some(d) => d,
                    None => {
                        if let Some(b) = barrier_clone {
                            b.wait();
                        }
                        eprintln!("NumDeck audio: no output device available");
                        return;
                    }
                };

                let (_stream, stream_handle) = match OutputStream::try_from_device(&device) {
                    Ok(pair) => pair,
                    Err(err) => {
                        if let Some(b) = barrier_clone {
                            b.wait();
                        }
                        eprintln!("NumDeck audio: failed to open output stream: {err}");
                        return;
                    }
                };

                let source = match Decoder::new(Cursor::new(data_clone)) {
                    Ok(src) => src,
                    Err(err) => {
                        if let Some(b) = barrier_clone {
                            b.wait();
                        }
                        eprintln!("NumDeck audio: failed to decode audio: {err}");
                        return;
                    }
                };

                let sink = match Sink::try_new(&stream_handle) {
                    Ok(s) => Arc::new(s),
                    Err(err) => {
                        if let Some(b) = barrier_clone {
                            b.wait();
                        }
                        eprintln!("NumDeck audio: failed to create sink: {err}");
                        return;
                    }
                };

                sink.set_volume(volume);
                sink.pause();
                sink.append(source);

                if let Ok(mut guard) = sinks_clone.lock() {
                    guard.retain(|w| w.strong_count() > 0);
                    guard.push(Arc::downgrade(&sink));
                }

                // Synchronize playback start across primary + secondary devices.
                if let Some(b) = barrier_clone {
                    b.wait();
                }

                sink.play();
                sink.sleep_until_end();
            });
        }

        Ok(())
    }

    /// Immediately stops all currently playing sounds across all output devices.
    pub fn stop_all(&self) {
        if let Ok(mut guard) = self.active_sinks.lock() {
            for weak in guard.drain(..) {
                if let Some(sink) = weak.upgrade() {
                    sink.stop();
                }
            }
        }
    }
}
