use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU8, Ordering};
use std::sync::Once;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush, DeleteDC,
    DeleteObject, EndPaint, FillRect, InvalidateRect, SelectObject, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindow, GetWindowRect,
    IsWindowVisible, RegisterClassW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow,
    CS_HREDRAW, CS_VREDRAW, GW_HWNDPREV, HWND_TOPMOST, LWA_COLORKEY, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WM_ERASEBKGND, WM_PAINT,
};

const BORDER_CLASS: &str = "RocaPinBorderOverlay";
static REGISTER_ONCE: Once = Once::new();
static BORDER_COLORREF: AtomicU32 = AtomicU32::new(0x0081B910); // BGR #10B981
static BORDER_COLORREF_2: AtomicU32 = AtomicU32::new(0x00465F06); // BGR #065F46
static BORDER_THICKNESS: AtomicI32 = AtomicI32::new(3);
static BORDER_EFFECT: AtomicU8 = AtomicU8::new(0); // 0=static, 1=pulse, 2=rainbow, 3=wave, 4=gradient
static ANIM_PHASE: AtomicU32 = AtomicU32::new(0);

pub const EFFECT_STATIC: u8 = 0;
pub const EFFECT_PULSE: u8 = 1;
pub const EFFECT_RAINBOW: u8 = 2;
pub const EFFECT_WAVE: u8 = 3;
pub const EFFECT_GRADIENT: u8 = 4;

pub fn parse_color_to_colorref(color_str: &str) -> u32 {
    let s = color_str.trim();
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 6 {
            if let (Ok(r), Ok(g), Ok(b)) = (
                u32::from_str_radix(&hex[0..2], 16),
                u32::from_str_radix(&hex[2..4], 16),
                u32::from_str_radix(&hex[4..6], 16),
            ) {
                let bgr = (b << 16) | (g << 8) | r;
                return if bgr == 0 { 0x00010101 } else { bgr };
            }
        }
    }
    match s.to_lowercase().as_str() {
        "blue" => 0x00F8BD38,   // #38BDF8
        "red" => 0x004444EF,    // #EF4444
        "purple" => 0x00F755A8, // #A855F7
        "orange" => 0x000B9EF5, // #F59E0B
        "cyan" => 0x00D4B606,   // #06B6D4
        "pink" => 0x009948EC,   // #EC4899
        "white" => 0x00FFFFFF,  // #FFFFFF
        _ => 0x0081B910,        // #10B981 (green)
    }
}

pub fn colorref_to_hex(bgr: u32) -> String {
    let r = bgr & 0xFF;
    let g = (bgr >> 8) & 0xFF;
    let b = (bgr >> 16) & 0xFF;
    format!("#{:02X}{:02X}{:02X}", r, g, b)
}

pub fn set_border_style(color_name: &str, color2_name: &str, thickness: i32, effect_name: &str) {
    let bgr1 = parse_color_to_colorref(color_name);
    let bgr2 = parse_color_to_colorref(color2_name);
    let effect = match effect_name {
        "pulse" => EFFECT_PULSE,
        "rainbow" => EFFECT_RAINBOW,
        "wave" => EFFECT_WAVE,
        "gradient" => EFFECT_GRADIENT,
        _ => EFFECT_STATIC,
    };
    BORDER_COLORREF.store(bgr1, Ordering::Relaxed);
    BORDER_COLORREF_2.store(bgr2, Ordering::Relaxed);
    BORDER_THICKNESS.store(thickness.clamp(1, 8), Ordering::Relaxed);
    BORDER_EFFECT.store(effect, Ordering::Relaxed);
}

fn lerp_colorref(c1: u32, c2: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let r1 = (c1 & 0xFF) as f32;
    let g1 = ((c1 >> 8) & 0xFF) as f32;
    let b1 = ((c1 >> 16) & 0xFF) as f32;
    let r2 = (c2 & 0xFF) as f32;
    let g2 = ((c2 >> 8) & 0xFF) as f32;
    let b2 = ((c2 >> 16) & 0xFF) as f32;
    let r = (r1 + (r2 - r1) * t) as u32;
    let g = (g1 + (g2 - g1) * t) as u32;
    let b = (b1 + (b2 - b1) * t) as u32;
    let out = (b << 16) | (g << 8) | r;
    if out == 0 { 0x00010101 } else { out }
}

pub fn is_animated() -> bool {
    BORDER_EFFECT.load(Ordering::Relaxed) != EFFECT_STATIC
}

pub fn advance_animation() -> bool {
    if !is_animated() {
        return false;
    }
    let next = ANIM_PHASE.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    // ~30 FPS (1 de cada 2 ticks de 16 ms) para animación fluida con bajo consumo
    next % 2 == 0
}

fn hsv_to_colorref(h_deg: f32, s: f32, v: f32) -> u32 {
    let h = h_deg.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let ri = ((r + m).clamp(0.0, 1.0) * 255.0) as u32;
    let gi = ((g + m).clamp(0.0, 1.0) * 255.0) as u32;
    let bi = ((b + m).clamp(0.0, 1.0) * 255.0) as u32;
    let bgr = (bi << 16) | (gi << 8) | ri;
    // Evitar 0x000000 porque es la clave de transparencia (LWA_COLORKEY)
    if bgr == 0 { 0x00010101 } else { bgr }
}

