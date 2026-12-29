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
        Box::new(RocaConverterModule),
        Box::new(FileLocksmithModule),
        Box::new(BatchRenameModule),
        Box::new(PeekModule),
        Box::new(RocaTraductorModule),
        Box::new(RocaMonitorModule),
    ]
}

fn sibling_exe(name: &str) -> std::path::PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let beside = dir.join(name);
            if beside.exists() {
                return beside;
            }
        }
    }
    #[cfg(debug_assertions)]
    {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..");
        for rel in [
            format!("dist/{name}"),
            format!("target/release/{name}"),
            format!("rocartes/target/release/{name}"),
            format!("crates/rocapin/target/release/{name}"),
        ] {
            let candidate = root.join(rel);
            if candidate.exists() {
                return candidate;
            }
        }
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
// 1. Rocartes (externo: lanza Rocartes.exe junto a RocaToys.exe)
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
        let exe = sibling_exe("Rocartes.exe");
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
// 2. RocaPin (nativo integrado dentro de RocaToys.exe)
// ---------------------------------------------------------------------------
struct RocaPinModule;

impl RocaModule for RocaPinModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "rocapin",
            name: "RocaPin",
            description: "Always on Top mejorado con auto-restauración, bordes y efectos integrados.",
            category: "Ventanas",
            kind: ModuleKind::Native,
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

    fn run(&self, _action: &str, _cfg: &ModuleConfig) -> Result<String, String> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_APP};
        const PIN_TOGGLE_MSG: u32 = WM_APP + 3;
        let cls: Vec<u16> = "RocaToys.TrayWindow\0".encode_utf16().collect();
        unsafe {
            let hwnd = FindWindowW(cls.as_ptr(), std::ptr::null());
            if !hwnd.is_null() {
                PostMessageW(hwnd, PIN_TOGGLE_MSG, 0, 0);
                return Ok("Ventana fijada / desfijada".to_owned());
            }
        }
        Err("RocaToys no está ejecutándose en la bandeja".to_owned())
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
// 5. RocaConverter (externo: RocaConverter.exe)
// ---------------------------------------------------------------------------
struct RocaConverterModule;

impl RocaModule for RocaConverterModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "roca-converter",
            name: "RocaConverter",
            description: "Conversor universal (imagen, audio, vídeo, PDF, MD, Office) y redimensionador.",
            category: "Archivos",
            kind: ModuleKind::External,
            enabled_by_default: true,
            ready: true,
        }
    }

    fn run(&self, _action: &str, _cfg: &ModuleConfig) -> Result<String, String> {
        let exe = sibling_exe("RocaConverter.exe");
        Command::new(exe)
            .spawn()
            .map_err(|e| format!("No se pudo lanzar RocaConverter.exe: {e}"))?;
        Ok("RocaConverter abierto".to_owned())
    }
}

// ---------------------------------------------------------------------------
// 6. Desbloqueador ("¿Qué bloquea esto?" — integrado en RocaToys.exe --locksmith)
// ---------------------------------------------------------------------------
struct FileLocksmithModule;

impl RocaModule for FileLocksmithModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "file-locksmith",
            name: "Desbloqueador",
            description: "¿Qué bloquea esto? Muestra qué proceso retiene un archivo o carpeta y lo cierra.",
            category: "Archivos",
            kind: ModuleKind::Native,
            enabled_by_default: true,
            ready: true,
        }
    }

    fn run(&self, _action: &str, _cfg: &ModuleConfig) -> Result<String, String> {
        let exe = std::env::current_exe()
            .map_err(|e| format!("No se pudo resolver RocaToys.exe: {e}"))?;
        Command::new(exe)
            .arg("--locksmith")
            .spawn()
            .map_err(|e| format!("No se pudo abrir Desbloqueador: {e}"))?;
        Ok("Desbloqueador abierto".to_owned())
    }
}

