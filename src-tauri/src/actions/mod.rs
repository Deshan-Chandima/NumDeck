use crate::audio::AudioEngine;
use crate::config::ActionConfig;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledAppInfo {
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub args: Option<String>,
}

#[cfg(windows)]
#[derive(Debug, Clone)]
struct ResolvedShortcut {
    target_path: String,
    args: Option<String>,
    working_dir: Option<String>,
}

/// Resolves a Windows `.lnk` shortcut using native COM `IShellLinkW` + `IPersistFile`
/// to extract the real `.exe` path, launch arguments, and working directory.
#[cfg(windows)]
fn resolve_lnk_shortcut(lnk_path: &Path) -> Option<ResolvedShortcut> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
    use windows::Win32::System::Com::{
        CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    let wide_path: Vec<u16> = OsStr::new(lnk_path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let shell_link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let persist_file: IPersistFile = shell_link.cast().ok()?;
        persist_file
            .Load(PCWSTR(wide_path.as_ptr()), STGM_READ)
            .ok()?;

        let mut target_buf = [0u16; 1024];
        let mut find_data = WIN32_FIND_DATAW::default();
        if shell_link
            .GetPath(&mut target_buf, &mut find_data, 0)
            .is_err()
        {
            return None;
        }
        let target_len = target_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(target_buf.len());
        let target_path = String::from_utf16_lossy(&target_buf[..target_len])
            .trim()
            .to_string();
        if target_path.is_empty() {
            return None;
        }

        let mut args_buf = [0u16; 1024];
        let args = if shell_link.GetArguments(&mut args_buf).is_ok() {
            let len = args_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(args_buf.len());
            let s = String::from_utf16_lossy(&args_buf[..len])
                .trim()
                .to_string();
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        } else {
            None
        };

        let mut dir_buf = [0u16; 1024];
        let working_dir = if shell_link.GetWorkingDirectory(&mut dir_buf).is_ok() {
            let len = dir_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(dir_buf.len());
            let s = String::from_utf16_lossy(&dir_buf[..len])
                .trim()
                .to_string();
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        } else {
            None
        };

        Some(ResolvedShortcut {
            target_path,
            args,
            working_dir,
        })
    }
}

/// Scans Windows Start Menu shortcut folders and resolves `.lnk` shortcuts to
/// their real `.exe` targets + arguments so users can pick any installed app
/// cleanly without hunting for paths.
pub fn list_installed_apps() -> Vec<InstalledAppInfo> {
    #[cfg(windows)]
    {
        use windows::Win32::System::Com::{
            CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
        };

        let com_hr =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };

        let mut roots = Vec::new();
        if let Ok(appdata) = std::env::var("APPDATA") {
            roots.push(Path::new(&appdata).join("Microsoft\\Windows\\Start Menu\\Programs"));
        }
        if let Ok(progdata) = std::env::var("ProgramData") {
            roots.push(Path::new(&progdata).join("Microsoft\\Windows\\Start Menu\\Programs"));
        }

        let mut seen = HashSet::new();
        let mut apps = Vec::new();

        fn walk_dir(dir: &Path, seen: &mut HashSet<String>, out: &mut Vec<InstalledAppInfo>) {
            let entries = match fs::read_dir(dir) {
                Ok(e) => e,
                Err(_) => return,
            };

            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk_dir(&path, seen, out);
                    continue;
                }

                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_lowercase());
                if !matches!(ext.as_deref(), Some("lnk") | Some("url")) {
                    continue;
                }

                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let name = stem.trim().to_string();
                if name.is_empty() {
                    continue;
                }

                let lower = name.to_ascii_lowercase();
                if lower.contains("uninstall")
                    || lower.contains("readme")
                    || lower.contains("license")
                    || lower.contains("release notes")
                    || lower.starts_with("help")
                    || lower.ends_with(" help")
                {
                    continue;
                }

                if seen.insert(lower) {
                    // Prefer the resolved real `.exe` target + arguments when available,
                    // falling back to the `.lnk`/`.url` path for UWP/Store/web shortcuts.
                    let resolved = if ext.as_deref() == Some("lnk") {
                        resolve_lnk_shortcut(&path)
                            .filter(|r| Path::new(&r.target_path).exists())
                    } else {
                        None
                    };

                    if let Some(r) = resolved {
                        out.push(InstalledAppInfo {
                            name,
                            path: r.target_path,
                            args: r.args,
                        });
                    } else if let Some(path_str) = path.to_str() {
                        out.push(InstalledAppInfo {
                            name,
                            path: path_str.to_string(),
                            args: None,
                        });
                    }
                }
            }
        }

        for root in roots {
            if root.exists() {
                walk_dir(&root, &mut seen, &mut apps);
            }
        }

        if com_hr.is_ok() {
            unsafe { CoUninitialize() };
        }

        apps.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
        apps
    }

    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Executes an action asynchronously on a background thread so the keyboard