fn scale_colorref(bgr: u32, factor: f32) -> u32 {
    let f = factor.clamp(0.15, 1.0);
    let r = (((bgr & 0xFF) as f32) * f) as u32;
    let g = ((((bgr >> 8) & 0xFF) as f32) * f) as u32;
    let b = ((((bgr >> 16) & 0xFF) as f32) * f) as u32;
    let out = (b << 16) | (g << 8) | r;
    if out == 0 { 0x00010101 } else { out }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn get_visible_window_rect(target_hwnd: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    let res = DwmGetWindowAttribute(
        target_hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        (&mut rect as *mut RECT).cast(),
        core::mem::size_of::<RECT>() as u32,
    );
    if res.is_ok() && rect.right > rect.left && rect.bottom > rect.top {
        return Some(rect);
    }
    if GetWindowRect(target_hwnd, &mut rect).is_ok() {
        Some(rect)
    } else {
        None
    }
}

unsafe extern "system" fn border_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }
    if msg == WM_PAINT {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);

        let w = (rect.right - rect.left).max(1);
        let h = (rect.bottom - rect.top).max(1);
        let base_color = BORDER_COLORREF.load(Ordering::Relaxed);
        let base_color_2 = BORDER_COLORREF_2.load(Ordering::Relaxed);
        let effect = BORDER_EFFECT.load(Ordering::Relaxed);
        let phase = ANIM_PHASE.load(Ordering::Relaxed) as f32;
        let raw_thickness = BORDER_THICKNESS.load(Ordering::Relaxed).max(1);
        let thickness = raw_thickness.min((w / 2).max(1)).min((h / 2).max(1));

        // Doble buffer en memoria para evitar parpadeos
        let mem_dc = CreateCompatibleDC(hdc);
        let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
        let old_bmp = SelectObject(mem_dc, mem_bmp);

        if effect == EFFECT_WAVE || effect == EFFECT_GRADIENT {
            // Ola RGB o degradado fluido entre Color 1 y Color 2 recorriendo el perímetro
            let seg_h = (w / 14).clamp(1, 28);
            let seg_v = (h / 14).clamp(1, 28);
            let total = (seg_h * 2 + seg_v * 2).max(1) as f32;
            let hue_shift = phase * 0.85;
            let grad_shift = phase * 0.024;
            let mut idx = 0.0f32;

            let pick_color = |i: f32| -> u32 {
                if effect == EFFECT_WAVE {
                    hsv_to_colorref(hue_shift + (i / total) * 360.0, 0.92, 1.0)
                } else {
                    let angle = (i / total) * std::f32::consts::TAU - grad_shift;
                    let t = 0.5 - 0.5 * angle.cos();
                    lerp_colorref(base_color, base_color_2, t)
                }
            };

            // Arriba (izq -> der)
            for s in 0..seg_h {
                let x0 = s * w / seg_h;
                let x1 = (s + 1) * w / seg_h;
                let brush = CreateSolidBrush(COLORREF(pick_color(idx)));
                let r = RECT { left: x0, top: 0, right: x1, bottom: thickness };
                FillRect(mem_dc, &r, brush);
                let _ = DeleteObject(brush);
                idx += 1.0;
            }
            // Derecha (arriba -> abajo)
            for s in 0..seg_v {
                let y0 = s * h / seg_v;
                let y1 = (s + 1) * h / seg_v;
                let brush = CreateSolidBrush(COLORREF(pick_color(idx)));
                let r = RECT { left: (w - thickness).max(0), top: y0, right: w, bottom: y1 };
                FillRect(mem_dc, &r, brush);
                let _ = DeleteObject(brush);
                idx += 1.0;
            }
            // Abajo (der -> izq)
            for s in 0..seg_h {
                let x1 = w - s * w / seg_h;
                let x0 = w - (s + 1) * w / seg_h;
                let brush = CreateSolidBrush(COLORREF(pick_color(idx)));
                let r = RECT { left: x0, top: (h - thickness).max(0), right: x1, bottom: h };
                FillRect(mem_dc, &r, brush);
                let _ = DeleteObject(brush);
                idx += 1.0;
            }
            // Izquierda (abajo -> arriba)
            for s in 0..seg_v {
                let y1 = h - s * h / seg_v;
                let y0 = h - (s + 1) * h / seg_v;
                let brush = CreateSolidBrush(COLORREF(pick_color(idx)));
                let r = RECT { left: 0, top: y0, right: thickness, bottom: y1 };
                FillRect(mem_dc, &r, brush);
                let _ = DeleteObject(brush);
                idx += 1.0;
            }
        } else {
            let color = match effect {
                EFFECT_PULSE => {
                    let wave = (phase * 0.028).sin() * 0.5 + 0.5; // 0..1
                    scale_colorref(base_color, 0.30 + 0.70 * wave)
                }
                EFFECT_RAINBOW => hsv_to_colorref(phase * 0.70, 0.90, 1.0),
                _ => base_color,
            };
            let brush = CreateSolidBrush(COLORREF(color));
            // 4 barras de borde sólidas (sin solaparse ni borrar primero todo el área)
            let top_bar = RECT { left: 0, top: 0, right: w, bottom: thickness };
            let bottom_bar = RECT { left: 0, top: (h - thickness).max(0), right: w, bottom: h };
            let left_bar = RECT { left: 0, top: thickness, right: thickness, bottom: (h - thickness).max(thickness) };
            let right_bar = RECT { left: (w - thickness).max(thickness), top: thickness, right: w, bottom: (h - thickness).max(thickness) };
            FillRect(mem_dc, &top_bar, brush);
            FillRect(mem_dc, &bottom_bar, brush);
            if left_bar.bottom > left_bar.top {
                FillRect(mem_dc, &left_bar, brush);
                FillRect(mem_dc, &right_bar, brush);
            }
            let _ = DeleteObject(brush);
        }

        // Interior negro = transparente gracias a LWA_COLORKEY
        if w > thickness * 2 && h > thickness * 2 {
            let inner = RECT {
                left: thickness,
                top: thickness,
                right: w - thickness,
                bottom: h - thickness,
            };
            let black_brush = CreateSolidBrush(COLORREF(0x00000000));
            FillRect(mem_dc, &inner, black_brush);
            let _ = DeleteObject(black_brush);
        }

        let _ = BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);

        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(mem_bmp);
        let _ = DeleteDC(mem_dc);

        let _ = EndPaint(hwnd, &ps);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn ensure_class_registered() {
    REGISTER_ONCE.call_once(|| unsafe {
        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let class_w = to_wide(BORDER_CLASS);
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(border_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: PCWSTR(class_w.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
    });
}

pub fn create_border_overlay() -> Option<isize> {
    ensure_class_registered();
    unsafe {
        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let class_w = to_wide(BORDER_CLASS);
        let title_w = to_wide("");
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            PCWSTR(class_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_POPUP,
            0,
            0,
            100,
            100,
            None,
            None,
            hinstance,
            None,
        )
        .ok()?;

        // Negro (0x000000) será 100% transparente
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0x00000000), 255, LWA_COLORKEY);
        Some(hwnd.0 as isize)
    }
}

