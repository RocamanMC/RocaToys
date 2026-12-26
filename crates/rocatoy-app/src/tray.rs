use rocatoy_core::{ModuleConfig, RocaConfig, RocaModule, parse_hotkey, register_all, startup};
use std::cell::RefCell;
use std::process::Command;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetMessageW, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, LoadIconW,
    LoadImageW, MF_CHECKED, MF_ENABLED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG,
    PostMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP, WM_CONTEXTMENU,
    WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK, WM_NULL, WM_RBUTTONUP, WNDCLASSW,
};

const TRAY_MSG: u32 = WM_APP + 1;
pub const RELOAD_MSG: u32 = WM_APP + 2;
pub const CLASS_NAME: &str = "RocaToys.TrayWindow";

const CMD_SETTINGS: usize = 1;
const CMD_STARTUP: usize = 2;
const CMD_QUIT: usize = 3;
const CMD_RUN_BASE: usize = 100;
const CMD_TOGGLE_BASE: usize = 200;

struct HotkeyBinding {
    id: i32,
    module_idx: usize,
    hotkey_id: &'static str,
}

struct TrayState {
    hwnd: HWND,
    modules: Vec<Box<dyn RocaModule>>,
    cfg: RocaConfig,
    bindings: Vec<HotkeyBinding>,
}

thread_local! {
    static STATE: RefCell<Option<TrayState>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn notify_reload() {
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
    let cls = wide(CLASS_NAME);
    unsafe {
        let hwnd = FindWindowW(cls.as_ptr(), null());
        if !hwnd.is_null() {
            PostMessageW(hwnd, RELOAD_MSG, 0, 0);
        }
    }
}

fn open_settings() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).arg("--settings").spawn();
    }
}

fn unregister_all(state: &mut TrayState) {
    for b in state.bindings.drain(..) {
        unsafe { UnregisterHotKey(state.hwnd, b.id) };
    }
}

fn apply_config(state: &mut TrayState) {
    unregister_all(state);
    let mut next_id = 1i32;
    for (idx, m) in state.modules.iter().enumerate() {
        let meta = m.meta();
        let mcfg = state.cfg.modules.get(meta.id).cloned().unwrap_or_default();
        if !mcfg.enabled {
            m.on_stop();
            continue;
        }
        m.on_start(&mcfg);
        for hk in m.hotkey_defs() {
            let Some(raw) = mcfg.hotkeys.get(hk.id) else {
                continue;
            };
            let Some(parsed) = parse_hotkey(raw) else {
                continue;
            };
            let id = next_id;
            next_id += 1;
            let ok = unsafe {
                RegisterHotKey(state.hwnd, id, parsed.mods | MOD_NOREPEAT, parsed.vk)
            } != 0;
            if ok {
                state.bindings.push(HotkeyBinding {
                    id,
                    module_idx: idx,
                    hotkey_id: hk.id,
                });
            }
        }
    }
}