// ---------------------------------------------------------------------------
// 7. Color Picker directo (integrado en RocaToys.exe --color)
// ---------------------------------------------------------------------------
struct ColorPickerModule;

impl RocaModule for ColorPickerModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "color-picker",
            name: "Color Picker",
            description: "Lupa y cuentagotas directo. Copia HEX, RGB, HSL y Tailwind con historial.",
            category: "Captura y color",
            kind: ModuleKind::Native,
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
        let exe = std::env::current_exe()
            .map_err(|e| format!("No se pudo resolver RocaToys.exe: {e}"))?;
        let mut cmd = Command::new(exe);
        cmd.arg("--color");
        if action == "history" {
            cmd.arg("--history");
        }
        cmd.spawn()
            .map_err(|e| format!("No se pudo abrir Color Picker: {e}"))?;
        Ok("Color Picker abierto".to_owned())
    }
}

// ---------------------------------------------------------------------------
// 8. Renombrador en lote (integrado en RocaToys.exe --rename)
// ---------------------------------------------------------------------------
struct BatchRenameModule;

impl RocaModule for BatchRenameModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "batch-rename",
            name: "Renombrador en lote",
            description: "Numera, busca/reemplaza y limpia varios archivos con vista previa y deshacer.",
            category: "Archivos",
            kind: ModuleKind::Native,
            enabled_by_default: true,
            ready: true,
        }
    }

    fn run(&self, _action: &str, _cfg: &ModuleConfig) -> Result<String, String> {
        let exe = std::env::current_exe()
            .map_err(|e| format!("No se pudo resolver RocaToys.exe: {e}"))?;
        Command::new(exe)
            .arg("--rename")
            .spawn()
            .map_err(|e| format!("No se pudo abrir Renombrador: {e}"))?;
        Ok("Renombrador abierto".to_owned())
    }
}

// ---------------------------------------------------------------------------
// 9. Peek (vista rápida nativa dentro de RocaToys.exe --peek)
// ---------------------------------------------------------------------------
struct PeekModule;

impl RocaModule for PeekModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "peek",
            name: "Peek",
            description: "Vista rápida de archivos seleccionados en el Explorador (imágenes, texto, código).",
            category: "Archivos",
            kind: ModuleKind::Native,
            enabled_by_default: true,
            ready: true,
        }
    }

    fn hotkey_defs(&self) -> &'static [HotkeyDef] {
        &[HotkeyDef {
            id: "toggle_peek",
            label: "Vista rápida del archivo seleccionado",
            default_shortcut: "Ctrl+Espacio",
        }]
    }

    fn run(&self, _action: &str, _cfg: &ModuleConfig) -> Result<String, String> {
        let exe = std::env::current_exe()
            .map_err(|e| format!("No se pudo resolver RocaToys.exe: {e}"))?;
        let mut cmd = Command::new(exe);
        cmd.arg("--peek");
        // Capturamos la selección del Explorador AHORA (antes de lanzar el proceso hijo
        // y que pueda cambiar el foco).
        if let Some(selected) = grab_explorer_selection() {
            cmd.arg(selected);
        }
        cmd.spawn()
            .map_err(|e| format!("No se pudo abrir Peek: {e}"))?;
        Ok("Peek abierto".to_owned())
    }
}

// ---------------------------------------------------------------------------
// 10. RocaTraductor (externo on-demand: RocaTraductor.exe en dist\)
// ---------------------------------------------------------------------------
struct RocaTraductorModule;

