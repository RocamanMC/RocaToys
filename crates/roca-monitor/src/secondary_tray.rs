use std::mem::size_of;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ReleaseDC,
    SelectObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    TOOLTIPS_CLASSW, TTF_SUBCLASS, TTM_ADDTOOLW, TTM_SETMAXTIPWIDTH, TTM_UPDATETIPTEXTW,
    TTS_ALWAYSTIP, TTS_NOPREFIX, TTTOOLINFOW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, EnumWindows, GWLP_USERDATA, GetClassNameW,
    GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, HWND_TOPMOST,
    IsWindowVisible, LoadCursorW, PostMessageW, RegisterClassW, SW_HIDE, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows_sys::core::BOOL;

use crate::config::AppConfig;
use crate::icon::{ICON_GRID, MetricKind, render_combined_grid, render_single_metric_grid};
use crate::metrics::{GpuStats, SystemMetrics, TopConsumers};
use crate::tray::{
    TrayMode, WM_CONFIG_CHANGED, WM_SHOW_DASHBOARD, WM_TRAY_ICON, format_mb, format_rate,
    open_task_manager, short_name, to_wide,
};

const IDC_ARROW_ID: *const u16 = 32512 as *const u16;
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;
pub const DEFAULT_RIGHT_OFFSET: i32 = 92;

struct SecondaryTbInfo {
    hwnd: HWND,
    rect: RECT,
}

unsafe extern "system" fn enum_secondary_tb_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let mut cls = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32) };
    if len > 0 {
        let name = String::from_utf16_lossy(&cls[..len as usize]);
        if name == "Shell_SecondaryTrayWnd" && unsafe { IsWindowVisible(hwnd) } != 0 {
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if unsafe { GetWindowRect(hwnd, &mut rect) } != 0
                && rect.right > rect.left
                && rect.bottom > rect.top
            {
                let out = unsafe { &mut *(lparam as *mut Vec<SecondaryTbInfo>) };
                out.push(SecondaryTbInfo { hwnd, rect });
            }
        }
    }
    1
}

fn find_secondary_taskbars() -> Vec<SecondaryTbInfo> {
    let mut list: Vec<SecondaryTbInfo> = Vec::new();
    unsafe {
        let _ = EnumWindows(
            Some(enum_secondary_tb_proc),
            (&mut list as *mut Vec<SecondaryTbInfo>) as LPARAM,
        );
    }
    list.sort_by_key(|tb| (tb.rect.left, tb.rect.top));
    list
}

fn is_fullscreen_covering_taskbar(tb_hwnd: HWND, own_hwnd: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() || fg == tb_hwnd || fg == own_hwnd {
            return false;
        }
        let mut cls = [0u16; 64];
        let len = GetClassNameW(fg, cls.as_mut_ptr(), cls.len() as i32);
        if len > 0 {
            let name = String::from_utf16_lossy(&cls[..len as usize]);
            if matches!(
                name.as_str(),
                "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW"
            ) {
                return false;
            }
        }
        let mut fg_rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(fg, &mut fg_rect) == 0 {
            return false;
        }
        let hmon = MonitorFromWindow(tb_hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmon, &mut mi) == 0 {
            return false;
        }
        let m = mi.rcMonitor;
        // Solo ocultar si la ventana en primer plano cubre completamente este monitor.
        fg_rect.left <= m.left
            && fg_rect.top <= m.top
            && fg_rect.right >= m.right
            && fg_rect.bottom >= m.bottom
    }
}

fn argb_to_premul_bgra(argb: u32) -> u32 {
    let a = (argb >> 24) & 0xFF;
    if a == 0 {
        return 0;
    }
    let r = (argb >> 16) & 0xFF;
    let g = (argb >> 8) & 0xFF;
    let b = argb & 0xFF;
    if a == 255 {
        return (255 << 24) | (r << 16) | (g << 8) | b;
    }
    let r_pm = (r * a + 127) / 255;
    let g_pm = (g * a + 127) / 255;
    let b_pm = (b * a + 127) / 255;
    (a << 24) | (r_pm << 16) | (g_pm << 8) | b_pm
}