unsafe fn is_target_above_border(target_hwnd: HWND, border_hwnd: HWND) -> bool {
    let mut cur = border_hwnd;
    for _ in 0..64 {
        let Ok(prev) = GetWindow(cur, GW_HWNDPREV) else {
            break;
        };
        if prev.0.is_null() {
            break;
        }
        if prev == target_hwnd {
            return true;
        }
        cur = prev;
    }
    false
}

pub fn update_border_overlay(border_hwnd_val: isize, target_hwnd: HWND, visible: bool) {
    let border_hwnd = HWND(border_hwnd_val as *mut core::ffi::c_void);
    unsafe {
        if !visible {
            let _ = ShowWindow(border_hwnd, SW_HIDE);
            return;
        }
        let Some(rect) = get_visible_window_rect(target_hwnd) else {
            let _ = ShowWindow(border_hwnd, SW_HIDE);
            return;
        };
        let mut cur_rect = RECT::default();
        let _ = GetWindowRect(border_hwnd, &mut cur_rect);
        let was_visible = IsWindowVisible(border_hwnd).as_bool();

        let new_w = (rect.right - rect.left).max(2);
        let new_h = (rect.bottom - rect.top).max(2);
        let cur_w = cur_rect.right - cur_rect.left;
        let cur_h = cur_rect.bottom - cur_rect.top;
        let moved = cur_rect.left != rect.left || cur_rect.top != rect.top;
        let resized = cur_w != new_w || cur_h != new_h;
        let z_buried = was_visible && is_target_above_border(target_hwnd, border_hwnd);

        if !was_visible || moved || resized || z_buried {
            let mut flags = SWP_NOACTIVATE;
            if !moved && !resized && was_visible {
                flags |= SWP_NOMOVE | SWP_NOSIZE;
            } else if !resized && was_visible {
                flags |= SWP_NOSIZE;
            }
            let _ = SetWindowPos(
                border_hwnd,
                HWND_TOPMOST,
                rect.left,
                rect.top,
                new_w,
                new_h,
                flags,
            );
            if !was_visible {
                let _ = ShowWindow(border_hwnd, SW_SHOWNOACTIVATE);
            }
            if !was_visible || resized {
                let _ = InvalidateRect(border_hwnd, None, false);
            }
        }
    }
}

pub fn invalidate_border(border_hwnd_val: isize) {
    let border_hwnd = HWND(border_hwnd_val as *mut core::ffi::c_void);
    unsafe {
        let _ = InvalidateRect(border_hwnd, None, false);
    }
}

pub fn destroy_border_overlay(border_hwnd_val: isize) {
    let border_hwnd = HWND(border_hwnd_val as *mut core::ffi::c_void);
    unsafe {
        let _ = DestroyWindow(border_hwnd);
    }
}
