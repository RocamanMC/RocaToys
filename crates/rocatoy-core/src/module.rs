use crate::config::ModuleConfig;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleKind {
    /// Vive dentro de RocaToys.exe (cero procesos extra).
    Native,
    /// Lanza un ejecutable externo (por ejemplo Rocartes.exe).
    External,
}

#[derive(Clone, Copy, Debug)]
pub struct ModuleMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    pub kind: ModuleKind,
    pub enabled_by_default: bool,
    pub ready: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct HotkeyDef {
    pub id: &'static str,
    pub label: &'static str,
    pub default_shortcut: &'static str,
}

#[derive(Clone, Debug)]
pub enum OptionValue {
    Bool(bool),
    Int(i64),
    Text(String),
}

impl OptionValue {
    pub fn to_json(&self) -> Value {
        match self {
            OptionValue::Bool(v) => Value::Bool(*v),
            OptionValue::Int(v) => Value::from(*v),
            OptionValue::Text(v) => Value::String(v.clone()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum OptionKind {
    Toggle,
    Stepper { min: i64, max: i64, step: i64, unit: &'static str },
    Text,
}

#[derive(Clone, Debug)]
pub struct OptionDef {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: OptionKind,
    pub default_value: OptionValue,
}

/// Contrato único para todas las utilidades de RocaToys.
/// Para añadir una utilidad nueva:
/// 1. Implementa `RocaModule`.
/// 2. Añade 1 línea en `registry::register_all()`.
/// La UI de Ajustes, el System Tray y `config.json` la incorporan automáticamente.
pub trait RocaModule: Send + Sync {
    fn meta(&self) -> ModuleMeta;

    fn hotkey_defs(&self) -> &'static [HotkeyDef] {
        &[]
    }

    fn option_defs(&self) -> Vec<OptionDef> {
        Vec::new()
    }

    /// Se llama cuando el módulo se activa al arrancar o desde el switch.
    fn on_start(&self, _cfg: &ModuleConfig) {}

    /// Se llama cuando el módulo se desactiva o RocaToys se cierra.
    fn on_stop(&self) {}

    /// Acción principal al pulsar un atajo, "Ejecutar" en Ajustes o desde el Tray/RocaHub.
    fn run(&self, _action: &str, _cfg: &ModuleConfig) -> Result<String, String> {
        Ok(format!("{} ejecutado", self.meta().name))
    }
}
