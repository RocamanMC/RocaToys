//! VM Paste nativo en Rust: lee el portapapeles de Windows y escribe el texto
//! en la ventana activa (QEMU/virt-manager tty1, Proxmox/noVNC, VirtualBox, VMware)
//! usando scancodes físicos IBM Set-1 adaptados a teclado español (ISO ES).

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
    MAPVK_VK_TO_VSC, MapVirtualKeyW, VK_ESCAPE, VkKeyScanW, keybd_event,
};

const CF_UNICODETEXT: u32 = 13;
const SC_LSHIFT: u8 = 0x2A;
const SC_RALT: u8 = 0x38;
const SC_ENTER: u8 = 0x1C;
const SC_TAB: u8 = 0x0F;

static CANCEL_FLAG: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Solicita detener una escritura en curso.
pub fn cancel() {
    CANCEL_FLAG.store(true, Ordering::SeqCst);
}

pub fn is_running() -> bool {
    RUNNING.load(Ordering::SeqCst)
}

/// Representación de una pulsación física: `(scancode, shift, alt_gr)`.
pub fn map_es_scancode(ch: char) -> Option<(u8, bool, bool)> {
    Some(match ch {
        ' ' => (0x39, false, false),
        '\'' => (0x0C, false, false),
        '-' => (0x35, false, false),
        '_' => (0x35, true, false),
        ';' => (0x33, true, false),
        ':' => (0x34, true, false),
        ',' => (0x33, false, false),
        '.' => (0x34, false, false),
        '\\' => (0x29, false, true),
        '|' => (0x02, false, true),
        '@' => (0x03, false, true),
        '#' => (0x04, false, true),
        '~' => (0x05, false, true),
        '[' => (0x1A, false, true),
        ']' => (0x1B, false, true),
        '{' => (0x28, false, true),
        '}' => (0x2B, false, true),
        '+' => (0x1B, false, false),
        '*' => (0x37, false, false),
        '<' => (0x56, false, false),
        '>' => (0x56, true, false),
        '/' => (0x08, true, false),
        '&' => (0x07, true, false),
        '=' => (0x0B, true, false),
        '(' => (0x09, true, false),
        ')' => (0x0A, true, false),
        '"' => (0x03, true, false),
        '!' => (0x02, true, false),
        '?' => (0x0C, true, false),
        '$' => (0x05, true, false),
        '%' => (0x06, true, false),
        '\t' => (SC_TAB, false, false),
        _ => return None,
    })
}

fn tap_scan(scan: u8, shift: bool, alt_gr: bool, hold_ms: u64) {
    unsafe {
        if shift {
            keybd_event(0, SC_LSHIFT, KEYEVENTF_SCANCODE, 0);
            thread::sleep(Duration::from_millis(15));
        }
        if alt_gr {
            keybd_event(0, SC_RALT, KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY, 0);
            thread::sleep(Duration::from_millis(15));
        }

        keybd_event(0, scan, KEYEVENTF_SCANCODE, 0);
        thread::sleep(Duration::from_millis(hold_ms.max(15)));
        keybd_event(0, scan, KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP, 0);

        if alt_gr {
            thread::sleep(Duration::from_millis(15));
            keybd_event(
                0,
                SC_RALT,
                KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP,
                0,
            );
        }
        if shift {
            thread::sleep(Duration::from_millis(15));
            keybd_event(0, SC_LSHIFT, KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP, 0);
        }
    }
}

fn tap_char_fallback(ch: char, hold_ms: u64) {
    let mut buf = [0u16; 2];
    let encoded = ch.encode_utf16(&mut buf);
    if encoded.len() != 1 {
        return;
    }
    let packed = unsafe { VkKeyScanW(encoded[0]) };
    if packed == -1 {
        return;
    }
    let vk = (packed & 0xFF) as u32;
    let mods = (packed >> 8) & 0xFF;
    let shift = (mods & 1) != 0;
    let alt_gr = (mods & 6) == 6;
    let scan = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_VSC) } as u8;
    if scan == 0 {
        return;
    }
    tap_scan(scan, shift, alt_gr, hold_ms);
}

