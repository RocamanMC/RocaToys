use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN, HOT_KEY_MODIFIERS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextW, IsIconic, IsWindow,
    IsWindowVisible, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST, LWA_ALPHA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SW_RESTORE, SW_SHOWNOACTIVATE, WS_EX_LAYERED, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

pub fn hwnd_to_isize(hwnd: HWND) -> isize {
    hwnd.0 as isize
}

pub fn isize_to_hwnd(val: isize) -> HWND {
    HWND(val as *mut core::ffi::c_void)
}

pub fn get_foreground_hwnd() -> Option<HWND> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        None
    } else {
        Some(hwnd)
    }
}

pub fn is_valid_window(hwnd: HWND) -> bool {
    unsafe { IsWindow(hwnd).as_bool() }
}

pub fn get_window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if len <= 0 {
        return format!("Ventana (0x{:X})", hwnd_to_isize(hwnd));
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

pub fn is_topmost(hwnd: HWND) -> bool {
    let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    (ex_style & WS_EX_TOPMOST.0) != 0
}

pub fn is_minimized(hwnd: HWND) -> bool {
    unsafe { IsIconic(hwnd).as_bool() }
}

pub fn set_topmost(hwnd: HWND, topmost: bool) {
    let insert_after = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
    let flags = if topmost {
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW
    } else {
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE
    };
    unsafe {
        let _ = SetWindowPos(hwnd, insert_after, 0, 0, 0, 0, flags);
    }
}

pub fn restore_no_activate(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
    }
}

pub fn is_window_visible(hwnd: HWND) -> bool {
    unsafe { IsWindowVisible(hwnd).as_bool() }
}

pub fn show_no_activate(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

pub fn get_window_rect(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe {
        if GetWindowRect(hwnd, &mut r).is_ok() {
            Some(r)
        } else {
            None
        }
    }
}

pub fn set_window_rect_topmost(hwnd: HWND, r: RECT) {
    let w = (r.right - r.left).max(50);
    let h = (r.bottom - r.top).max(50);
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            r.left,
            r.top,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

pub fn set_opacity(hwnd: HWND, alpha: Option<u8>) {
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        match alpha {
            Some(a) => {
                if (ex_style & WS_EX_LAYERED.0) == 0 {
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (ex_style | WS_EX_LAYERED.0) as isize);
                }
                let _ = SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), a, LWA_ALPHA);
            }
            None => {
                if (ex_style & WS_EX_LAYERED.0) != 0 {
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (ex_style & !WS_EX_LAYERED.0) as isize);
                }
            }
        }
    }
}

pub fn set_click_through(hwnd: HWND, enabled: bool) {
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let new_style = if enabled {
            ex_style | WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0
        } else {
            ex_style & !WS_EX_TRANSPARENT.0
        };
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style as isize);
    }
}

pub fn parse_hotkey(modifiers_str: &str, key_str: &str) -> (HOT_KEY_MODIFIERS, u32) {
    let mut mods = HOT_KEY_MODIFIERS(0);
    for part in modifiers_str.to_lowercase().split('+') {
        match part.trim() {
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "alt" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            "win" | "super" => mods |= MOD_WIN,
            _ => {}
        }
    }
    if mods.0 == 0 {
        mods = MOD_CONTROL | MOD_ALT;
    }

    let vk = match key_str.trim().to_uppercase().as_str() {
        "SPACE" => 0x20,
        "TAB" => 0x09,
        "ENTER" | "RETURN" => 0x0D,
        "ESC" | "ESCAPE" => 0x1B,
        "F1" => 0x70,
        "F2" => 0x71,
        "F3" => 0x72,
        "F4" => 0x73,
        "F5" => 0x74,
        "F6" => 0x75,
        "F7" => 0x76,
        "F8" => 0x77,
        "F9" => 0x78,
        "F10" => 0x79,
        "F11" => 0x7A,
        "F12" => 0x7B,
        k if k.len() == 1 => {
            let ch = k.chars().next().unwrap();
            if ch.is_ascii_alphanumeric() {
                ch as u32
            } else {
                'T' as u32
            }
        }
        _ => 'T' as u32,
    };

    (mods, vk)
}

#[allow(dead_code)]
pub fn _unused_lparam(_: LPARAM) {}

pub fn play_pin_sound(pinned: bool) {
    std::thread::spawn(move || {
        use windows::core::PCWSTR;
        use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY};

        let tones: [(f32, u32); 2] = if pinned {
            [(587.0, 50), (880.0, 70)]
        } else {
            [(880.0, 50), (587.0, 70)]
        };

        let sr = 44100u32;
        let mut pcm = Vec::<u8>::new();
        for (freq, ms) in tones {
            let n = (sr * ms / 1000) as usize;
            for i in 0..n {
                let env_in = (i as f32 / (sr as f32 * 0.006)).min(1.0);
                let env_out = ((n - i) as f32 / (sr as f32 * 0.015)).min(1.0);
                let env = env_in * env_out;
                let sample = (2200.0 * env * (2.0 * std::f32::consts::PI * freq * i as f32 / sr as f32).sin()) as i16;
                pcm.extend_from_slice(&sample.to_le_bytes());
            }
        }

        let data_size = pcm.len() as u32;
        let riff_size = 36 + data_size;
        let mut wav = Vec::with_capacity(44 + pcm.len());
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&riff_size.to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&sr.to_le_bytes());
        wav.extend_from_slice(&(sr * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_size.to_le_bytes());
        wav.extend_from_slice(&pcm);

        unsafe {
            let _ = PlaySoundW(PCWSTR(wav.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC);
        }
        std::thread::sleep(std::time::Duration::from_millis(160));
    });
}