/// hook dispatcher and UI thread are never blocked.
pub fn execute_action_async<F>(
    action: ActionConfig,
    audio: AudioEngine,
    primary_device: Option<String>,
    secondary_device: Option<String>,
    on_complete: F,
) where
    F: FnOnce(Result<(), String>) + Send + 'static,
{
    thread::spawn(move || {
        let res = execute_action(&action, &audio, primary_device, secondary_device);
        if let Err(ref err) = res {
            eprintln!("NumDeck action error: {err}");
        }
        on_complete(res);
    });
}

pub fn execute_action(
    action: &ActionConfig,
    audio: &AudioEngine,
    primary_device: Option<String>,
    secondary_device: Option<String>,
) -> Result<(), String> {
    match action {
        ActionConfig::Sound { path, volume } => {
            audio.play_sound(path, *volume, primary_device, secondary_device)
        }
        ActionConfig::App { target, args } => launch_app(target, args.as_deref()),
        ActionConfig::Script {
            command,
            working_dir,
        } => run_script_silently(command, working_dir.as_deref()),
        ActionConfig::Hotkey { keys } => simulate_hotkey(keys),
    }
}

fn launch_app(target: &str, args: Option<&str>) -> Result<(), String> {
    let trimmed = target.trim().trim_matches('"').trim();
    if trimmed.is_empty() {
        return Err("App target is empty".into());
    }

    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::System::Com::{
            CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
        };
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::{
            AllowSetForegroundWindow, ASFW_ANY, SW_SHOWNORMAL,
        };

        fn to_wide_null(s: &str) -> Vec<u16> {
            OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
        }

        // ShellExecuteW requires COM initialized on the calling thread to resolve
        // `.lnk` shortcuts and Shell extensions reliably from background threads.
        let com_hr =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };

        // If target is a `.lnk` shortcut whose target `.exe` exists on disk, resolve it
        // directly so stale/deleted WorkingDirectories (common in auto-updating Electron/
        // Squirrel apps like FACEIT or Discord) never prevent the app from starting.
        let mut launch_target = trimmed.to_string();
        let mut launch_args: Option<String> = args
            .map(str::trim)
            .filter(|a| !a.is_empty())
            .map(|s| s.to_string());
        let mut launch_dir: Option<String> = None;

        let lower = trimmed.to_ascii_lowercase();
        if lower.ends_with(".lnk") {
            if let Some(resolved) = resolve_lnk_shortcut(Path::new(trimmed)) {
                let target_path = Path::new(&resolved.target_path);
                if target_path.exists() {
                    launch_target = resolved.target_path.clone();
                    if launch_args.is_none() {
                        launch_args = resolved.args;
                    }
                    // Use the shortcut's WorkingDirectory ONLY if it still exists on disk;
                    // otherwise fall back to the `.exe`'s parent folder.
                    launch_dir = resolved
                        .working_dir
                        .filter(|d| Path::new(d).exists())
                        .or_else(|| {
                            target_path
                                .parent()
                                .filter(|p| p.exists())
                                .and_then(|p| p.to_str())
                                .map(|s| s.to_string())
                        });
                }
            }
        } else if !lower.ends_with(".url")
            && !lower.starts_with("http://")
            && !lower.starts_with("https://")
        {
            launch_dir = Path::new(&launch_target)
                .parent()
                .filter(|p| !p.as_os_str().is_empty() && p.exists())
                .and_then(|p| p.to_str())
                .map(|s| s.to_string());
        }

        let verb_w = to_wide_null("open");
        let file_w = to_wide_null(&launch_target);
        let args_w = launch_args.as_deref().map(to_wide_null);
        let dir_w = launch_dir.as_deref().map(to_wide_null);

        // Allow the launched app or browser (e.g. Chrome) to come to the foreground
        // instead of opening behind the currently focused window.
        unsafe {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
        }

        let result = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(verb_w.as_ptr()),
                PCWSTR(file_w.as_ptr()),
                args_w
                    .as_ref()
                    .map(|v| PCWSTR(v.as_ptr()))
                    .unwrap_or(PCWSTR::null()),
                dir_w
                    .as_ref()
                    .map(|v| PCWSTR(v.as_ptr()))
                    .unwrap_or(PCWSTR::null()),
                SW_SHOWNORMAL,
            )
        };

        if com_hr.is_ok() {
            unsafe { CoUninitialize() };
        }

        // ShellExecuteW returns an HINSTANCE > 32 on success.
        if (result.0 as isize) <= 32 {
            return Err(format!(
                "Windows ShellExecuteW failed (code {}) for '{launch_target}'",
                result.0 as isize
            ));
        }
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = args;
        Err("App launching is only supported on Windows".into())
    }
}