fn blit_grid(
    buf: &mut [u32],
    buf_w: usize,
    buf_h: usize,
    grid: &[u32; ICON_GRID * ICON_GRID],
    dst_x: usize,
    dst_y: usize,
    scale: usize,
) {
    for gy in 0..ICON_GRID {
        for gx in 0..ICON_GRID {
            let argb = grid[gy * ICON_GRID + gx];
            let a = (argb >> 24) & 0xFF;
            if a == 0 {
                continue;
            }
            let pm = argb_to_premul_bgra(argb);
            for sy in 0..scale {
                let py = dst_y + gy * scale + sy;
                if py >= buf_h {
                    continue;
                }
                for sx in 0..scale {
                    let px = dst_x + gx * scale + sx;
                    if px >= buf_w {
                        continue;
                    }
                    // Alfa-blend simple sobre fondo hover (si hubiera)
                    if a == 255 {
                        buf[py * buf_w + px] = pm;
                    } else {
                        let dst = buf[py * buf_w + px];
                        let inv_a = 255 - a;
                        let da = (dst >> 24) & 0xFF;
                        let dr = (dst >> 16) & 0xFF;
                        let dg = (dst >> 8) & 0xFF;
                        let db = dst & 0xFF;
                        let sr = (pm >> 16) & 0xFF;
                        let sg = (pm >> 8) & 0xFF;
                        let sb = pm & 0xFF;
                        let oa = (a + (da * inv_a + 127) / 255).min(255);
                        let or = (sr + (dr * inv_a + 127) / 255).min(255);
                        let og = (sg + (dg * inv_a + 127) / 255).min(255);
                        let ob = (sb + (db * inv_a + 127) / 255).min(255);
                        buf[py * buf_w + px] = (oa << 24) | (or << 16) | (og << 8) | ob;
                    }
                }
            }
        }
    }
}

fn fill_hover_round_rect(buf: &mut [u32], w: i32, h: i32, radius: i32, bg_pm: u32, border_pm: u32) {
    let r = radius.max(0);
    for y in 0..h {
        for x in 0..w {
            let mut inside = true;
            let mut on_edge = false;
            // Comprobar esquinas redondeadas
            let corners = [
                (r, r, x < r && y < r),
                (w - 1 - r, r, x > w - 1 - r && y < r),
                (r, h - 1 - r, x < r && y > h - 1 - r),
                (w - 1 - r, h - 1 - r, x > w - 1 - r && y > h - 1 - r),
            ];
            for (cx, cy, check) in corners {
                if check {
                    let dx = x - cx;
                    let dy = y - cy;
                    let dist2 = dx * dx + dy * dy;
                    if dist2 > r * r {
                        inside = false;
                    } else if dist2 >= (r - 1).max(0) * (r - 1).max(0) {
                        on_edge = true;
                    }
                }
            }
            if !inside {
                continue;
            }
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                on_edge = true;
            }
            buf[(y * w + x) as usize] = if on_edge { border_pm } else { bg_pm };
        }
    }
}