fn show_menu(hwnd: HWND) {
    let items: Vec<(usize, String, bool, bool)> = STATE.with(|cell| {
        let guard = cell.borrow();
        let Some(state) = guard.as_ref() else {
            return Vec::new();
        };
        state
            .modules
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let meta = m.meta();
                let enabled = state.cfg.is_enabled(meta.id);
                (i, meta.name.to_owned(), enabled, meta.ready)
            })
            .collect()
    });

    unsafe {
        let menu = CreatePopupMenu();
        let settings_label = wide("Ajustes de RocaToys…");
        AppendMenuW(menu, MF_STRING, CMD_SETTINGS, settings_label.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());

        for (i, name, enabled, ready) in &items {
            let suffix = if *ready { "" } else { " (próximamente)" };
            let label = wide(&format!("{name}{suffix}"));
            let flags = MF_STRING
                | if *enabled { MF_CHECKED } else { MF_UNCHECKED }
                | if *ready { MF_ENABLED } else { MF_GRAYED };
            AppendMenuW(menu, flags, CMD_TOGGLE_BASE + *i, label.as_ptr());
        }

        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        let startup_label = wide("Iniciar con Windows");
        let startup_flags = MF_STRING | if startup::is_enabled() { MF_CHECKED } else { MF_UNCHECKED };
        AppendMenuW(menu, startup_flags, CMD_STARTUP, startup_label.as_ptr());

        let quit_label = wide("Salir de RocaToys");
        AppendMenuW(menu, MF_STRING, CMD_QUIT, quit_label.as_ptr());

        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let choice = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        ) as usize;
        DestroyMenu(menu);
        PostMessageW(hwnd, WM_NULL, 0, 0);

        match choice {
            CMD_SETTINGS => open_settings(),
            CMD_STARTUP => {
                let next = !startup::is_enabled();
                let _ = startup::set_enabled(next);
                STATE.with(|cell| {
                    if let Some(state) = cell.borrow_mut().as_mut() {
                        state.cfg.start_with_windows = next;
                        let _ = state.cfg.save();
                    }
                });
            }
            CMD_QUIT => { PostMessageW(hwnd, WM_DESTROY, 0, 0); }
            c if c >= CMD_TOGGLE_BASE && c < CMD_TOGGLE_BASE + 100 => {
                let idx = c - CMD_TOGGLE_BASE;
                STATE.with(|cell| {
                    if let Some(state) = cell.borrow_mut().as_mut() {
                        if let Some(m) = state.modules.get(idx) {
                            let id = m.meta().id.to_owned();
                            let entry = state.cfg.modules.entry(id).or_insert_with(ModuleConfig::default);
                            entry.enabled = !entry.enabled;
                            let _ = state.cfg.save();
                            apply_config(state);
                        }
                    }
                });
            }
            c if c >= CMD_RUN_BASE && c < CMD_RUN_BASE + 100 => {
                let idx = c - CMD_RUN_BASE;
                STATE.with(|cell| {
                    if let Some(state) = cell.borrow().as_ref() {
                        if let Some(m) = state.modules.get(idx) {
                            let mcfg = state.cfg.modules.get(m.meta().id).cloned().unwrap_or_default();
                            let _ = m.run("default", &mcfg);
                        }
                    }
                });
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        TRAY_MSG => match lp as u32 {
            WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
            WM_LBUTTONDBLCLK => open_settings(),
            _ => {}
        },
        WM_HOTKEY => {
            let id = wp as i32;
            STATE.with(|cell| {
                let guard = cell.borrow();
                let Some(state) = guard.as_ref() else { return };
                let Some(binding) = state.bindings.iter().find(|b| b.id == id) else {
                    return;
                };
                if let Some(m) = state.modules.get(binding.module_idx) {
                    let mcfg = state.cfg.modules.get(m.meta().id).cloned().unwrap_or_default();
                    let _ = m.run(binding.hotkey_id, &mcfg);
                }
            });
            return 0;
        }
        RELOAD_MSG => {
            STATE.with(|cell| {
                if let Some(state) = cell.borrow_mut().as_mut() {
                    let mut cfg = RocaConfig::load();
                    cfg.sync_with_registry(&state.modules);
                    state.cfg = cfg;
                    apply_config(state);
                }
            });
            return 0;
        }
        WM_DESTROY => {
            STATE.with(|cell| {
                if let Some(mut state) = cell.borrow_mut().take() {
                    unregister_all(&mut state);
                    for m in &state.modules {
                        m.on_stop();
                    }
                    let mut nid = NOTIFYICONDATAW {
                        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                        hWnd: hwnd,
                        uID: 1,
                        ..Default::default()
                    };
                    unsafe { Shell_NotifyIconW(NIM_DELETE, &mut nid) };
                }
            });
            unsafe { PostQuitMessage(0) };
            return 0;
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

pub fn run() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hinst = GetModuleHandleW(null());
        let cls = wide(CLASS_NAME);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            lpszClassName: cls.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let title = wide("RocaToys");
        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        if hwnd.is_null() {
            return;
        }

        let modules = register_all();
        let mut cfg = RocaConfig::load();
        if cfg.sync_with_registry(&modules) {
            let _ = cfg.save();
        }
        if cfg.start_with_windows && !startup::is_enabled() {
            let _ = startup::set_enabled(true);
        }

        let mut state = TrayState {
            hwnd,
            modules,
            cfg,
            bindings: Vec::new(),
        };
        apply_config(&mut state);
        STATE.with(|cell| *cell.borrow_mut() = Some(state));

        let icon = LoadImageW(hinst, 1 as *const u16, IMAGE_ICON, 0, 0, LR_DEFAULTSIZE | LR_SHARED);
        let hicon = if icon.is_null() {
            LoadIconW(null_mut(), IDI_APPLICATION)
        } else {
            icon
        };
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY_MSG,
            hIcon: hicon,
            ..Default::default()
        };
        let tip = wide("RocaToys — Suite modular");
        let copy_len = tip.len().min(nid.szTip.len());
        nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);
        Shell_NotifyIconW(NIM_ADD, &mut nid);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
