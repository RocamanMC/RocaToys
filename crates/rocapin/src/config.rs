use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

fn default_border_effect() -> String {
    "static".to_string()
}

fn default_border_color_2() -> String {
    "#065F46".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Tecla modificadora: "ctrl+alt", "ctrl+shift", "alt+shift", "win+alt"
    pub hotkey_modifiers: String,
    /// Tecla principal (ej: "T", "P", "Space")
    pub hotkey_key: String,
    /// Intervalo de vigilancia en milisegundos
    pub watch_interval_ms: u32,
    /// Opacidad por defecto en modo semitransparente (0..255)
    pub default_opacity: u8,
    /// Restaurar automáticamente si se minimiza
    pub auto_restore_minimized: bool,
    /// Reaplicar TOPMOST si lo pierde
    pub auto_reapply_topmost: bool,
    /// Mostrar recuadro verde alrededor de las ventanas fijadas
    pub show_border: bool,
    /// Reproducir sonido al fijar/desfijar
    pub sound_enabled: bool,
    /// Color del recuadro ("green", "blue", "red", "purple", "orange" o "#RRGGBB")
    pub border_color: String,
    /// Segundo color para degradados ("#RRGGBB" o preset)
    #[serde(default = "default_border_color_2")]
    pub border_color_2: String,
    /// Grosor del recuadro en píxeles (2..6)
    pub border_thickness: i32,
    /// Efecto del recuadro ("static", "pulse", "gradient", "rainbow", "wave")
    #[serde(default = "default_border_effect")]
    pub border_effect: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hotkey_modifiers: "ctrl+alt".to_string(),
            hotkey_key: "T".to_string(),
            watch_interval_ms: 16,
            default_opacity: 200,
            auto_restore_minimized: true,
            auto_reapply_topmost: true,
            show_border: true,
            sound_enabled: true,
            border_color: "green".to_string(),
            border_color_2: default_border_color_2(),
            border_thickness: 3,
            border_effect: default_border_effect(),
        }
    }
}

impl Config {
    pub fn config_path() -> PathBuf {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let dir = PathBuf::from(appdata).join("RocaToys");
            let _ = fs::create_dir_all(&dir);
            return dir.join("rocapin.json");
        }
        let mut path = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
        path.set_file_name("rocapin.config.json");
        path
    }

    pub fn load_or_create() -> Self {
        let path = Self::config_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<Config>(&content) {
                return cfg;
            }
        }
        let cfg = Self::default();
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> Result<(), std::io::Error> {
        let path = Self::config_path();
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)
    }
}
