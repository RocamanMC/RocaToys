use crate::config::ModuleConfig;
use crate::module::{
    HotkeyDef, ModuleKind, ModuleMeta, OptionDef, OptionKind, OptionValue, RocaModule,
};
use std::process::Command;

/// Registro central de utilidades de RocaToys.
/// Añadir un módulo nuevo = añadir 1 línea aquí.
pub fn register_all() -> Vec<Box<dyn RocaModule>> {
    vec![
        Box::new(RocartesModule),
        Box::new(ColorPickerModule),
        Box::new(RocaPinModule),
        Box::new(VmPasteModule),
        Box::new(PlainPasteModule),
        Box::new(ImageResizerModule),
        Box::new(FileLocksmithModule),
        Box::new(BatchRenameModule),
    ]
}

fn sibling_exe(name: &str) -> std::path::PathBuf {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(name)));
    if let Some(p) = beside.filter(|p| p.exists()) {
        return p;
    }
    let release = std::path::PathBuf::from(r"E:\anti\RocaToys\target\release").join(name);
    if release.exists() {
        return release;
    }
    std::path::PathBuf::from(name)
}

pub fn find_module<'a>(
    modules: &'a [Box<dyn RocaModule>],
    id: &str,
) -> Option<&'a Box<dyn RocaModule>> {
    modules.iter().find(|m| m.meta().id == id)
}

// ---------------------------------------------------------------------------
// 1. Rocartes (externo: lanza E:\anti\RocaToys\rocartes\target\release\Rocartes.exe)
// ---------------------------------------------------------------------------
struct RocartesModule;

impl RocaModule for RocartesModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "rocartes",
            name: "Rocartes",
            description: "Capturas de pantalla con tiradores, OCR, lupa y selector de color.",
            category: "Captura y color",
            kind: ModuleKind::External,
            enabled_by_default: true,
            ready: true,
        }
    }

    fn hotkey_defs(&self) -> &'static [HotkeyDef] {
        &[
            HotkeyDef {
                id: "capture_menu",
                label: "Captura con menú",
                default_shortcut: "Impr Pant",
            },
            HotkeyDef {
                id: "capture_quick",
                label: "Captura rápida",
                default_shortcut: "Ctrl+Alt+S",
            },
        ]
    }

    fn run(&self, action: &str, _cfg: &ModuleConfig) -> Result<String, String> {
        let local_exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("Rocartes.exe")));
        let exe = local_exe
            .filter(|p| p.exists())
            .unwrap_or_else(|| std::path::PathBuf::from(r"E:\anti\RocaToys\rocartes\target\release\Rocartes.exe"));
        let mut cmd = Command::new(exe);
        match action {
            "settings" => {
                cmd.arg("--settings");
            }
            "capture_quick" => {
                cmd.arg("--capture-quick-once");
            }
            _ => {
                cmd.arg("--capture-once");
            }
        }
        cmd.spawn()
            .map_err(|e| format!("No se pudo lanzar Rocartes.exe: {e}"))?;
        Ok("Rocartes abierto".to_owned())
    }
}

// ---------------------------------------------------------------------------
// 2. RocaPin (externo: lanza rocapin.exe — Always on Top con auto-restauración)
// ---------------------------------------------------------------------------
struct RocaPinModule;

impl RocaModule for RocaPinModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "rocapin",
            name: "RocaPin",
            description: "Always on Top mejorado con auto-restauración y modo semitransparente.",
            category: "Ventanas",
            kind: ModuleKind::External,
            enabled_by_default: true,
            ready: true,
        }
    }

    fn hotkey_defs(&self) -> &'static [HotkeyDef] {
        &[HotkeyDef {
            id: "toggle_pin",
            label: "Fijar / desfijar ventana",
            default_shortcut: "Ctrl+Win+T",
        }]
    }

    fn option_defs(&self) -> Vec<OptionDef> {
        vec![OptionDef {
            id: "auto_restore",
            label: "Auto-restaurar si pierde Always on Top",
            kind: OptionKind::Toggle,
            default_value: OptionValue::Bool(true),
        }]
    }

    fn run(&self, _action: &str, _cfg: &ModuleConfig) -> Result<String, String> {
        let exe = sibling_exe("RocaPin.exe");
        let exe = if exe.exists() {
            exe
        } else {
            std::path::PathBuf::from(r"E:\anti\RocaToys\crates\rocapin\target\release\RocaPin.exe")
        };
        Command::new(exe)
            .spawn()
            .map_err(|e| format!("No se pudo lanzar RocaPin.exe: {e}"))?;
        Ok("RocaPin abierto".to_owned())
    }
}

