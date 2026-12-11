use crate::hook::{DeckTriggerMode, NumpadKey};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::RwLock;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ActionConfig {
    Sound {
        path: String,
        #[serde(default = "default_volume")]
        volume: u8,
    },
    App {
        target: String,
        #[serde(default)]
        args: Option<String>,
    },
    Script {
        command: String,
        #[serde(default)]
        working_dir: Option<String>,
    },
    Hotkey {
        keys: String,
    },
}

fn default_volume() -> u8 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ButtonConfig {
    pub key: NumpadKey,
    pub label: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default = "default_color")]
    pub color: String,
    pub action: ActionConfig,
}

fn default_color() -> String {
    "#6366f1".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeckPage {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub buttons: HashMap<NumpadKey, ButtonConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_trigger_mode")]
    pub trigger_mode: DeckTriggerMode,
    #[serde(default)]
    pub primary_audio_device: Option<String>,
    #[serde(default)]
    pub secondary_audio_device: Option<String>,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default = "default_true")]
    pub notifications_enabled: bool,
}

fn default_trigger_mode() -> DeckTriggerMode {
    DeckTriggerMode::NumlockOn
}

fn default_true() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            trigger_mode: DeckTriggerMode::NumlockOn,
            primary_audio_device: None,
            secondary_audio_device: None,
            autostart: false,
            notifications_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub active_page_index: usize,
    #[serde(default)]
    pub settings: AppSettings,
    #[serde(default)]
    pub pages: Vec<DeckPage>,
}

fn default_version() -> u32 {
    1
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut media_buttons = HashMap::new();
        media_buttons.insert(
            NumpadKey::Numpad5,
            ButtonConfig {
                key: NumpadKey::Numpad5,
                label: "Play / Pause".into(),
                icon: "⏯️".into(),
                color: "#10b981".into(),
                action: ActionConfig::Hotkey {
                    keys: "MediaPlayPause".into(),
                },
            },
        );
        media_buttons.insert(
            NumpadKey::Numpad4,
            ButtonConfig {
                key: NumpadKey::Numpad4,
                label: "Prev Track".into(),
                icon: "⏮️".into(),
                color: "#3b82f6".into(),
                action: ActionConfig::Hotkey {
                    keys: "MediaPrev".into(),
                },
            },
        );
        media_buttons.insert(
            NumpadKey::Numpad6,
            ButtonConfig {
                key: NumpadKey::Numpad6,
                label: "Next Track".into(),
                icon: "⏭️".into(),
                color: "#3b82f6".into(),
                action: ActionConfig::Hotkey {
                    keys: "MediaNext".into(),
                },
            },
        );
        media_buttons.insert(
            NumpadKey::Numpad0,
            ButtonConfig {
                key: NumpadKey::Numpad0,
                label: "Mute Audio".into(),
                icon: "🔇".into(),
                color: "#ef4444".into(),
                action: ActionConfig::Hotkey {
                    keys: "VolumeMute".into(),
                },
            },
        );

        Self {
            version: 1,
            active_page_index: 0,
            settings: AppSettings::default(),
            pages: vec![
                DeckPage {
                    id: "page-soundboard".into(),
                    name: "Soundboard".into(),
                    buttons: HashMap::new(),
                },
                DeckPage {
                    id: "page-devtools".into(),
                    name: "Dev Tools".into(),
                    buttons: HashMap::new(),
                },
                DeckPage {
                    id: "page-media".into(),
                    name: "Media Controls".into(),
                    buttons: media_buttons,
                },
            ],
        }
    }
}

fn generate_page_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("page-{nanos:x}")
}

pub struct ConfigStore {
    path: PathBuf,
    state: RwLock<AppConfig>,
}

impl ConfigStore {
    pub fn load_or_init(app_data_dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&app_data_dir)
            .map_err(|e| format!("Failed to create app data directory: {e}"))?;

        let path = app_data_dir.join("config.json");
        let config = if path.exists() {
            match fs::read_to_string(&path) {
                Ok(raw) => serde_json::from_str::<AppConfig>(&raw).unwrap_or_default(),
                Err(_) => AppConfig::default(),
            }
        } else {
            AppConfig::default()
        };