fn build_tooltip_text(
    m: SystemMetrics,
    cfg: &AppConfig,
    top: Option<&TopConsumers>,
    gpu: Option<GpuStats>,
) -> String {
    let net_line = if cfg.show_net {
        format!(
            "\nRed: ↓ {} ↑ {}",
            format_rate(m.net_down_kbps),
            format_rate(m.net_up_kbps)
        )
    } else {
        String::new()
    };

    let top_cpu_str = if m.cpu_percent >= 60 {
        top.and_then(|t| t.top_cpu.as_ref())
            .map(|p| format!(" → {} ({}%)", short_name(&p.name, 14), p.cpu_percent))
            .unwrap_or_default()
    } else {
        String::new()
    };

    let top_ram_str = if m.ram_percent >= 60 {
        top.and_then(|t| t.top_ram.as_ref())
            .map(|p| format!(" → {} ({})", short_name(&p.name, 14), format_mb(p.ram_mb)))
            .unwrap_or_default()
    } else {
        String::new()
    };

    let gpu_line = if cfg.mode == TrayMode::OneCombined && cfg.combined_gpu.uses_gpu() {
        if let Some(g) = gpu {
            let temp_s = g.temp_c.map(|t| format!(" ({}°C)", t)).unwrap_or_default();
            let vram_s = if g.vram_total_gb > 0.0 {
                format!(" · VRAM: {:.1}/{:.1}G", g.vram_used_gb, g.vram_total_gb)
            } else {
                String::new()
            };
            format!("\nGPU: {}%{}{}", g.util_percent, temp_s, vram_s)
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    format!(
        "CPU: {}%{}\nRAM: {}% ({:.1}/{:.1}G){}{}{}\nClic: Admin. tareas · Arrastra para mover",
        m.cpu_percent,
        top_cpu_str,
        m.ram_percent,
        m.ram_used_gb,
        m.ram_total_gb,
        top_ram_str,
        gpu_line,
        net_line
    )
}

struct WidgetState {
    parent_hwnd: HWND,
    tooltip_hwnd: HWND,
    tb_rect: RECT,
    win_x: i32,
    win_y: i32,
    win_w: i32,
    win_h: i32,
    offset_from_right: i32,
    hovered: bool,
    tracking_leave: bool,
    dragging: bool,
    drag_moved: bool,
    drag_start_x: i32,
    drag_start_offset: i32,
    last_mode: TrayMode,
    last_style: crate::icon::IconStyle,
    last_gpu_mode: crate::icon::CombinedGpuMode,
    last_red_th: u8,
    last_metrics: SystemMetrics,
    last_gpu: Option<GpuStats>,
    last_tip: String,
    scale: usize,
}

pub struct SecondaryWidget {
    hwnd: HWND,
    state: Box<WidgetState>,
}

impl SecondaryWidget {
    fn new(parent_hwnd: HWND, cfg: &AppConfig, m: SystemMetrics, gpu: Option<GpuStats>) -> Option<Self> {
        unsafe {
            let hinst = GetModuleHandleW(null());
            let cls = to_wide("RocaMonitorSecondaryTrayClass");

            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(widget_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: null_mut(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW_ID),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: cls.as_ptr(),
            };
            let _ = RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                cls.as_ptr(),
                to_wide("RocaMonitorTrayOverlay").as_ptr(),
                WS_POPUP,
                0,
                0,
                40,
                32,
                null_mut(),
                null_mut(),
                hinst,
                null(),
            );
            if hwnd.is_null() {
                return None;
            }

            let tooltip_hwnd = CreateWindowExW(
                WS_EX_TOPMOST,
                to_wide_str(TOOLTIPS_CLASSW).as_ptr(),
                null(),
                WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
                0,
                0,
                0,
                0,
                hwnd,
                null_mut(),
                hinst,
                null(),
            );

            let initial_tip = build_tooltip_text(m, cfg, None, gpu);
            if !tooltip_hwnd.is_null() {
                let mut tip_w = to_wide(&initial_tip);
                let ti = TTTOOLINFOW {
                    cbSize: size_of::<TTTOOLINFOW>() as u32,
                    uFlags: TTF_SUBCLASS | 0x0010, // TTF_IDISHWND
                    hwnd,
                    uId: hwnd as usize,
                    rect: RECT {
                        left: 0,
                        top: 0,
                        right: 0,
                        bottom: 0,
                    },
                    hinst: null_mut(),
                    lpszText: tip_w.as_mut_ptr(),
                    lParam: 0,
                    lpReserved: null_mut(),
                };
                send_msg_ptr(tooltip_hwnd, TTM_ADDTOOLW, 0, &ti as *const TTTOOLINFOW as LPARAM);
                send_msg_ptr(tooltip_hwnd, TTM_SETMAXTIPWIDTH, 0, 340);
            }

            let offset = if cfg.secondary_tray_offset_x >= 0 {
                cfg.secondary_tray_offset_x
            } else {
                DEFAULT_RIGHT_OFFSET
            };

            let mut state = Box::new(WidgetState {
                parent_hwnd,
                tooltip_hwnd,
                tb_rect: RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                },
                win_x: 0,
                win_y: 0,
                win_w: 44,
                win_h: 32,
                offset_from_right: offset,
                hovered: false,
                tracking_leave: false,
                dragging: false,
                drag_moved: false,
                drag_start_x: 0,
                drag_start_offset: offset,
                last_mode: cfg.mode,
                last_style: cfg.style,
                last_gpu_mode: cfg.combined_gpu,
                last_red_th: cfg.alert_threshold,
                last_metrics: m,
                last_gpu: gpu,
                last_tip: initial_tip,
                scale: 1,
            });

            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *state as *mut WidgetState) as isize);

            Some(Self { hwnd, state })
        }
    }

    fn update_for_taskbar(
        &mut self,
        tb: &SecondaryTbInfo,
        cfg: &AppConfig,
        m: SystemMetrics,
        top: Option<&TopConsumers>,
        gpu: Option<GpuStats>,
    ) {
        if is_fullscreen_covering_taskbar(tb.hwnd, self.hwnd) {
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            return;
        }

        let tb_h = (tb.rect.bottom - tb.rect.top).max(24);
        // 1x = 16x16 píxel-perfecto en barra estándar de 48 px (igual al tray real).
        // En pantallas 4K 200% (tb_h >= 88) sube automáticamente a 2x (32x32).
        let scale = if tb_h >= 88 { 2usize } else { 1usize };
        let icon_px = (ICON_GRID * scale) as i32;
        let pad_x = (6 * scale) as i32;
        let gap = (4 * scale) as i32;
        let win_w = match cfg.mode {
            TrayMode::TwoIcons => icon_px * 2 + gap + pad_x * 2,
            TrayMode::OneCombined => icon_px + pad_x * 2,
        };
        let win_h = (icon_px + (14 * scale) as i32).min(tb_h - 6).max(icon_px + 4);

        let right_offset = if self.state.dragging {
            self.state.offset_from_right
        } else {
            let base = if cfg.secondary_tray_offset_x >= 0 {
                cfg.secondary_tray_offset_x
            } else {
                DEFAULT_RIGHT_OFFSET
            };
            self.state.offset_from_right = base;
            base
        };

        let raw_x = tb.rect.right - right_offset - win_w;
        let min_x = tb.rect.left + 8;
        let max_x = (tb.rect.right - win_w - 4).max(min_x);
        let x = raw_x.clamp(min_x, max_x);
        let y = tb.rect.top + (tb_h - win_h) / 2;

        self.state.tb_rect = tb.rect;
        self.state.win_x = x;
        self.state.win_y = y;
        self.state.win_w = win_w;
        self.state.win_h = win_h;
        self.state.scale = scale;
        self.state.last_mode = cfg.mode;
        self.state.last_style = cfg.style;
        self.state.last_gpu_mode = cfg.combined_gpu;
        self.state.last_red_th = cfg.alert_threshold;
        self.state.last_metrics = m;
        self.state.last_gpu = gpu;

        let new_tip = build_tooltip_text(m, cfg, top, gpu);
        if new_tip != self.state.last_tip {
            self.state.last_tip = new_tip;
            update_tooltip_text(self.hwnd, self.state.tooltip_hwnd, &self.state.last_tip);
        }

        render_widget(self.hwnd, &self.state);

        unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                x,
                y,
                win_w,
                win_h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

impl Drop for SecondaryWidget {
    fn drop(&mut self) {
        unsafe {
            if !self.state.tooltip_hwnd.is_null() {
                DestroyWindow(self.state.tooltip_hwnd);
            }
            if !self.hwnd.is_null() {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                DestroyWindow(self.hwnd);
            }
        }
    }
}

pub struct SecondaryTrayManager {
    parent_hwnd: HWND,
    widgets: Vec<SecondaryWidget>,
}

impl SecondaryTrayManager {
    pub fn new(parent_hwnd: HWND) -> Self {
        Self {
            parent_hwnd,
            widgets: Vec::new(),
        }
    }

    pub fn update(
        &mut self,
        m: SystemMetrics,
        cfg: &AppConfig,
        top: Option<&TopConsumers>,
        gpu: Option<GpuStats>,
    ) {
        if !cfg.tray_placement.show_secondary() {
            self.clear();
            return;
        }

        let taskbars = find_secondary_taskbars();
        if taskbars.is_empty() {
            self.clear();
            return;
        }

        while self.widgets.len() > taskbars.len() {
            self.widgets.pop();
        }
        while self.widgets.len() < taskbars.len() {
            if let Some(w) = SecondaryWidget::new(self.parent_hwnd, cfg, m, gpu) {
                self.widgets.push(w);
            } else {
                break;
            }
        }

        for (w, tb) in self.widgets.iter_mut().zip(taskbars.iter()) {
            w.update_for_taskbar(tb, cfg, m, top, gpu);
        }
    }

    pub fn clear(&mut self) {
        self.widgets.clear();
    }
}

fn to_wide_str(ptr: *const u16) -> Vec<u16> {
    let mut out = Vec::new();
    let mut i = 0;
    unsafe {
        while *ptr.add(i) != 0 {
            out.push(*ptr.add(i));
            i += 1;
        }
    }
    out.push(0);
    out
}

unsafe fn send_msg_ptr(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) {
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW(hwnd, msg, wparam, lparam);
    }
}

