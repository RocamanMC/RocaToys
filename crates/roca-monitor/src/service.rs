use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GWLP_USERDATA, GetMessageW,
    GetWindowLongPtrW, KillTimer, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SetTimer, SetWindowLongPtrW, TranslateMessage, WM_CLOSE, WM_COMMAND,
    WM_DESTROY, WM_LBUTTONUP, WM_MBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
};

use crate::config::AppConfig;
use crate::dashboard_ui::DashboardWindow;
use crate::icon::IconStyle;
use crate::metrics::{
    AlertTracker, GpuSampler, GpuStats, MetricsHistory, MetricsSampler, ProcessSampler,
    SystemMetrics, TopConsumers,
};
use crate::secondary_tray::SecondaryTrayManager;
use crate::settings_ui::SettingsWindow;
use crate::tray::{
    IDM_AUTOSTART, IDM_COPY_SUMMARY, IDM_DASHBOARD, IDM_EXIT, IDM_RESMON, IDM_SETTINGS,
    IDM_TASKMGR, IDM_TOGGLE_MODE, IDM_CYCLE_TRAY_PLACEMENT, IDM_TOGGLE_STYLE, TrayManager,
    TrayMode, WM_CONFIG_CHANGED, WM_DASHBOARD_CLOSED, WM_SETTINGS_CLOSED, WM_SHOW_DASHBOARD,
    WM_SHOW_SETTINGS, WM_TRAY_ICON, copy_summary_to_clipboard, is_autostart_enabled,
    open_resource_monitor, open_task_manager, set_autostart, to_wide,
};

static RUNNING: AtomicBool = AtomicBool::new(false);
static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);

pub fn start() {
    if RUNNING.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("roca-monitor".to_owned())
        .spawn(run_loop);
}

pub fn stop() {
    let raw = TRAY_HWND.load(Ordering::Acquire);
    if raw != 0 {
        unsafe {
            PostMessageW(raw as HWND, WM_CLOSE, 0, 0);
        }
    }
}

