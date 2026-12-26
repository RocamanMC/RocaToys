use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Rocartes,
    Classic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModuleConfig {
    pub enabled: bool,
    #[serde(default)]
    pub hotkeys: BTreeMap<String, String>,
    #[serde(default)]
    pub options: BTreeMap<String, serde_json::Value>,
}

impl Default for ModuleConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            hotkeys: BTreeMap::new(),
            options: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RocaConfig {
    #[serde(default = "default_true")]
    pub start_with_windows: bool,
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default)]
    pub modules: BTreeMap<String, ModuleConfig>,
}

fn default_true() -> bool {
    true
}

impl Default for RocaConfig {
    fn default() -> Self {
        Self {
            start_with_windows: true,
            theme: ThemeMode::Rocartes,
            modules: BTreeMap::new(),
        }
    }
}

impl RocaConfig {
    pub fn config_dir() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("RocaToys")
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let dir = Self::config_dir();
        std::fs::create_dir_all(&dir)?;
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let tmp = dir.join("config.json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(tmp, Self::config_path())?;
        Ok(())
    }

    /// Asegura que todos los módulos registrados tengan su entrada en `config.modules`
    /// con sus valores por defecto (todos activados por defecto).
    pub fn sync_with_registry(&mut self, modules: &[Box<dyn crate::RocaModule>]) -> bool {
        let mut changed = false;
        for m in modules {
            let meta = m.meta();
            let entry = self.modules.entry(meta.id.to_owned()).or_insert_with(|| {
                changed = true;
                ModuleConfig {
                    enabled: meta.enabled_by_default,
                    hotkeys: BTreeMap::new(),
                    options: BTreeMap::new(),
                }
            });
            for hk in m.hotkey_defs() {
                entry.hotkeys.entry(hk.id.to_owned()).or_insert_with(|| {
                    changed = true;
                    hk.default_shortcut.to_owned()
                });
            }
            for opt in m.option_defs() {
                entry.options.entry(opt.id.to_owned()).or_insert_with(|| {
                    changed = true;
                    opt.default_value.to_json()
                });
            }
        }
        changed
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.modules.get(id).map(|m| m.enabled).unwrap_or(true)
    }

    pub fn hotkey(&self, module_id: &str, hotkey_id: &str) -> Option<String> {
        self.modules
            .get(module_id)
            .and_then(|m| m.hotkeys.get(hotkey_id))
            .cloned()
            .filter(|s| !s.trim().is_empty())
    }
}
