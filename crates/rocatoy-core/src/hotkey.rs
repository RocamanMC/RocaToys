use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN, VK_BACK, VK_DELETE, VK_END, VK_ESCAPE, VK_F1,
    VK_F10, VK_F11, VK_F12, VK_F2, VK_F3, VK_F4, VK_F5, VK_F6, VK_F7, VK_F8, VK_F9, VK_HOME,
    VK_INSERT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_SNAPSHOT, VK_SPACE, VK_TAB,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub mods: u32,
    pub vk: u32,
}

/// Parsea una cadena como `"Ctrl+Alt+S"`, `"Impr Pant"` o `"Ctrl+Shift+Alt+V"`.
pub fn parse_hotkey(raw: &str) -> Option<Hotkey> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("off") {
        return None;
    }
    let mut mods = 0u32;
    let mut vk = None;
    for part in trimmed.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "alt" => mods |= MOD_ALT,
            "shift" | "mayus" => mods |= MOD_SHIFT,
            "win" | "super" | "meta" | "platform" => mods |= MOD_WIN,
            "printscreen" | "prtsc" | "prtscr" | "impr pant" | "imppnt" | "snapshot" => {
                vk = Some(u32::from(VK_SNAPSHOT))
            }
            "space" | "espacio" => vk = Some(u32::from(VK_SPACE)),
            "tab" => vk = Some(u32::from(VK_TAB)),
            "enter" | "return" => vk = Some(u32::from(VK_RETURN)),
            "escape" | "esc" => vk = Some(u32::from(VK_ESCAPE)),
            "backspace" => vk = Some(u32::from(VK_BACK)),
            "delete" | "supr" => vk = Some(u32::from(VK_DELETE)),
            "insert" => vk = Some(u32::from(VK_INSERT)),
            "home" | "inicio" => vk = Some(u32::from(VK_HOME)),
            "end" | "fin" => vk = Some(u32::from(VK_END)),
            "pageup" | "pgup" => vk = Some(u32::from(VK_PRIOR)),
            "pagedown" | "pgdn" => vk = Some(u32::from(VK_NEXT)),
            "f1" => vk = Some(u32::from(VK_F1)),
            "f2" => vk = Some(u32::from(VK_F2)),
            "f3" => vk = Some(u32::from(VK_F3)),
            "f4" => vk = Some(u32::from(VK_F4)),
            "f5" => vk = Some(u32::from(VK_F5)),
            "f6" => vk = Some(u32::from(VK_F6)),
            "f7" => vk = Some(u32::from(VK_F7)),
            "f8" => vk = Some(u32::from(VK_F8)),
            "f9" => vk = Some(u32::from(VK_F9)),
            "f10" => vk = Some(u32::from(VK_F10)),
            "f11" => vk = Some(u32::from(VK_F11)),
            "f12" => vk = Some(u32::from(VK_F12)),
            k if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => {
                vk = Some(u32::from(k.as_bytes()[0].to_ascii_uppercase()))
            }
            _ => return None,
        }
    }
    vk.map(|vk| Hotkey { mods, vk })
}

pub fn format_hotkey(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("off") {
        return "Sin asignar".to_owned();
    }
    trimmed
        .split('+')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| match p.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => "Ctrl".to_owned(),
            "alt" => "Alt".to_owned(),
            "shift" | "mayus" => "Shift".to_owned(),
            "win" | "super" | "meta" | "platform" => "Win".to_owned(),
            "printscreen" | "prtsc" | "prtscr" | "impr pant" | "imppnt" | "snapshot" => {
                "Impr Pant".to_owned()
            }
            "space" | "espacio" => "Espacio".to_owned(),
            other if other.len() == 1 => other.to_ascii_uppercase(),
            other => {
                let mut ch = other.chars();
                match ch.next() {
                    Some(first) => format!("{}{}", first.to_ascii_uppercase(), ch.as_str()),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_shortcuts() {
        assert_eq!(parse_hotkey("Ctrl+Alt+S"), Some(Hotkey { mods: MOD_CONTROL | MOD_ALT, vk: u32::from(b'S') }));
        assert_eq!(parse_hotkey("Impr Pant"), Some(Hotkey { mods: 0, vk: u32::from(VK_SNAPSHOT) }));
        assert_eq!(parse_hotkey("Off"), None);
        assert_eq!(format_hotkey("control+shift+v"), "Ctrl + Shift + V");
    }
}
