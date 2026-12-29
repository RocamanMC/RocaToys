#![windows_subsystem = "windows"]

mod autostart;
mod border;
mod config;
mod settings_ui;
mod state;
mod tray;
mod win32;

use config::Config;
use muda::MenuEvent;
use state::AppState;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowExW, GetMessageW, KillTimer,
    PostMessageW, PostQuitMessage, PostThreadMessageW, RegisterClassW, SetTimer, TranslateMessage,
    HWND_MESSAGE, MSG, WM_HOTKEY, WM_TIMER, WM_USER, WNDCLASSW,
};

const HOTKEY_ID: i32 = 1;
const WATCH_TIMER_ID: usize = 1001;
const WM_APP_TOGGLE_PIN: u32 = WM_USER + 40;
const WM_APP_QUIT: u32 = WM_USER + 41;

unsafe extern "system" fn msg_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_APP_TOGGLE_PIN || msg == WM_APP_QUIT {
        let _ = PostThreadMessageW(GetCurrentThreadId(), msg, wparam, lparam);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn create_message_window() -> HWND {
    let class_name: Vec<u16> = "RocaPinMsgWindow\0".encode_utf16().collect();
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(msg_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
        CreateWindowExW(
            Default::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(class_name.as_ptr()),
            Default::default(),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            hinst,
            None,
        )
        .unwrap_or_default()
    }
}

fn find_msg_window() -> Option<HWND> {
    let class_name: Vec<u16> = "RocaPinMsgWindow\0".encode_utf16().collect();
    unsafe {
        let hwnd = FindWindowExW(
            HWND_MESSAGE,
            HWND::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
        )
        .ok()?;
        (!hwnd.0.is_null()).then_some(hwnd)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let wants_toggle = args.iter().any(|a| a == "--toggle");
    let wants_quit = args.iter().any(|a| a == "--quit");
    let no_hotkey = args.iter().any(|a| a == "--no-hotkey");

    if wants_quit {
        if let Some(existing) = find_msg_window() {
            let _ = unsafe { PostMessageW(existing, WM_APP_QUIT, WPARAM(0), LPARAM(0)) };
        }
        return;
    }

    // Instancia única: evitar que RocaPin se abra dos veces
    let mutex_name: Vec<u16> = "Local\\RocaPin_SingleInstance_Mutex\0".encode_utf16().collect();
    let mutex_res = unsafe { CreateMutexW(None, true, PCWSTR(mutex_name.as_ptr())) };
    if mutex_res.is_err() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if wants_toggle {
            if let Some(existing) = find_msg_window() {
                let _ = unsafe { PostMessageW(existing, WM_APP_TOGGLE_PIN, WPARAM(0), LPARAM(0)) };
            }
        }
        std::process::exit(0);
    }

    let cfg = Config::load_or_create();
    border::set_border_style(
        &cfg.border_color,
        &cfg.border_color_2,
        cfg.border_thickness,
        &cfg.border_effect,
    );
    let watch_interval = cfg.watch_interval_ms.max(16);
    let (mods, vk) = win32::parse_hotkey(&cfg.hotkey_modifiers, &cfg.hotkey_key);

    let mut app_state = AppState::new(cfg);
    let tray_icon = tray::create_tray(&app_state);
    let msg_hwnd = create_message_window();

    let timer_id = unsafe {
        if !no_hotkey {
            let _ = RegisterHotKey(HWND::default(), HOTKEY_ID, mods, vk);
        }
        SetTimer(HWND::default(), WATCH_TIMER_ID, watch_interval, None)
    };

    if wants_toggle {
        if let Some((_, pinned)) = app_state.toggle_foreground() {
            if app_state.config.sound_enabled {
                win32::play_pin_sound(pinned);
            }
            tray::refresh_tray(&tray_icon, &app_state);
        }
    }

    let menu_rx = MenuEvent::receiver();
    let mut msg = MSG::default();

    unsafe {
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            if (msg.message == WM_HOTKEY && msg.wParam.0 as i32 == HOTKEY_ID)
                || msg.message == WM_APP_TOGGLE_PIN
            {
                if let Some((_, pinned)) = app_state.toggle_foreground() {
                    if app_state.config.sound_enabled {
                        win32::play_pin_sound(pinned);
                    }
                    tray::refresh_tray(&tray_icon, &app_state);
                }
            } else if msg.message == WM_APP_QUIT {
                app_state.unpin_all();
                PostQuitMessage(0);
            } else if msg.message == WM_TIMER && msg.wParam.0 == timer_id {
                if app_state.watch_tick() {
                    tray::refresh_tray(&tray_icon, &app_state);
                }
            } else if msg.message == settings_ui::WM_APP_BORDER_PREVIEW {
                app_state.refresh_borders();
            } else if msg.message == settings_ui::WM_APP_SETTINGS_SAVED {
                let new_cfg = Config::load_or_create();
                let (new_mods, new_vk) =
                    win32::parse_hotkey(&new_cfg.hotkey_modifiers, &new_cfg.hotkey_key);
                if !no_hotkey {
                    let _ = UnregisterHotKey(HWND::default(), HOTKEY_ID);
                    let _ = RegisterHotKey(HWND::default(), HOTKEY_ID, new_mods, new_vk);
                }
                border::set_border_style(
                    &new_cfg.border_color,
                    &new_cfg.border_color_2,
                    new_cfg.border_thickness,
                    &new_cfg.border_effect,
                );
                app_state.config = new_cfg;
                app_state.refresh_borders();
                tray::refresh_tray(&tray_icon, &app_state);
            }

            while let Ok(event) = menu_rx.try_recv() {
                let id = event.id.0.as_str();
                if id == tray::MENU_EXIT {
                    app_state.unpin_all();
                    PostQuitMessage(0);
                } else if id == tray::MENU_TOGGLE_PAUSE {
                    app_state.paused = !app_state.paused;
                    app_state.refresh_borders();
                    tray::refresh_tray(&tray_icon, &app_state);
                } else if id == tray::MENU_UNPIN_ALL {
                    app_state.unpin_all();
                    tray::refresh_tray(&tray_icon, &app_state);
                } else if id == tray::MENU_OPEN_CONFIG {
                    settings_ui::open_settings_window(msg_hwnd);
                } else if let Some(hwnd_str) = id.strip_prefix("unpin:") {
                    if let Ok(hwnd_val) = hwnd_str.parse::<isize>() {
                        app_state.unpin_window(hwnd_val);
                        tray::refresh_tray(&tray_icon, &app_state);
                    }
                } else if let Some(hwnd_str) = id.strip_prefix("alpha:") {
                    if let Ok(hwnd_val) = hwnd_str.parse::<isize>() {
                        app_state.toggle_semi_transparent(hwnd_val);
                        tray::refresh_tray(&tray_icon, &app_state);
                    }
                } else if let Some(hwnd_str) = id.strip_prefix("click:") {
                    if let Ok(hwnd_val) = hwnd_str.parse::<isize>() {
                        app_state.toggle_click_through(hwnd_val);
                        tray::refresh_tray(&tray_icon, &app_state);
                    }
                }
            }

            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = UnregisterHotKey(HWND::default(), HOTKEY_ID);
        let _ = KillTimer(HWND::default(), timer_id);
    }
}