        let store = Self {
            path,
            state: RwLock::new(config),
        };
        store.ensure_valid_and_save()?;
        Ok(store)
    }

    fn persist(path: &PathBuf, cfg: &AppConfig) -> Result<(), String> {
        let json = serde_json::to_string_pretty(cfg)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, &json).map_err(|e| format!("Failed to write temp config: {e}"))?;
        if fs::rename(&tmp_path, path).is_err() {
            fs::write(path, &json).map_err(|e| format!("Failed to write config: {e}"))?;
            let _ = fs::remove_file(&tmp_path);
        }
        Ok(())
    }

    fn ensure_valid_and_save(&self) -> Result<(), String> {
        let mut cfg = self.state.write().map_err(|_| "Config lock poisoned")?;
        if cfg.pages.is_empty() {
            cfg.pages.push(DeckPage {
                id: generate_page_id(),
                name: "Default".into(),
                buttons: HashMap::new(),
            });
        }
        if cfg.active_page_index >= cfg.pages.len() {
            cfg.active_page_index = 0;
        }
        Self::persist(&self.path, &cfg)
    }

    pub fn snapshot(&self) -> AppConfig {
        self.state
            .read()
            .map(|c| c.clone())
            .unwrap_or_else(|_| AppConfig::default())
    }

    pub fn active_button(&self, key: NumpadKey) -> Option<ButtonConfig> {
        let cfg = self.state.read().ok()?;
        let page = cfg.pages.get(cfg.active_page_index)?;
        page.buttons.get(&key).cloned()
    }

    pub fn audio_devices(&self) -> (Option<String>, Option<String>) {
        self.state
            .read()
            .map(|c| {
                (
                    c.settings.primary_audio_device.clone(),
                    c.settings.secondary_audio_device.clone(),
                )
            })
            .unwrap_or((None, None))
    }

    pub fn update_settings(&self, settings: AppSettings) -> Result<AppConfig, String> {
        let mut cfg = self.state.write().map_err(|_| "Config lock poisoned")?;
        cfg.settings = settings;
        Self::persist(&self.path, &cfg)?;
        Ok(cfg.clone())
    }

    pub fn set_active_page(&self, index: usize) -> Result<AppConfig, String> {
        let mut cfg = self.state.write().map_err(|_| "Config lock poisoned")?;
        if index >= cfg.pages.len() {
            return Err("Page index out of bounds".into());
        }
        cfg.active_page_index = index;
        Self::persist(&self.path, &cfg)?;
        Ok(cfg.clone())
    }

    pub fn cycle_page(&self, delta: isize) -> Result<(usize, String, AppConfig), String> {
        let mut cfg = self.state.write().map_err(|_| "Config lock poisoned")?;
        let len = cfg.pages.len();
        if len == 0 {
            return Err("No pages available".into());
        }
        let next = ((cfg.active_page_index as isize + delta).rem_euclid(len as isize)) as usize;
        cfg.active_page_index = next;
        let name = cfg.pages[next].name.clone();
        Self::persist(&self.path, &cfg)?;
        Ok((next, name, cfg.clone()))
    }

    pub fn add_page(&self, name: String) -> Result<AppConfig, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Page name cannot be empty".into());
        }
        let mut cfg = self.state.write().map_err(|_| "Config lock poisoned")?;
        cfg.pages.push(DeckPage {
            id: generate_page_id(),
            name: trimmed.to_string(),
            buttons: HashMap::new(),
        });
        cfg.active_page_index = cfg.pages.len() - 1;
        Self::persist(&self.path, &cfg)?;
        Ok(cfg.clone())
    }

    pub fn rename_page(&self, page_id: &str, new_name: String) -> Result<AppConfig, String> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err("Page name cannot be empty".into());
        }
        let mut cfg = self.state.write().map_err(|_| "Config lock poisoned")?;
        let page = cfg
            .pages
            .iter_mut()
            .find(|p| p.id == page_id)
            .ok_or_else(|| "Page not found".to_string())?;
        page.name = trimmed.to_string();
        Self::persist(&self.path, &cfg)?;
        Ok(cfg.clone())
    }

    pub fn delete_page(&self, page_id: &str) -> Result<AppConfig, String> {
        let mut cfg = self.state.write().map_err(|_| "Config lock poisoned")?;
        if cfg.pages.len() <= 1 {
            return Err("Cannot delete the last remaining page".into());
        }
        let idx = cfg
            .pages
            .iter()
            .position(|p| p.id == page_id)
            .ok_or_else(|| "Page not found".to_string())?;
        cfg.pages.remove(idx);
        if cfg.active_page_index >= cfg.pages.len() {
            cfg.active_page_index = cfg.pages.len() - 1;
        }
        Self::persist(&self.path, &cfg)?;
        Ok(cfg.clone())
    }

    pub fn reorder_pages(&self, ordered_ids: Vec<String>) -> Result<AppConfig, String> {
        let mut cfg = self.state.write().map_err(|_| "Config lock poisoned")?;
        let active_id = cfg
            .pages
            .get(cfg.active_page_index)
            .map(|p| p.id.clone());

        let mut remaining: HashMap<String, DeckPage> = cfg
            .pages
            .drain(..)
            .map(|p| (p.id.clone(), p))
            .collect();

        let mut reordered = Vec::with_capacity(remaining.len());
        for id in ordered_ids {
            if let Some(page) = remaining.remove(&id) {
                reordered.push(page);
            }
        }
        for (_, page) in remaining {
            reordered.push(page);
        }

        cfg.pages = reordered;
        if let Some(aid) = active_id {
            if let Some(pos) = cfg.pages.iter().position(|p| p.id == aid) {
                cfg.active_page_index = pos;
            }
        }
        Self::persist(&self.path, &cfg)?;
        Ok(cfg.clone())
    }

    pub fn upsert_button(&self, page_id: &str, button: ButtonConfig) -> Result<AppConfig, String> {
        let mut cfg = self.state.write().map_err(|_| "Config lock poisoned")?;
        let page = cfg
            .pages
            .iter_mut()
            .find(|p| p.id == page_id)
            .ok_or_else(|| "Page not found".to_string())?;
        page.buttons.insert(button.key, button);
        Self::persist(&self.path, &cfg)?;
        Ok(cfg.clone())
    }

    pub fn clear_button(&self, page_id: &str, key: NumpadKey) -> Result<AppConfig, String> {
        let mut cfg = self.state.write().map_err(|_| "Config lock poisoned")?;
        let page = cfg
            .pages
            .iter_mut()
            .find(|p| p.id == page_id)
            .ok_or_else(|| "Page not found".to_string())?;
        page.buttons.remove(&key);
        Self::persist(&self.path, &cfg)?;
        Ok(cfg.clone())
    }
}