fn run_script_silently(command: &str, working_dir: Option<&str>) -> Result<(), String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Err("Script command is empty".into());
    }

    #[cfg(windows)]
    {
        let path = Path::new(trimmed);
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());

        let mut cmd = match ext.as_deref() {
            Some("ps1") if path.exists() => {
                let mut c = Command::new("powershell.exe");
                c.args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-WindowStyle",
                    "Hidden",
                    "-File",
                    trimmed,
                ]);
                c
            }
            Some("py") if path.exists() => {
                let mut c = Command::new("python");
                c.arg(trimmed);
                c
            }
            Some("bat") | Some("cmd") if path.exists() => {
                let mut c = Command::new("cmd.exe");
                c.args(["/C", trimmed]);
                c
            }
            _ => {
                let mut c = Command::new("cmd.exe");
                c.args(["/C", trimmed]);
                c
            }
        };

        if let Some(dir) = working_dir {
            let d = dir.trim();
            if !d.is_empty() {
                cmd.current_dir(d);
            }
        }

        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn()
            .map_err(|e| format!("Failed to execute script '{trimmed}': {e}"))?;
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = (working_dir, Path::new(trimmed));
        Err("Silent script execution is only supported on Windows".into())
    }
}

#[cfg(windows)]
fn simulate_hotkey(combo: &str) -> Result<(), String> {
    use std::mem::size_of;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
        KEYEVENTF_KEYUP, VIRTUAL_KEY,
    };

    let vks = parse_hotkey_tokens(combo)?;
    if vks.is_empty() {
        return Err("Hotkey combination is empty".into());
    }

    let mut inputs: Vec<INPUT> = Vec::with_capacity(vks.len() * 2);

    // Press all keys in order.
    for &vk in &vks {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: 0,
                    dwFlags: KEYBD_EVENT_FLAGS(0),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }

    // Release all keys in reverse order.
    for &vk in vks.iter().rev() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }

    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        return Err(format!(
            "SendInput only dispatched {sent}/{} events",
            inputs.len()
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
fn simulate_hotkey(_combo: &str) -> Result<(), String> {
    Err("Hotkey simulation is only supported on Windows".into())
}

#[cfg(windows)]
fn parse_hotkey_tokens(combo: &str) -> Result<Vec<u16>, String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;

    let mut vks = Vec::new();
    for raw_token in combo.split('+') {
        let token = raw_token.trim().to_ascii_uppercase();
        if token.is_empty() {
            continue;
        }
        let vk: u16 = match token.as_str() {
            "CTRL" | "CONTROL" | "LCTRL" => VK_CONTROL.0,
            "RCTRL" => VK_RCONTROL.0,
            "SHIFT" | "LSHIFT" => VK_SHIFT.0,
            "RSHIFT" => VK_RSHIFT.0,
            "ALT" | "LALT" => VK_MENU.0,
            "RALT" => VK_RMENU.0,
            "WIN" | "LWIN" | "SUPER" | "META" => VK_LWIN.0,
            "RWIN" => VK_RWIN.0,
            "ENTER" | "RETURN" => VK_RETURN.0,
            "ESC" | "ESCAPE" => VK_ESCAPE.0,
            "SPACE" | "SPACEBAR" => VK_SPACE.0,
            "TAB" => VK_TAB.0,
            "BACKSPACE" | "BS" => VK_BACK.0,
            "DELETE" | "DEL" => VK_DELETE.0,
            "INSERT" | "INS" => VK_INSERT.0,
            "HOME" => VK_HOME.0,
            "END" => VK_END.0,
            "PAGEUP" | "PGUP" => VK_PRIOR.0,
            "PAGEDOWN" | "PGDN" => VK_NEXT.0,
            "UP" => VK_UP.0,
            "DOWN" => VK_DOWN.0,
            "LEFT" => VK_LEFT.0,
            "RIGHT" => VK_RIGHT.0,
            "PRINTSCREEN" | "PRTSC" => VK_SNAPSHOT.0,
            "MEDIAPLAYPAUSE" | "PLAYPAUSE" => VK_MEDIA_PLAY_PAUSE.0,
            "MEDIANEXT" | "NEXTTRACK" => VK_MEDIA_NEXT_TRACK.0,
            "MEDIAPREV" | "PREVTRACK" => VK_MEDIA_PREV_TRACK.0,
            "MEDIASTOP" => VK_MEDIA_STOP.0,
            "VOLUMEMUTE" | "MUTE" => VK_VOLUME_MUTE.0,
            "VOLUMEUP" | "VOLUP" => VK_VOLUME_UP.0,
            "VOLUMEDOWN" | "VOLDOWN" => VK_VOLUME_DOWN.0,
            "F1" => VK_F1.0,
            "F2" => VK_F2.0,
            "F3" => VK_F3.0,
            "F4" => VK_F4.0,
            "F5" => VK_F5.0,
            "F6" => VK_F6.0,
            "F7" => VK_F7.0,
            "F8" => VK_F8.0,
            "F9" => VK_F9.0,
            "F10" => VK_F10.0,
            "F11" => VK_F11.0,
            "F12" => VK_F12.0,
            "F13" => VK_F13.0,
            "F14" => VK_F14.0,
            "F15" => VK_F15.0,
            "F16" => VK_F16.0,
            "F17" => VK_F17.0,
            "F18" => VK_F18.0,
            "F19" => VK_F19.0,
            "F20" => VK_F20.0,
            "F21" => VK_F21.0,
            "F22" => VK_F22.0,
            "F23" => VK_F23.0,
            "F24" => VK_F24.0,
            single if single.len() == 1 => {
                let b = single.as_bytes()[0];
                if b.is_ascii_alphanumeric() {
                    b as u16
                } else {
                    return Err(format!("Unsupported hotkey token: '{raw_token}'"));
                }
            }
            _ => return Err(format!("Unknown hotkey token: '{raw_token}'")),
        };
        vks.push(vk);
    }

    Ok(vks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_apps_resolve_real_executables() {
        let apps = list_installed_apps();
        assert!(!apps.is_empty(), "Expected at least one installed app on Windows");
        let exe_count = apps
            .iter()
            .filter(|a| a.path.to_ascii_lowercase().ends_with(".exe"))
            .count();
        assert!(exe_count > 0, "Expected .lnk shortcuts to resolve to .exe paths");
        for app in apps.iter().filter(|a| {
            let n = a.name.to_ascii_lowercase();
            n.contains("faceit") || n.contains("discord") || n.contains("antigravity")
        }) {
            println!("Resolved app: {} => {} (args: {:?})", app.name, app.path, app.args);
        }
    }
}
