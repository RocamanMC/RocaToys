pub mod config;
pub mod hotkey;
pub mod module;
pub mod registry;
pub mod startup;
pub mod vm_paste;

pub use config::{ModuleConfig, RocaConfig, ThemeMode};
pub use hotkey::{Hotkey, parse_hotkey, format_hotkey};
pub use module::{HotkeyDef, ModuleKind, ModuleMeta, OptionDef, OptionKind, OptionValue, RocaModule};
pub use registry::{register_all, find_module};