fn update_tooltip_text(hwnd: HWND, tip_hwnd: HWND, text: &str) {
    if tip_hwnd.is_null() {
        return;
    }
    let mut tip_w = to_wide(text);
    let ti = TTTOOLINFOW {
        cbSize: size_of::<TTTOOLINFOW>() as u32,
        uFlags: TTF_SUBCLASS | 0x0010, // TTF_IDISHWND
        hwnd,
        uId: hwnd as usize,
        rect: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        hinst: null_mut(),
        lpszText: tip_w.as_mut_ptr(),
        lParam: 0,
        lpReserved: null_mut(),
    };
    unsafe {
        send_msg_ptr(tip_hwnd, TTM_UPDATETIPTEXTW, 0, &ti as *const TTTOOLINFOW as LPARAM);
    }
}

fn render_widget(hwnd: HWND, state: &WidgetState) {
    let w = state.win_w.max(1);
    let h = state.win_h.max(1);
    let scale = state.scale.max(1);
    let icon_px = ICON_GRID * scale;
    let pad_x = 6 * scale;
    let gap = 4 * scale;
    let icon_y = (h as usize).saturating_sub(icon_px) / 2;

    unsafe {
        let screen_dc = GetDC(null_mut());
        let mem_dc = CreateCompatibleDC(screen_dc);

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [std::mem::zeroed(); 1],
        };

        let mut bits: *mut core::ffi::c_void = null_mut();
        let hbm = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if hbm.is_null() || bits.is_null() {
            if !hbm.is_null() {
                DeleteObject(hbm);
            }
            DeleteDC(mem_dc);
            ReleaseDC(null_mut(), screen_dc);
            return;
        }

        let old_bm = SelectObject(mem_dc, hbm);
        let buf = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);

        // Alpha 1 en todo el área para que los clics se capturen incluso en el espacio transparente.
        buf.fill(0x01_00_00_00);

        if state.hovered || state.dragging {
            let bg_pm = if state.dragging {
                argb_to_premul_bgra(0x30_FF_FF_FF)
            } else {
                argb_to_premul_bgra(0x1C_FF_FF_FF)
            };
            let border_pm = if state.dragging {
                argb_to_premul_bgra(0x60_FF_FF_FF)
            } else {
                argb_to_premul_bgra(0x28_FF_FF_FF)
            };
            fill_hover_round_rect(buf, w, h, 5 * scale as i32, bg_pm, border_pm);
        }

        let m = state.last_metrics;
        match state.last_mode {
            TrayMode::TwoIcons => {
                let g_cpu = render_single_metric_grid(
                    m.cpu_percent,
                    state.last_style,
                    MetricKind::Cpu,
                    state.last_red_th,
                );
                let g_ram = render_single_metric_grid(
                    m.ram_percent,
                    state.last_style,
                    MetricKind::Ram,
                    state.last_red_th,
                );
                blit_grid(buf, w as usize, h as usize, &g_cpu, pad_x, icon_y, scale);
                blit_grid(
                    buf,
                    w as usize,
                    h as usize,
                    &g_ram,
                    pad_x + icon_px + gap,
                    icon_y,
                    scale,
                );
            }
            TrayMode::OneCombined => {
                let gpu_tuple = state.last_gpu.map(|g| {
                    let vram_pct = if g.vram_total_gb > 0.0 {
                        Some(((g.vram_used_gb / g.vram_total_gb) * 100.0).round().clamp(0.0, 100.0) as u8)
                    } else {
                        None
                    };
                    (g.util_percent, vram_pct)
                });
                let g_comb = render_combined_grid(
                    m.cpu_percent,
                    m.ram_percent,
                    gpu_tuple,
                    state.last_gpu_mode,
                    state.last_red_th,
                );
                blit_grid(buf, w as usize, h as usize, &g_comb, pad_x, icon_y, scale);
            }
        }

        let dst_pt = POINT {
            x: state.win_x,
            y: state.win_y,
        };
        let src_pt = POINT { x: 0, y: 0 };
        let sz = SIZE { cx: w, cy: h };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };

        let _ = UpdateLayeredWindow(
            hwnd,
            screen_dc,
            &dst_pt,
            &sz,
            mem_dc,
            &src_pt,
            0,
            &blend,
            ULW_ALPHA,
        );

        SelectObject(mem_dc, old_bm);
        DeleteObject(hbm);
        DeleteDC(mem_dc);
        ReleaseDC(null_mut(), screen_dc);
    }
}