pub fn show_dashboard() {
    start();
    for _ in 0..50 {
        let raw = TRAY_HWND.load(Ordering::Acquire);
        if raw != 0 {
            unsafe { PostMessageW(raw as HWND, WM_SHOW_DASHBOARD, 0, 0) };
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

pub fn show_settings() {
    start();
    for _ in 0..50 {
        let raw = TRAY_HWND.load(Ordering::Acquire);
        if raw != 0 {
            unsafe { PostMessageW(raw as HWND, WM_SHOW_SETTINGS, 0, 0) };
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

pub fn reload_config() {
    let raw = TRAY_HWND.load(Ordering::Acquire);
    if raw != 0 {
        unsafe { PostMessageW(raw as HWND, WM_CONFIG_CHANGED, 0, 0) };
    }
}

const TIMER_ID: usize = 1;

struct AppState {
    cfg: AppConfig,
    sampler: MetricsSampler,
    proc_sampler: ProcessSampler,
    tray_gpu_sampler: Option<GpuSampler>,
    history: MetricsHistory,
    alerts: AlertTracker,
    tray: TrayManager,
    secondary_tray: SecondaryTrayManager,
    settings: Option<SettingsWindow>,
    dashboard: Option<DashboardWindow>,
    last_metrics: SystemMetrics,
    last_top: TopConsumers,
    last_gpu: Option<GpuStats>,
    wm_taskbar_created: u32,
}

fn sync_tray_gpu_sampler(cfg: &AppConfig, slot: &mut Option<GpuSampler>) {
    let need = cfg.mode == TrayMode::OneCombined && cfg.combined_gpu.uses_gpu();
    if need && slot.is_none() {
        *slot = GpuSampler::new();
    } else if !need && slot.is_some() {
        *slot = None;
    }
}

fn run_loop() {
    unsafe {
        let hinstance = GetModuleHandleW(null());
        let class_name = to_wide("RocaMonitorTrayClass");

        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
        };

        let _ = RegisterClassW(&wc);

        let title = to_wide("RocaMonitor");
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );

        if hwnd.is_null() {
            RUNNING.store(false, Ordering::Release);
            return;
        }
        TRAY_HWND.store(hwnd as isize, Ordering::Release);

        let wm_taskbar_created = RegisterWindowMessageW(to_wide("TaskbarCreated").as_ptr());
        let cfg = AppConfig::load();
        let mut sampler = MetricsSampler::new();
        let mut proc_sampler = ProcessSampler::new();
        let initial = sampler.sample(cfg.show_net);
        let initial_top = if initial.cpu_percent >= 60 || initial.ram_percent >= 60 {
            proc_sampler.sample_top()
        } else {
            TopConsumers {
                top_cpu: None,
                top_ram: None,
            }
        };
        let mut history = MetricsHistory::new();
        history.push(initial);

        let mut tray_gpu_sampler = None;
        sync_tray_gpu_sampler(&cfg, &mut tray_gpu_sampler);
        let initial_gpu = tray_gpu_sampler.as_ref().and_then(|s| s.sample());

        let mut tray = TrayManager::new(hwnd);
        tray.update(initial, &cfg, Some(&initial_top), initial_gpu);

        let mut secondary_tray = SecondaryTrayManager::new(hwnd);
        secondary_tray.update(initial, &cfg, Some(&initial_top), initial_gpu);

        let mut state = Box::new(AppState {
            cfg,
            sampler,
            proc_sampler,
            tray_gpu_sampler,
            history,
            alerts: AlertTracker::new(),
            tray,
            secondary_tray,
            settings: None,
            dashboard: None,
            last_metrics: initial,
            last_top: initial_top,
            last_gpu: initial_gpu,
            wm_taskbar_created,
        });

        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *state as *mut AppState) as isize);
        SetTimer(hwnd, TIMER_ID, state.cfg.interval_ms, None);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        KillTimer(hwnd, TIMER_ID);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        state.secondary_tray.clear();
        state.tray.cleanup();
        TRAY_HWND.store(0, Ordering::Release);
        RUNNING.store(false, Ordering::Release);
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut AppState;

    if !ptr.is_null() {
        let state = unsafe { &mut *ptr };

        if msg == state.wm_taskbar_created && state.wm_taskbar_created != 0 {
            state.tray.re_add_after_explorer_restart(
                state.last_metrics,
                &state.cfg,
                Some(&state.last_top),
                state.last_gpu,
            );
            state.secondary_tray.clear();
            state.secondary_tray.update(
                state.last_metrics,
                &state.cfg,
                Some(&state.last_top),
                state.last_gpu,
            );
            return 0;
        }

        match msg {
            WM_TIMER if wparam == TIMER_ID => {
                let dash_open = state
                    .dashboard
                    .as_ref()
                    .map(|d| d.is_visible())
                    .unwrap_or(false);
                let m = state.sampler.sample(state.cfg.show_net || dash_open);
                if m.cpu_percent >= 60 || m.ram_percent >= 60 {
                    state.last_top = state.proc_sampler.sample_top();
                } else {
                    state.last_top = TopConsumers {
                        top_cpu: None,
                        top_ram: None,
                    };
                }
                state.last_gpu = state.tray_gpu_sampler.as_ref().and_then(|s| s.sample());
                state.last_metrics = m;
                state.history.push(m);
                state
                    .tray
                    .update(m, &state.cfg, Some(&state.last_top), state.last_gpu);
                state
                    .secondary_tray
                    .update(m, &state.cfg, Some(&state.last_top), state.last_gpu);

                if let Some(ref mut d) = state.dashboard {
                    d.update_data(&state.cfg, m, &state.history, false);
                }

                if let Some(alert_msg) = state
                    .alerts
                    .check(m, state.cfg.alerts_enabled, state.cfg.alert_threshold)
                {
                    state
                        .tray
                        .show_balloon_alert("RocaMonitor — Carga alta", &alert_msg);
                }
                return 0;
            }
            WM_SHOW_SETTINGS => {
                if state.settings.is_none() {
                    state.settings = SettingsWindow::new(hwnd, state.cfg);
                }
                if let Some(ref mut s) = state.settings {
                    s.show(&state.cfg);
                }
                return 0;
            }
            WM_SHOW_DASHBOARD => {
                if state.dashboard.is_none() {
                    state.dashboard = DashboardWindow::new(hwnd, state.cfg, state.last_metrics);
                }
                if let Some(ref mut d) = state.dashboard {
                    d.show(&state.cfg, state.last_metrics, &state.history);
                }
                return 0;
            }
            WM_SETTINGS_CLOSED => {
                state.settings = None;
                return 0;
            }
            WM_DASHBOARD_CLOSED => {
                state.dashboard = None;
                return 0;
            }
            WM_CONFIG_CHANGED => {
                state.cfg = AppConfig::load();
                sync_tray_gpu_sampler(&state.cfg, &mut state.tray_gpu_sampler);
                unsafe {
                    KillTimer(hwnd, TIMER_ID);
                    SetTimer(hwnd, TIMER_ID, state.cfg.interval_ms, None);
                }
                let dash_open = state
                    .dashboard
                    .as_ref()
                    .map(|d| d.is_visible())
                    .unwrap_or(false);
                let m = state.sampler.sample(state.cfg.show_net || dash_open);
                state.last_gpu = state.tray_gpu_sampler.as_ref().and_then(|s| s.sample());
                state.last_metrics = m;
                state
                    .tray
                    .update(m, &state.cfg, Some(&state.last_top), state.last_gpu);
                state
                    .secondary_tray
                    .update(m, &state.cfg, Some(&state.last_top), state.last_gpu);
                if let Some(ref mut d) = state.dashboard {
                    d.update_data(&state.cfg, m, &state.history, false);
                }
                if let Some(ref mut s) = state.settings {
                    s.sync_from_config(&state.cfg);
                }
                return 0;
            }
            WM_TRAY_ICON => {
                let mouse_msg = (lparam as u32) & 0xFFFF;
                if mouse_msg == WM_LBUTTONUP {
                    open_task_manager();
                } else if mouse_msg == WM_MBUTTONUP {
                    if state.dashboard.is_none() {
                        state.dashboard = DashboardWindow::new(hwnd, state.cfg, state.last_metrics);
                    }
                    if let Some(ref mut d) = state.dashboard {
                        d.show(&state.cfg, state.last_metrics, &state.history);
                    }
                } else if mouse_msg == WM_RBUTTONUP {
                    state.tray.show_context_menu(&state.cfg);
                }
                return 0;
            }
            WM_COMMAND => {
                let cmd = wparam & 0xFFFF;
                match cmd {
                    IDM_DASHBOARD => {
                        if state.dashboard.is_none() {
                            state.dashboard =
                                DashboardWindow::new(hwnd, state.cfg, state.last_metrics);
                        }
                        if let Some(ref mut d) = state.dashboard {
                            d.show(&state.cfg, state.last_metrics, &state.history);
                        }
                    }
                    IDM_CYCLE_TRAY_PLACEMENT => {
                        state.cfg.tray_placement = state.cfg.tray_placement.cycle_next();
                        state.cfg.save();
                        state.tray.update(
                            state.last_metrics,
                            &state.cfg,
                            Some(&state.last_top),
                            state.last_gpu,
                        );
                        state.secondary_tray.update(
                            state.last_metrics,
                            &state.cfg,
                            Some(&state.last_top),
                            state.last_gpu,
                        );
                        if let Some(ref mut s) = state.settings {
                            s.sync_from_config(&state.cfg);
                        }
                    }
                    IDM_TASKMGR => open_task_manager(),
                    IDM_RESMON => open_resource_monitor(),
                    IDM_COPY_SUMMARY => copy_summary_to_clipboard(hwnd, state.last_metrics),
                    IDM_SETTINGS => {
                        if state.settings.is_none() {
                            state.settings = SettingsWindow::new(hwnd, state.cfg);
                        }
                        if let Some(ref mut s) = state.settings {
                            s.show(&state.cfg);
                        }
                    }
                    IDM_TOGGLE_MODE => {
                        state.cfg.mode = match state.cfg.mode {
                            TrayMode::TwoIcons => TrayMode::OneCombined,
                            TrayMode::OneCombined => TrayMode::TwoIcons,
                        };
                        state.cfg.save();
                        sync_tray_gpu_sampler(&state.cfg, &mut state.tray_gpu_sampler);
                        state.last_gpu = state.tray_gpu_sampler.as_ref().and_then(|s| s.sample());
                        state.tray.update(
                            state.last_metrics,
                            &state.cfg,
                            Some(&state.last_top),
                            state.last_gpu,
                        );
                        state.secondary_tray.update(
                            state.last_metrics,
                            &state.cfg,
                            Some(&state.last_top),
                            state.last_gpu,
                        );
                        if let Some(ref mut s) = state.settings {
                            s.sync_from_config(&state.cfg);
                        }
                    }
                    IDM_TOGGLE_STYLE => {
                        state.cfg.style = match state.cfg.style {
                            IconStyle::Pixel => IconStyle::Bar,
                            IconStyle::Bar => IconStyle::Pixel,
                        };
                        state.cfg.save();
                        state.tray.update(
                            state.last_metrics,
                            &state.cfg,
                            Some(&state.last_top),
                            state.last_gpu,
                        );
                        state.secondary_tray.update(
                            state.last_metrics,
                            &state.cfg,
                            Some(&state.last_top),
                            state.last_gpu,
                        );
                        if let Some(ref mut s) = state.settings {
                            s.sync_from_config(&state.cfg);
                        }
                    }
                    IDM_AUTOSTART => {
                        set_autostart(!is_autostart_enabled());
                        if let Some(ref mut s) = state.settings {
                            s.sync_from_config(&state.cfg);
                        }
                    }
                    IDM_EXIT => {
                        state.secondary_tray.clear();
                        state.tray.cleanup();
                        unsafe { PostQuitMessage(0) };
                    }
                    _ => {}
                }
                return 0;
            }
            WM_CLOSE => {
                state.secondary_tray.clear();
                state.tray.cleanup();
                unsafe { PostQuitMessage(0) };
                return 0;
            }
            WM_DESTROY => {
                state.secondary_tray.clear();
                state.tray.cleanup();
                unsafe { PostQuitMessage(0) };
                return 0;
            }
            _ => {}
        }
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
