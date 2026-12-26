use crate::color::Rgb;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleBitmap,
    CreateCompatibleDC, CreateFontW, CreateSolidBrush, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    EndPaint, FillRect, FrameRect, GetDC, GetDIBits, GetMonitorInfoW, InvalidateRect,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, PAINTSTRUCT, ReleaseDC, SRCCOPY,
    SelectObject, SetBkMode, SetTextColor, StretchBlt, TRANSPARENT, TextOutW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    HWND_TOPMOST, IDC_CROSS, KillTimer, LoadCursorW, MSG, PostQuitMessage, RegisterClassW,
    SW_SHOWNA, SWP_NOACTIVATE, SWP_NOSIZE, SetTimer, SetWindowPos, ShowWindow, TranslateMessage,
    WM_DESTROY, WM_ERASEBKGND, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

const TIMER_ID: usize = 1;
const GRID_N: i32 = 11; // 11x11 pixels around cursor
const CELL: i32 = 14; // each zoomed pixel is 14x14 px
const PAD: i32 = 10;
const GRID_PX: i32 = GRID_N * CELL; // 154px
const FOOTER_H: i32 = 58;
const WIN_W: i32 = GRID_PX + PAD * 2; // 174px
const WIN_H: i32 = PAD + GRID_PX + 8 + FOOTER_H + PAD; // 240px

static PICKED_FLAG: AtomicBool = AtomicBool::new(false);
static CANCELLED_FLAG: AtomicBool = AtomicBool::new(false);
static PICKED_RGB: AtomicU32 = AtomicU32::new(0);
static LAST_CURSOR_X: AtomicU32 = AtomicU32::new(0);
static LAST_CURSOR_Y: AtomicU32 = AtomicU32::new(0);
static INITIAL_LBUTTON_DOWN: AtomicBool = AtomicBool::new(false);

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn rgb_ref(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

unsafe fn compute_window_pos(pt: POINT) -> (i32, i32) {
    unsafe {
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmon, &mut mi) != 0 {
            let mut x = pt.x + 22;
            let mut y = pt.y + 22;
            if x + WIN_W > mi.rcWork.right {
                x = pt.x - WIN_W - 18;
            }
            if y + WIN_H > mi.rcWork.bottom {
                y = pt.y - WIN_H - 18;
            }
            (x, y)
        } else {
            (pt.x + 22, pt.y + 22)
        }
    }
}