unsafe extern "system" fn widget_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WidgetState;

    if !ptr.is_null() {
        let state = unsafe { &mut *ptr };

        match msg {
            WM_MOUSEMOVE => {
                if !state.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe { TrackMouseEvent(&mut tme) };
                    state.tracking_leave = true;
                }
                if !state.hovered {
                    state.hovered = true;
                    render_widget(hwnd, state);
                }
                if state.dragging {
                    let mut pt = POINT { x: 0, y: 0 };
                    unsafe { GetCursorPos(&mut pt) };
                    let dx = pt.x - state.drag_start_x;
                    if dx.abs() >= 4 {
                        state.drag_moved = true;
                    }
                    if state.drag_moved {
                        let new_offset = state.drag_start_offset - dx;
                        let max_off = (state.tb_rect.right - state.tb_rect.left - state.win_w - 8).max(4);
                        state.offset_from_right = new_offset.clamp(4, max_off);
                        state.win_x = state.tb_rect.right - state.offset_from_right - state.win_w;
                        unsafe {
                            SetWindowPos(
                                hwnd,
                                HWND_TOPMOST,
                                state.win_x,
                                state.win_y,
                                state.win_w,
                                state.win_h,
                                SWP_NOACTIVATE | SWP_SHOWWINDOW,
                            );
                        }
                    }
                }
                return 0;
            }
            WM_MOUSELEAVE_MSG => {
                state.tracking_leave = false;
                if state.hovered && !state.dragging {
                    state.hovered = false;
                    render_widget(hwnd, state);
                }
                return 0;
            }
            WM_LBUTTONDOWN => {
                let mut pt = POINT { x: 0, y: 0 };
                unsafe {
                    GetCursorPos(&mut pt);
                    SetCapture(hwnd);
                }
                state.dragging = true;
                state.drag_moved = false;
                state.drag_start_x = pt.x;
                state.drag_start_offset = state.offset_from_right;
                render_widget(hwnd, state);
                return 0;
            }
            WM_LBUTTONUP => {
                if state.dragging {
                    unsafe { ReleaseCapture() };
                    let was_drag = state.drag_moved;
                    state.dragging = false;
                    state.drag_moved = false;
                    render_widget(hwnd, state);
                    if was_drag {
                        let mut cfg = AppConfig::load();
                        cfg.secondary_tray_offset_x = state.offset_from_right;
                        cfg.save();
                        unsafe { PostMessageW(state.parent_hwnd, WM_CONFIG_CHANGED, 0, 0) };
                    } else {
                        open_task_manager();
                    }
                    return 0;
                }
                open_task_manager();
                return 0;
            }
            WM_MBUTTONUP => {
                unsafe { PostMessageW(state.parent_hwnd, WM_SHOW_DASHBOARD, 0, 0) };
                return 0;
            }
            WM_RBUTTONUP => {
                unsafe { PostMessageW(state.parent_hwnd, WM_TRAY_ICON, 0, WM_RBUTTONUP as LPARAM) };
                return 0;
            }
            _ => {}
        }
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
