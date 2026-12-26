use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const MAX_HISTORY: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub fn to_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn to_rgb_string(self) -> String {
        format!("rgb({}, {}, {})", self.r, self.g, self.b)
    }

    pub fn to_hsl(self) -> (u16, u8, u8) {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let l = (max + min) * 0.5;
        let d = max - min;
        if d.abs() < f32::EPSILON {
            return (0, 0, (l * 100.0).round() as u8);
        }
        let s = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        let mut h = if (max - r).abs() < f32::EPSILON {
            (g - b) / d + if g < b { 6.0 } else { 0.0 }
        } else if (max - g).abs() < f32::EPSILON {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        h *= 60.0;
        (
            h.round() as u16 % 360,
            (s * 100.0).round() as u8,
            (l * 100.0).round() as u8,
        )
    }

    pub fn to_hsl_string(self) -> String {
        let (h, s, l) = self.to_hsl();
        format!("hsl({h}, {s}%, {l}%)")
    }

    pub fn is_light(self) -> bool {
        let luma = 0.299 * self.r as f32 + 0.587 * self.g as f32 + 0.114 * self.b as f32;
        luma > 155.0
    }

    pub fn nearest_tailwind(self) -> &'static str {
        let mut best_name = "black";
        let mut best_dist = u32::MAX;
        for &(name, cr, cg, cb) in TAILWIND_PALETTE {
            let dr = self.r as i32 - cr as i32;
            let dg = self.g as i32 - cg as i32;
            let db = self.b as i32 - cb as i32;
            let dist = (dr * dr + dg * dg + db * db) as u32;
            if dist < best_dist {
                best_dist = dist;
                best_name = name;
            }
        }
        best_name
    }
}

pub fn parse_hex(s: &str) -> Option<Rgb> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Rgb { r, g, b })
}

pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
    };
    const CF_UNICODETEXT: u32 = 13;

    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return Err("No se pudo abrir el portapapeles".to_owned());
        }
        EmptyClipboard();
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let mem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
        if !mem.is_null() {
            let dst = GlobalLock(mem) as *mut u16;
            if !dst.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                GlobalUnlock(mem);
                SetClipboardData(CF_UNICODETEXT, mem);
            }
        }
        CloseClipboard();
    }
    Ok(())
}

fn history_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("RocaToys").join("color-history.json")
}

pub fn load_history() -> Vec<Rgb> {
    let path = history_path();
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn push_history(color: Rgb) -> Vec<Rgb> {
    let mut list = load_history();
    list.retain(|&c| c != color);
    list.insert(0, color);
    list.truncate(MAX_HISTORY);
    let path = history_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&list) {
        let _ = std::fs::write(path, json);
    }
    list
}

const TAILWIND_PALETTE: &[(&str, u8, u8, u8)] = &[
    ("black", 0, 0, 0),
    ("white", 255, 255, 255),
    ("slate-50", 248, 250, 252),
    ("slate-200", 226, 232, 240),
    ("slate-400", 148, 163, 184),
    ("slate-500", 100, 116, 139),
    ("slate-700", 51, 65, 85),
    ("slate-900", 15, 23, 42),
    ("gray-100", 243, 244, 246),
    ("gray-300", 209, 213, 219),
    ("gray-500", 107, 114, 128),
    ("gray-700", 55, 65, 81),
    ("gray-900", 17, 24, 39),
    ("zinc-800", 39, 39, 42),
    ("zinc-950", 9, 9, 11),
    ("red-400", 248, 113, 113),
    ("red-500", 239, 68, 68),
    ("red-600", 220, 38, 38),
    ("red-700", 185, 28, 28),
    ("orange-400", 251, 146, 60),
    ("orange-500", 249, 115, 22),
    ("orange-600", 234, 88, 12),
    ("amber-400", 251, 191, 36),
    ("amber-500", 245, 158, 11),
    ("yellow-300", 253, 224, 71),
    ("yellow-400", 250, 204, 21),
    ("yellow-500", 234, 179, 8),
    ("lime-400", 163, 230, 53),
    ("lime-500", 132, 204, 22),
    ("green-400", 74, 222, 128),
    ("green-500", 34, 197, 94),
    ("green-600", 22, 163, 74),
    ("emerald-400", 52, 211, 153),
    ("emerald-500", 16, 185, 129),
    ("emerald-600", 5, 150, 105),
    ("teal-400", 45, 212, 191),
    ("teal-500", 20, 184, 166),
    ("cyan-400", 34, 211, 238),
    ("cyan-500", 6, 182, 212),
    ("sky-400", 56, 189, 248),
    ("sky-500", 14, 165, 233),
    ("blue-400", 96, 165, 250),
    ("blue-500", 59, 130, 246),
    ("blue-600", 37, 99, 235),
    ("blue-700", 29, 78, 216),
    ("indigo-400", 129, 140, 248),
    ("indigo-500", 99, 102, 241),
    ("indigo-600", 79, 70, 229),
    ("violet-500", 139, 92, 246),
    ("purple-500", 168, 85, 247),
    ("purple-600", 147, 51, 234),
    ("fuchsia-500", 217, 70, 239),
    ("pink-400", 244, 114, 182),
    ("pink-500", 236, 72, 153),
    ("rose-500", 244, 63, 94),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_formats_accurately() {
        let emerald = Rgb { r: 16, g: 185, b: 129 };
        assert_eq!(emerald.to_hex(), "#10B981");
        assert_eq!(emerald.to_rgb_string(), "rgb(16, 185, 129)");
        assert_eq!(emerald.to_hsl(), (160, 84, 39));
        assert_eq!(emerald.nearest_tailwind(), "emerald-500");
        assert_eq!(parse_hex("#10B981"), Some(emerald));
    }

    #[test]
    fn detects_gray_and_extremes() {
        assert_eq!(Rgb { r: 0, g: 0, b: 0 }.nearest_tailwind(), "black");
        assert_eq!(Rgb { r: 255, g: 255, b: 255 }.nearest_tailwind(), "white");
        assert_eq!(Rgb { r: 128, g: 128, b: 128 }.to_hsl().1, 0);
    }
}