impl RocaModule for RocaTraductorModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "rocatraductor",
            name: "RocaTraductor",
            description: "Traducción de pantalla in-situ (con modo en vivo), recorte OCR y selección.",
            category: "Captura y color",
            kind: ModuleKind::External,
            enabled_by_default: true,
            ready: true,
        }
    }

    fn hotkey_defs(&self) -> &'static [HotkeyDef] {
        &[
            HotkeyDef {
                id: "insitu",
                label: "Traducción in-situ (pantalla)",
                default_shortcut: "Ctrl+Alt+W",
            },
            HotkeyDef {
                id: "snip",
                label: "Recorte OCR y traducir",
                default_shortcut: "Ctrl+Alt+T",
            },
            HotkeyDef {
                id: "selection",
                label: "Traducir selección",
                default_shortcut: "Ctrl+Alt+D",
            },
        ]
    }

    fn run(&self, action: &str, _cfg: &ModuleConfig) -> Result<String, String> {
        let exe = sibling_exe("RocaTraductor.exe");
        let mut cmd = Command::new(exe);
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let dir = std::path::PathBuf::from(appdata).join("RocaToys");
            let _ = std::fs::create_dir_all(&dir);
            cmd.arg("--config").arg(dir.join("rocatraductor.json"));
        }
        match action {
            "insitu" => {
                cmd.arg("--insitu-once");
            }
            "snip" => {
                cmd.arg("--snip-once");
            }
            "selection" => {
                cmd.arg("--translate-selection-once");
            }
            "settings" | "show" | "ui" | _ => {
                cmd.arg("--show");
            }
        }
        cmd.spawn()
            .map_err(|e| format!("No se pudo lanzar RocaTraductor.exe: {e}"))?;
        Ok("RocaTraductor abierto".to_owned())
    }
}

// ---------------------------------------------------------------------------
// 11. RocaMonitor (nativo integrado dentro de RocaToys.exe)
// ---------------------------------------------------------------------------
struct RocaMonitorModule;

impl RocaModule for RocaMonitorModule {
    fn meta(&self) -> ModuleMeta {
        ModuleMeta {
            id: "rocamonitor",
            name: "RocaMonitor",
            description: "Monitor ligero de CPU, RAM y GPU en tiempo real con panel y alertas.",
            category: "Sistema",
            kind: ModuleKind::Native,
            enabled_by_default: true,
            ready: true,
        }
    }

    fn run(&self, action: &str, _cfg: &ModuleConfig) -> Result<String, String> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_APP};
        const MONITOR_DASHBOARD_MSG: u32 = WM_APP + 4;
        const MONITOR_SETTINGS_MSG: u32 = WM_APP + 5;
        let msg = if action == "settings" {
            MONITOR_SETTINGS_MSG
        } else {
            MONITOR_DASHBOARD_MSG
        };
        let cls: Vec<u16> = "RocaToys.TrayWindow\0".encode_utf16().collect();
        unsafe {
            let hwnd = FindWindowW(cls.as_ptr(), std::ptr::null());
            if !hwnd.is_null() {
                PostMessageW(hwnd, msg, 0, 0);
                return Ok("Panel de RocaMonitor abierto".to_owned());
            }
        }
        Err("RocaToys no está ejecutándose en la bandeja".to_owned())
    }
}

fn grab_explorer_selection() -> Option<String> {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let fg = unsafe { GetForegroundWindow() };
    let mut class_buf = [0u16; 128];
    let len = unsafe { GetClassNameW(fg, class_buf.as_mut_ptr(), class_buf.len() as i32) };
    let class_name = if len > 0 {
        String::from_utf16_lossy(&class_buf[..len as usize])
    } else {
        String::new()
    };

    if !matches!(class_name.as_str(), "CabinetWClass" | "ExploreWClass") {
        return None;
    }
    let hwnd_val = fg as isize;
    let script = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
         $shell = New-Object -ComObject Shell.Application; \
         foreach ($w in $shell.Windows()) {{ \
           if ([int64]$w.HWND -eq {hwnd_val}) {{ \
             $sel = $w.Document.SelectedItems(); \
             if ($sel -and $sel.Count -gt 0) {{ Write-Output $sel.Item(0).Path; break }} \
           }} \
         }}"
    );
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if text.is_empty() { None } else { Some(text) }
}