// ---------------------------------------------------------------------------
// 3. VM Paste (funcional: invoca escribir-en-vm.ps1 en segundo plano)
// ---------------------------------------------------------------------------
struct VmPasteModule;

impl RocaModule for VmPasteModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "vm-paste",
            name: "VM Paste",
            description: "Pega texto del portapapeles en VMs usando scancodes IBM Set-1 (ISO ES).",
            category: "Portapapeles",
            kind: ModuleKind::Native,
            enabled_by_default: true,
            ready: true,
        }
    }

    fn hotkey_defs(&self) -> &'static [HotkeyDef] {
        &[HotkeyDef {
            id: "paste_vm",
            label: "Pegar en máquina virtual",
            default_shortcut: "Ctrl+Alt+V",
        }]
    }

    fn option_defs(&self) -> Vec<OptionDef> {
        vec![
            OptionDef {
                id: "countdown_s",
                label: "Cuenta atrás antes de escribir",
                kind: OptionKind::Stepper { min: 0, max: 15, step: 1, unit: " s" },
                default_value: OptionValue::Int(4),
            },
            OptionDef {
                id: "delay_ms",
                label: "Retardo entre teclas",
                kind: OptionKind::Stepper { min: 10, max: 120, step: 5, unit: " ms" },
                default_value: OptionValue::Int(45),
            },
            OptionDef {
                id: "line_delay_ms",
                label: "Pausa tras salto de línea",
                kind: OptionKind::Stepper { min: 0, max: 600, step: 25, unit: " ms" },
                default_value: OptionValue::Int(200),
            },
        ]
    }

    fn run(&self, _action: &str, cfg: &ModuleConfig) -> Result<String, String> {
        let secs = cfg
            .options
            .get("countdown_s")
            .and_then(|v| v.as_i64())
            .unwrap_or(4)
            .max(0) as u64;
        let delay = cfg
            .options
            .get("delay_ms")
            .and_then(|v| v.as_i64())
            .unwrap_or(45)
            .max(0) as u64;
        let line_delay = cfg
            .options
            .get("line_delay_ms")
            .and_then(|v| v.as_i64())
            .unwrap_or(200)
            .max(0) as u64;
        crate::vm_paste::paste_clipboard_async(secs, delay, line_delay)
    }
}

// ---------------------------------------------------------------------------
// 4. Pegar como texto sin formato (funcional en Win32 puro)
// ---------------------------------------------------------------------------
struct PlainPasteModule;

impl RocaModule for PlainPasteModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "plain-paste",
            name: "Pegar sin formato",
            description: "Limpia HTML y estilos del portapapeles y pega solo texto plano.",
            category: "Portapapeles",
            kind: ModuleKind::Native,
            enabled_by_default: true,
            ready: true,
        }
    }

    fn hotkey_defs(&self) -> &'static [HotkeyDef] {
        &[HotkeyDef {
            id: "paste_plain",
            label: "Pegar texto limpio",
            default_shortcut: "Ctrl+Shift+Alt+V",
        }]
    }

    fn run(&self, _action: &str, _cfg: &ModuleConfig) -> Result<String, String> {
        paste_plain_text()?;
        Ok("Texto pegado sin formato".to_owned())
    }
}

