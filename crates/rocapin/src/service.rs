use crate::border;
use crate::config::Config;
use crate::state::AppState;
use crate::win32;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Once;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, KillTimer, PostMessageW,
    PostQuitMessage, PostThreadMessageW, RegisterClassW, SetTimer, TranslateMessage, HWND_MESSAGE,
    MSG, WM_TIMER, WM_USER, WNDCLASSW,
};

const WATCH_TIMER_ID: usize = 2001;
const WM_APP_TOGGLE_PIN: u32 = WM_USER + 60;
const WM_APP_RELOAD: u32 = WM_USER + 61;
const WM_APP_STOP: u32 = WM_USER + 62;
const CLASS_NAME: &str = "RocaToys.RocaPinService";

static STARTED: Once = Once::new();
static RUNNING: AtomicBool = AtomicBool::new(false);
static MSG_HWND: AtomicIsize = AtomicIsize::new(0);

unsafe extern "system" fn service_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_APP_TOGGLE_PIN || msg == WM_APP_RELOAD || msg == WM_APP_STOP {
        let _ = PostThreadMessageW(GetCurrentThreadId(), msg, wparam, lparam);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn ensure_started() {
    if RUNNING.load(Ordering::Acquire) {
        return;
    }
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("rocapin-service".to_owned())
            .spawn(run_loop);
    });
    // Esperar brevemente a que el hilo cree la ventana de mensajes
    for _ in 0..50 {
        if MSG_HWND.load(Ordering::Acquire) != 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn post(msg: u32) {
    let raw = MSG_HWND.load(Ordering::Acquire);
    if raw != 0 {
        let hwnd = HWND(raw as *mut core::ffi::c_void);
        unsafe {
            let _ = PostMessageW(hwnd, msg, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn toggle_pin() {
    ensure_started();
    post(WM_APP_TOGGLE_PIN);
}

pub fn reload_config() {
    if RUNNING.load(Ordering::Acquire) {
        post(WM_APP_RELOAD);
    }
}

pub fn unpin_all_and_pause() {
    if RUNNING.load(Ordering::Acquire) {
        post(WM_APP_STOP);
    }
}

fn run_loop() {
    let cls: Vec<u16> = format!("{CLASS_NAME}\0").encode_utf16().collect();
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(service_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            Default::default(),
            PCWSTR(cls.as_ptr()),
            PCWSTR(cls.as_ptr()),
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
        .unwrap_or_default();

        if hwnd.0.is_null() {
            return;
        }

        let cfg = Config::load_or_create();
        border::set_border_style(
            &cfg.border_color,
            &cfg.border_color_2,
            cfg.border_thickness,
            &cfg.border_effect,
        );
        let mut watch_interval = cfg.watch_interval_ms.max(16);
        let mut app_state = AppState::new(cfg);

        let mut timer_id = SetTimer(HWND::default(), WATCH_TIMER_ID, watch_interval, None);
        MSG_HWND.store(hwnd.0 as isize, Ordering::Release);
        RUNNING.store(true, Ordering::Release);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            match msg.message {
                WM_APP_TOGGLE_PIN => {
                    if let Some((_, pinned)) = app_state.toggle_foreground() {
                        if app_state.config.sound_enabled {
                            win32::play_pin_sound(pinned);
                        }
                    }
                }
                WM_APP_RELOAD => {
                    let new_cfg = Config::load_or_create();
                    border::set_border_style(
                        &new_cfg.border_color,
                        &new_cfg.border_color_2,
                        new_cfg.border_thickness,
                        &new_cfg.border_effect,
                    );
                    let new_interval = new_cfg.watch_interval_ms.max(16);
                    if new_interval != watch_interval {
                        let _ = KillTimer(HWND::default(), timer_id);
                        watch_interval = new_interval;
                        timer_id = SetTimer(HWND::default(), WATCH_TIMER_ID, watch_interval, None);
                    }
                    app_state.config = new_cfg;
                    app_state.refresh_borders();
                }
                WM_APP_STOP => {
                    app_state.unpin_all();
                }
                WM_TIMER if msg.wParam.0 == timer_id => {
                    let _ = app_state.watch_tick();
                }
                _ => {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }

        app_state.unpin_all();
        let _ = KillTimer(HWND::default(), timer_id);
        RUNNING.store(false, Ordering::Release);
        MSG_HWND.store(0, Ordering::Release);
        PostQuitMessage(0);
    }
}