fn escape_pressed() -> bool {
    unsafe { (GetAsyncKeyState(VK_ESCAPE as i32) as u16 & 0x8000) != 0 }
}

fn read_clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        let result = if !handle.is_null() {
            let ptr = GlobalLock(handle) as *const u16;
            if ptr.is_null() {
                None
            } else {
                let mut len = 0usize;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let out = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                GlobalUnlock(handle);
                Some(out)
            }
        } else {
            None
        };
        CloseClipboard();
        result
    }
}

/// Escribe `text` en la ventana activa tras una cuenta atrás.
/// Si se pulsa `Escape` durante la espera o la escritura, se cancela al instante.
pub fn type_text(text: &str, countdown_s: u64, delay_ms: u64, line_delay_ms: u64) {
    if text.is_empty() {
        return;
    }
    CANCEL_FLAG.store(false, Ordering::SeqCst);
    RUNNING.store(true, Ordering::SeqCst);

    let total_ticks = countdown_s.saturating_mul(10);
    for _ in 0..total_ticks {
        if CANCEL_FLAG.load(Ordering::SeqCst) || escape_pressed() {
            RUNNING.store(false, Ordering::SeqCst);
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }

    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();

    for (line_idx, line) in lines.iter().enumerate() {
        if CANCEL_FLAG.load(Ordering::SeqCst) || escape_pressed() {
            break;
        }
        for ch in line.chars() {
            if CANCEL_FLAG.load(Ordering::SeqCst) || escape_pressed() {
                break;
            }
            if let Some((scan, shift, alt_gr)) = map_es_scancode(ch) {
                tap_scan(scan, shift, alt_gr, 20);
            } else {
                tap_char_fallback(ch, 20);
            }
            if delay_ms > 0 {
                let extra = if ch == ' ' { 20 } else { 0 };
                thread::sleep(Duration::from_millis(delay_ms + extra));
            }
        }
        if !CANCEL_FLAG.load(Ordering::SeqCst) && !escape_pressed() && line_idx + 1 < lines.len() {
            tap_scan(SC_ENTER, false, false, 20);
            if line_delay_ms > 0 {
                thread::sleep(Duration::from_millis(line_delay_ms));
            }
        }
    }

    RUNNING.store(false, Ordering::SeqCst);
}

/// Lanza VM Paste en segundo plano leyendo el portapapeles de Windows.
pub fn paste_clipboard_async(countdown_s: u64, delay_ms: u64, line_delay_ms: u64) -> Result<String, String> {
    if is_running() {
        cancel();
        return Ok("VM Paste cancelado".to_owned());
    }
    let text = read_clipboard_text()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "El portapapeles está vacío".to_owned())?;
    let chars = text.chars().count();
    thread::spawn(move || {
        type_text(&text, countdown_s, delay_ms, line_delay_ms);
    });
    Ok(format!("VM Paste en {countdown_s} s ({chars} chars · Esc cancela)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_critical_iso_es_scancodes() {
        assert_eq!(map_es_scancode(' '), Some((0x39, false, false)));
        assert_eq!(map_es_scancode('\''), Some((0x0C, false, false)));
        assert_eq!(map_es_scancode('-'), Some((0x35, false, false)));
        assert_eq!(map_es_scancode('_'), Some((0x35, true, false)));
        assert_eq!(map_es_scancode(';'), Some((0x33, true, false)));
        assert_eq!(map_es_scancode(':'), Some((0x34, true, false)));
        assert_eq!(map_es_scancode('\\'), Some((0x29, false, true)));
        assert_eq!(map_es_scancode('|'), Some((0x02, false, true)));
        assert_eq!(map_es_scancode('@'), Some((0x03, false, true)));
        assert_eq!(map_es_scancode('#'), Some((0x04, false, true)));
        assert_eq!(map_es_scancode('['), Some((0x1A, false, true)));
        assert_eq!(map_es_scancode(']'), Some((0x1B, false, true)));
        assert_eq!(map_es_scancode('{'), Some((0x28, false, true)));
        assert_eq!(map_es_scancode('}'), Some((0x2B, false, true)));
        assert_eq!(map_es_scancode('<'), Some((0x56, false, false)));
        assert_eq!(map_es_scancode('>'), Some((0x56, true, false)));
    }
}