fn paste_plain_text() -> Result<(), String> {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        KEYEVENTF_KEYUP, VK_CONTROL, VK_V, keybd_event,
    };

    const CF_UNICODETEXT: u32 = 13;

    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return Err("No se pudo abrir el portapapeles".to_owned());
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        let text = if !handle.is_null() {
            let ptr = GlobalLock(handle) as *const u16;
            if ptr.is_null() {
                None
            } else {
                let mut len = 0usize;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let out = String::from_utf16_lossy(slice);
                GlobalUnlock(handle);
                Some(out)
            }
        } else {
            None
        };

        if let Some(text) = text {
            EmptyClipboard();
            let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = wide.len() * 2;
            let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if !mem.is_null() {
                let dst = GlobalLock(mem) as *mut u16;
                if !dst.is_null() {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                    GlobalUnlock(mem);
                    SetClipboardData(CF_UNICODETEXT, mem);
                }
            }
        }
        CloseClipboard();

        // Pequeña pausa para asegurar que se liberan modificadores y enviar Ctrl+V
        std::thread::sleep(std::time::Duration::from_millis(60));
        keybd_event(VK_CONTROL as u8, 0, 0, 0);
        keybd_event(b'V', 0, 0, 0);
        keybd_event(VK_V as u8, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_CONTROL as u8, 0, KEYEVENTF_KEYUP, 0);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 5. Image Resizer + Conversor (pendiente Fase 5)
// ---------------------------------------------------------------------------
struct ImageResizerModule;

impl RocaModule for ImageResizerModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "image-resizer",
            name: "Image Resizer",
            description: "Redimensiona, comprime y convierte en lote (PNG, JPG, WEBP, AVIF).",
            category: "Archivos",
            kind: ModuleKind::Native,
            enabled_by_default: true,
            ready: false,
        }
    }
}

// ---------------------------------------------------------------------------
// 6. Desbloqueador ("¿Qué bloquea esto?" — externo: RocaLocksmith.exe)
// ---------------------------------------------------------------------------
struct FileLocksmithModule;

impl RocaModule for FileLocksmithModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "file-locksmith",
            name: "Desbloqueador",
            description: "¿Qué bloquea esto? Muestra qué proceso retiene un archivo o carpeta y lo cierra.",
            category: "Archivos",
            kind: ModuleKind::External,
            enabled_by_default: true,
            ready: true,
        }
    }

    fn run(&self, _action: &str, _cfg: &ModuleConfig) -> Result<String, String> {
        let exe = sibling_exe("RocaLocksmith.exe");
        Command::new(exe)
            .spawn()
            .map_err(|e| format!("No se pudo lanzar RocaLocksmith.exe: {e}"))?;
        Ok("Desbloqueador abierto".to_owned())
    }
}

// ---------------------------------------------------------------------------
// 7. Color Picker directo (externo: RocaColor.exe)
// ---------------------------------------------------------------------------
struct ColorPickerModule;

impl RocaModule for ColorPickerModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "color-picker",
            name: "Color Picker",
            description: "Lupa y cuentagotas directo. Copia HEX, RGB, HSL y Tailwind con historial.",
            category: "Captura y color",
            kind: ModuleKind::External,
            enabled_by_default: true,
            ready: true,
        }
    }

    fn hotkey_defs(&self) -> &'static [HotkeyDef] {
        &[HotkeyDef {
            id: "pick_color",
            label: "Abrir lupa de color",
            default_shortcut: "Ctrl+Alt+C",
        }]
    }

    fn run(&self, action: &str, _cfg: &ModuleConfig) -> Result<String, String> {
        let exe = sibling_exe("RocaColor.exe");
        let mut cmd = Command::new(exe);
        if action == "history" {
            cmd.arg("--history");
        }
        cmd.spawn()
            .map_err(|e| format!("No se pudo lanzar RocaColor.exe: {e}"))?;
        Ok("Color Picker abierto".to_owned())
    }
}

// ---------------------------------------------------------------------------
// 8. Renombrador en lote (externo: RocaRename.exe)
// ---------------------------------------------------------------------------
struct BatchRenameModule;

impl RocaModule for BatchRenameModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "batch-rename",
            name: "Renombrador en lote",
            description: "Numera, busca/reemplaza y limpia varios archivos con vista previa y deshacer.",
            category: "Archivos",
            kind: ModuleKind::External,
            enabled_by_default: true,
            ready: true,
        }
    }

    fn run(&self, _action: &str, _cfg: &ModuleConfig) -> Result<String, String> {
        let exe = sibling_exe("RocaRename.exe");
        Command::new(exe)
            .spawn()
            .map_err(|e| format!("No se pudo lanzar RocaRename.exe: {e}"))?;
        Ok("Renombrador abierto".to_owned())
    }
}