unsafe fn sample_pixel(x: i32, y: i32) -> Rgb {
    unsafe {
        let hdc = GetDC(std::ptr::null_mut());
        let mem_dc = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, 1, 1);
        let old = SelectObject(mem_dc, bmp);
        BitBlt(mem_dc, 0, 0, 1, 1, hdc, x, y, SRCCOPY);
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = 1;
        bmi.bmiHeader.biHeight = -1;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let mut px = [0u8; 4];
        GetDIBits(
            mem_dc,
            bmp,
            0,
            1,
            px.as_mut_ptr() as *mut _,
            &mut bmi,
            DIB_RGB_COLORS,
        );
        SelectObject(mem_dc, old);
        DeleteObject(bmp);
        DeleteDC(mem_dc);
        ReleaseDC(std::ptr::null_mut(), hdc);
        Rgb {
            r: px[2],
            g: px[1],
            b: px[0],
        }
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_ERASEBKGND => 1,
            WM_TIMER => {
                if wparam == TIMER_ID {
                    let lbtn = (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0;
                    let rbtn = (GetAsyncKeyState(VK_RBUTTON as i32) as u16 & 0x8000) != 0;
                    let esc = (GetAsyncKeyState(VK_ESCAPE as i32) as u16 & 0x8000) != 0;

                    if !lbtn {
                        INITIAL_LBUTTON_DOWN.store(false, Ordering::Relaxed);
                    }

                    if esc || rbtn {
                        CANCELLED_FLAG.store(true, Ordering::Relaxed);
                        KillTimer(hwnd, TIMER_ID);
                        DestroyWindow(hwnd);
                        return 0;
                    }

                    let mut pt = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut pt);
                    LAST_CURSOR_X.store(pt.x as u32, Ordering::Relaxed);
                    LAST_CURSOR_Y.store(pt.y as u32, Ordering::Relaxed);

                    if lbtn && !INITIAL_LBUTTON_DOWN.load(Ordering::Relaxed) {
                        let c = sample_pixel(pt.x, pt.y);
                        PICKED_RGB.store(c.to_u32(), Ordering::Relaxed);
                        PICKED_FLAG.store(true, Ordering::Relaxed);
                        KillTimer(hwnd, TIMER_ID);
                        DestroyWindow(hwnd);
                        return 0;
                    }

                    let (wx, wy) = compute_window_pos(pt);
                    SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        wx,
                        wy,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                0
            }
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let win_dc = BeginPaint(hwnd, &mut ps);

                // Doble buffer en memoria: cero parpadeo
                let mem_dc = CreateCompatibleDC(win_dc);
                let mem_bmp = CreateCompatibleBitmap(win_dc, WIN_W, WIN_H);
                let old_bmp = SelectObject(mem_dc, mem_bmp);

                // Fondo oscuro
                let bg_brush = CreateSolidBrush(rgb_ref(0x14, 0x14, 0x12));
                FillRect(
                    mem_dc,
                    &RECT { left: 0, top: 0, right: WIN_W, bottom: WIN_H },
                    bg_brush,
                );
                DeleteObject(bg_brush);

                // Borde esmeralda alrededor de toda la lupa
                let accent_brush = CreateSolidBrush(rgb_ref(0x1c, 0xf5, 0x8b));
                FrameRect(
                    mem_dc,
                    &RECT { left: 0, top: 0, right: WIN_W, bottom: WIN_H },
                    accent_brush,
                );

                let cx = LAST_CURSOR_X.load(Ordering::Relaxed) as i32;
                let cy = LAST_CURSOR_Y.load(Ordering::Relaxed) as i32;
                let half = GRID_N / 2;

                // Captura y zoom del área alrededor del cursor
                let screen_dc = GetDC(std::ptr::null_mut());
                StretchBlt(
                    mem_dc,
                    PAD,
                    PAD,
                    GRID_PX,
                    GRID_PX,
                    screen_dc,
                    cx - half,
                    cy - half,
                    GRID_N,
                    GRID_N,
                    SRCCOPY,
                );
                ReleaseDC(std::ptr::null_mut(), screen_dc);

                // Borde fino alrededor de la cuadrícula de píxeles
                let grid_border = CreateSolidBrush(rgb_ref(0x3a, 0x3d, 0x39));
                FrameRect(
                    mem_dc,
                    &RECT {
                        left: PAD - 1,
                        top: PAD - 1,
                        right: PAD + GRID_PX + 1,
                        bottom: PAD + GRID_PX + 1,
                    },
                    grid_border,
                );
                DeleteObject(grid_border);

                // Retícula central de doble contraste (negro fuera, verde dentro)
                let rx = PAD + half * CELL;
                let ry = PAD + half * CELL;
                let black_brush = CreateSolidBrush(rgb_ref(0x00, 0x00, 0x00));
                FrameRect(
                    mem_dc,
                    &RECT { left: rx - 1, top: ry - 1, right: rx + CELL + 1, bottom: ry + CELL + 1 },
                    black_brush,
                );
                DeleteObject(black_brush);
                FrameRect(
                    mem_dc,
                    &RECT { left: rx, top: ry, right: rx + CELL, bottom: ry + CELL },
                    accent_brush,
                );
                FrameRect(
                    mem_dc,
                    &RECT { left: rx + 1, top: ry + 1, right: rx + CELL - 1, bottom: ry + CELL - 1 },
                    accent_brush,
                );
                DeleteObject(accent_brush);

                // Panel inferior: tarjeta del swatch + HEX + RGB
                let footer_top = PAD + GRID_PX + 8;
                let card_brush = CreateSolidBrush(rgb_ref(0x1f, 0x20, 0x1c));
                FillRect(
                    mem_dc,
                    &RECT {
                        left: PAD,
                        top: footer_top,
                        right: WIN_W - PAD,
                        bottom: footer_top + FOOTER_H,
                    },
                    card_brush,
                );
                DeleteObject(card_brush);

                let c = sample_pixel(cx, cy);
                let sw_left = PAD + 8;
                let sw_top = footer_top + 11;
                let sw_size = 36;
                let sw_brush = CreateSolidBrush(rgb_ref(c.r, c.g, c.b));
                FillRect(
                    mem_dc,
                    &RECT {
                        left: sw_left,
                        top: sw_top,
                        right: sw_left + sw_size,
                        bottom: sw_top + sw_size,
                    },
                    sw_brush,
                );
                DeleteObject(sw_brush);

                // Borde claro alrededor del swatch para que incluso colores oscuros se vean nítidos
                let sw_border = CreateSolidBrush(rgb_ref(0xd4, 0xde, 0xd8));
                FrameRect(
                    mem_dc,
                    &RECT {
                        left: sw_left - 1,
                        top: sw_top - 1,
                        right: sw_left + sw_size + 1,
                        bottom: sw_top + sw_size + 1,
                    },
                    sw_border,
                );
                DeleteObject(sw_border);

                SetBkMode(mem_dc, TRANSPARENT as i32);
                let font_name = to_wide("Consolas");
                let font = CreateFontW(19, 0, 0, 0, 700, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
                let old_font = SelectObject(mem_dc, font);
                SetTextColor(mem_dc, rgb_ref(0xff, 0xff, 0xff));
                let hex = to_wide(&c.to_hex());
                TextOutW(
                    mem_dc,
                    sw_left + sw_size + 10,
                    footer_top + 10,
                    hex.as_ptr(),
                    (hex.len() - 1) as i32,
                );

                let small_font =
                    CreateFontW(13, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
                SelectObject(mem_dc, small_font);
                SetTextColor(mem_dc, rgb_ref(0xb4, 0xc2, 0xb8));
                let rgb_txt = to_wide(&format!("{},{},{}", c.r, c.g, c.b));
                TextOutW(
                    mem_dc,
                    sw_left + sw_size + 10,
                    footer_top + 32,
                    rgb_txt.as_ptr(),
                    (rgb_txt.len() - 1) as i32,
                );

                SelectObject(mem_dc, old_font);
                DeleteObject(font);
                DeleteObject(small_font);

                // Volcar frame completo de golpe
                BitBlt(win_dc, 0, 0, WIN_W, WIN_H, mem_dc, 0, 0, SRCCOPY);
                SelectObject(mem_dc, old_bmp);
                DeleteObject(mem_bmp);
                DeleteDC(mem_dc);

                EndPaint(hwnd, &ps);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/// Abre la lupa flotante en pantalla. Devuelve `Some(Rgb)` al hacer clic izquierdo, `None` al cancelar.
pub fn pick_screen_color() -> Option<Rgb> {
    PICKED_FLAG.store(false, Ordering::Relaxed);
    CANCELLED_FLAG.store(false, Ordering::Relaxed);

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let lbtn_now = (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0;
        INITIAL_LBUTTON_DOWN.store(lbtn_now, Ordering::Relaxed);

        let hinstance = GetModuleHandleW(std::ptr::null());
        let cls_name = to_wide("RocaColorLoupeClass");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_CROSS),
            lpszClassName: cls_name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        LAST_CURSOR_X.store(pt.x as u32, Ordering::Relaxed);
        LAST_CURSOR_Y.store(pt.y as u32, Ordering::Relaxed);
        let (wx, wy) = compute_window_pos(pt);

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls_name.as_ptr(),
            to_wide("RocaColor").as_ptr(),
            WS_POPUP,
            wx,
            wy,
            WIN_W,
            WIN_H,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return None;
        }
        ShowWindow(hwnd, SW_SHOWNA);
        SetTimer(hwnd, TIMER_ID, 25, None);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    if PICKED_FLAG.load(Ordering::Relaxed) && !CANCELLED_FLAG.load(Ordering::Relaxed) {
        let v = PICKED_RGB.load(Ordering::Relaxed);
        Some(Rgb {
            r: ((v >> 16) & 0xff) as u8,
            g: ((v >> 8) & 0xff) as u8,
            b: (v & 0xff) as u8,
        })
    } else {
        None
    }
}
