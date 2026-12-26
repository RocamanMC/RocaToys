use crate::autostart;
use crate::config::Config;
use std::cell::RefCell;
use std::sync::Once;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, FrameRect, InvalidateRect, RoundRect, SelectObject, SetBkMode, SetTextColor,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER,
    DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HFONT,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::Controls::Dialogs::{ChooseColorW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, SetFocus, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW,
    LoadIconW, PostMessageW, RegisterClassW, SendMessageW, SetWindowLongPtrW, SetWindowTextW,
    ShowWindow, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_OWNERDRAW, CBS_DROPDOWNLIST,
    CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBN_SELCHANGE, CW_USEDEFAULT, GWLP_USERDATA,
    GWLP_WNDPROC, SW_SHOW, WM_COMMAND, WM_CREATE, WM_CTLCOLORBTN, WM_CTLCOLORSTATIC, WM_DESTROY,
    WM_DRAWITEM, WM_KEYDOWN, WM_PAINT, WM_SETFONT, WM_SYSKEYDOWN, WNDCLASSW, WNDPROC, WS_BORDER,
    WS_CAPTION, WS_CHILD, WS_OVERLAPPED, WS_SYSMENU, WS_VISIBLE,
};

const SETTINGS_CLASS: &str = "RocaPinSettingsWindow";
static REGISTER_ONCE: Once = Once::new();

// Paleta oscura moderna (COLORREF = 0x00BBGGRR)
const COL_BG: u32 = 0x002A170F; // #0F172A
const COL_CARD: u32 = 0x003B291E; // #1E293B
const COL_CARD_BORDER: u32 = 0x00554133; // #334155
const COL_TEXT: u32 = 0x00F9F5F1; // #F1F5F9
const COL_MUTED: u32 = 0x00B8A394; // #94A3B8
const COL_ACCENT: u32 = 0x0081B910; // #10B981
const COL_BTN_SEC: u32 = 0x004A3829; // #29384A

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(20);

const ID_CHK_AUTOSTART: usize = 101;
const ID_CHK_BORDER: usize = 102;
const ID_CHK_RESTORE: usize = 103;
const ID_CHK_TOPMOST: usize = 104;
const ID_CHK_SOUND: usize = 105;
const ID_BTN_HOTKEY: usize = 106;
const ID_CMB_COLOR: usize = 107;
const ID_CMB_THICKNESS: usize = 108;
const ID_CMB_OPACITY: usize = 109;
const ID_BTN_SAVE: usize = 110;
const ID_CMB_EFFECT: usize = 111;
const ID_BTN_COLOR1_PICK: usize = 112;
const ID_CMB_COLOR2: usize = 113;
const ID_BTN_COLOR2_PICK: usize = 114;

static mut ORIG_BTN_PROC: WNDPROC = None;
static mut CAPTURING_HOTKEY: bool = false;
static mut CAPTURED_MODS: String = String::new();
static mut CAPTURED_KEY: String = String::new();
static mut CUSTOM_COLORS: [COLORREF; 16] = [COLORREF(0x00FFFFFF); 16];

const COLOR_PRESETS: &[(&str, &str)] = &[
    ("Verde", "#10B981"),
    ("Verde oscuro", "#065F46"),
    ("Azul", "#38BDF8"),
    ("Azul oscuro", "#1D4ED8"),
    ("Rojo", "#EF4444"),
    ("Morado", "#A855F7"),
    ("Naranja", "#F59E0B"),
    ("Cian", "#06B6D4"),
    ("Rosa", "#EC4899"),
    ("Blanco", "#FFFFFF"),
    ("Personalizado", ""),
];

const EFFECT_PRESETS: &[(&str, &str)] = &[
    ("Fijo (sin animación)", "static"),
    ("Pulso (respira)", "pulse"),
    ("Degradado 2 colores", "gradient"),
    ("Arcoíris (degradado)", "rainbow"),
    ("Ola RGB (streamer)", "wave"),
];

const THICKNESS_PRESETS: &[(&str, i32)] = &[
    ("2 px", 2),
    ("3 px", 3),
    ("4 px", 4),
    ("5 px", 5),
];

const OPACITY_PRESETS: &[(&str, u8)] = &[
    ("50%", 128),
    ("70%", 178),
    ("80%", 204),
    ("90%", 230),
];

pub const WM_APP_SETTINGS_SAVED: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 1;
pub const WM_APP_BORDER_PREVIEW: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 2;

struct SettingsControls {
    parent_hwnd: HWND,
    chk_autostart: HWND,
    chk_border: HWND,
    chk_restore: HWND,
    chk_topmost: HWND,
    chk_sound: HWND,
    btn_hotkey: HWND,
    cmb_color: HWND,
    btn_color1_pick: HWND,
    cmb_color2: HWND,
    btn_color2_pick: HWND,
    cmb_thickness: HWND,
    cmb_effect: HWND,
    cmb_opacity: HWND,
    btn_save: HWND,
    lbl_title: HWND,
    lbl_subtitle: HWND,
    lbl_footer: HWND,
    color1_hex: RefCell<String>,
    color2_hex: RefCell<String>,
    bg_brush: HBRUSH,
    card_brush: HBRUSH,
    font_normal: HFONT,
    font_small: HFONT,
    font_bold: HFONT,
    font_title: HFONT,
}

thread_local! {
    static CURRENT_SETTINGS_HWND: RefCell<Option<HWND>> = const { RefCell::new(None) };
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn find_color_preset_index(hex_or_name: &str) -> usize {
    let target = crate::border::parse_color_to_colorref(hex_or_name);
    for (i, &(_, val)) in COLOR_PRESETS.iter().enumerate() {
        if !val.is_empty() && crate::border::parse_color_to_colorref(val) == target {
            return i;
        }
    }
    COLOR_PRESETS.len() - 1
}

unsafe fn open_color_picker(owner: HWND, current_bgr: u32) -> Option<u32> {
    let mut cc = CHOOSECOLORW {
        lStructSize: core::mem::size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: owner,
        rgbResult: COLORREF(current_bgr),
        lpCustColors: std::ptr::addr_of_mut!(CUSTOM_COLORS).cast(),
        Flags: CC_FULLOPEN | CC_RGBINIT,
        ..Default::default()
    };
    if ChooseColorW(&mut cc).as_bool() {
        let out = cc.rgbResult.0;
        Some(if out == 0 { 0x00010101 } else { out })
    } else {
        None
    }
}

unsafe fn apply_live_preview(ctrls: &SettingsControls) {
    let sel_th = SendMessageW(ctrls.cmb_thickness, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as usize;
    let sel_eff = SendMessageW(ctrls.cmb_effect, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as usize;
    let th = THICKNESS_PRESETS.get(sel_th).map(|&(_, v)| v).unwrap_or(3);
    let eff = EFFECT_PRESETS.get(sel_eff).map(|&(_, v)| v).unwrap_or("static");
    let c1 = ctrls.color1_hex.borrow().clone();
    let c2 = ctrls.color2_hex.borrow().clone();
    crate::border::set_border_style(&c1, &c2, th, eff);
    let _ = PostMessageW(ctrls.parent_hwnd, WM_APP_BORDER_PREVIEW, WPARAM(0), LPARAM(0));
}

unsafe fn create_ui_font(size: i32, weight: i32) -> HFONT {
    let face = to_wide("Segoe UI");
    CreateFontW(
        size,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        OUT_DEFAULT_PRECIS.0 as u32,
        CLIP_DEFAULT_PRECIS.0 as u32,
        CLEARTYPE_QUALITY.0 as u32,
        (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
        PCWSTR(face.as_ptr()),
    )
}

unsafe fn set_font(hwnd: HWND, font: HFONT) {
    SendMessageW(hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
}

unsafe fn make_label(
    parent: HWND,
    hinst: HINSTANCE,
    font: HFONT,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> HWND {
    let static_w = to_wide("STATIC");
    let hwnd = CreateWindowExW(
        Default::default(),
        PCWSTR(static_w.as_ptr()),
        PCWSTR(to_wide(text).as_ptr()),
        WS_CHILD | WS_VISIBLE,
        x,
        y,
        w,
        h,
        parent,
        None,
        hinst,
        None,
    )
    .unwrap_or_default();
    set_font(hwnd, font);
    hwnd
}

unsafe fn make_checkbox(
    parent: HWND,
    hinst: HINSTANCE,
    font: HFONT,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    id: usize,
    checked: bool,
) -> HWND {
    let button_w = to_wide("BUTTON");
    let hwnd = CreateWindowExW(
        Default::default(),
        PCWSTR(button_w.as_ptr()),
        PCWSTR(to_wide(text).as_ptr()),
        WS_CHILD
            | WS_VISIBLE
            | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        x,
        y,
        w,
        22,
        parent,
        windows::Win32::UI::WindowsAndMessaging::HMENU(id as *mut _),
        hinst,
        None,
    )
    .unwrap_or_default();
    set_font(hwnd, font);
    if checked {
        SendMessageW(hwnd, BM_SETCHECK, WPARAM(1), LPARAM(0));
    }
    hwnd
}

unsafe fn make_combo(
    parent: HWND,
    hinst: HINSTANCE,
    font: HFONT,
    x: i32,
    y: i32,
    w: i32,
    id: usize,
) -> HWND {
    let combo_w = to_wide("COMBOBOX");
    let hwnd = CreateWindowExW(
        Default::default(),
        PCWSTR(combo_w.as_ptr()),
        PCWSTR(to_wide("").as_ptr()),
        WS_CHILD
            | WS_VISIBLE
            | WS_BORDER
            | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
        x,
        y,
        w,
        200,
        parent,
        windows::Win32::UI::WindowsAndMessaging::HMENU(id as *mut _),
        hinst,
        None,
    )
    .unwrap_or_default();
    set_font(hwnd, font);
    hwnd
}

unsafe fn draw_card(hdc: windows::Win32::Graphics::Gdi::HDC, left: i32, top: i32, right: i32, bottom: i32) {
    let brush = CreateSolidBrush(COLORREF(COL_CARD));
    let pen = CreatePen(PS_SOLID, 1, COLORREF(COL_CARD_BORDER));
    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen);
    let _ = RoundRect(hdc, left, top, right, bottom, 12, 12);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(brush);
    let _ = DeleteObject(pen);
}

fn format_hotkey_display(mods: &str, key: &str) -> String {
    let mut parts = Vec::new();
    for m in mods.split('+') {
        match m.trim().to_lowercase().as_str() {
            "ctrl" | "control" => parts.push("Ctrl"),
            "alt" => parts.push("Alt"),
            "shift" => parts.push("Shift"),
            "win" | "super" => parts.push("Win"),
            _ => {}
        }
    }
    parts.push(key);
    parts.join(" + ")
}

fn vk_to_key_name(vk: u32) -> Option<String> {
    match vk {
        0x20 => Some("Space".to_string()),
        0x09 => Some("Tab".to_string()),
        0x0D => Some("Enter".to_string()),
        0x1B => Some("Esc".to_string()),
        0x70..=0x7B => Some(format!("F{}", vk - 0x6F)),
        0x30..=0x39 | 0x41..=0x5A => Some((vk as u8 as char).to_string()),
        _ => None,
    }
}

unsafe extern "system" fn hotkey_btn_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if CAPTURING_HOTKEY && (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN) {
        let vk = wparam.0 as u32;
        if let Some(key_name) = vk_to_key_name(vk) {
            let mut mods = Vec::new();
            if GetKeyState(VK_CONTROL.0 as i32) < 0 {
                mods.push("ctrl");
            }
            if GetKeyState(VK_MENU.0 as i32) < 0 {
                mods.push("alt");
            }
            if GetKeyState(VK_SHIFT.0 as i32) < 0 {
                mods.push("shift");
            }
            if GetKeyState(VK_LWIN.0 as i32) < 0 || GetKeyState(VK_RWIN.0 as i32) < 0 {
                mods.push("win");
            }
            let mods_str = if mods.is_empty() {
                "ctrl+alt".to_string()
            } else {
                mods.join("+")
            };
            CAPTURED_MODS = mods_str.clone();
            CAPTURED_KEY = key_name.clone();
            CAPTURING_HOTKEY = false;
            let disp = format_hotkey_display(&mods_str, &key_name);
            let _ = SetWindowTextW(hwnd, PCWSTR(to_wide(&disp).as_ptr()));
            let _ = InvalidateRect(hwnd, None, false);
            return LRESULT(0);
        }
    }
    CallWindowProcW(ORIG_BTN_PROC, hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let dark: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&dark as *const i32).cast(),
                core::mem::size_of::<i32>() as u32,
            );

            let cs = &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            let parent_hwnd = HWND(cs.lpCreateParams);
            let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();

            let font_normal = create_ui_font(-14, FW_NORMAL.0 as i32);
            let font_small = create_ui_font(-12, FW_NORMAL.0 as i32);
            let font_bold = create_ui_font(-14, FW_SEMIBOLD.0 as i32);
            let font_title = create_ui_font(-20, FW_BOLD.0 as i32);
            let bg_brush = CreateSolidBrush(COLORREF(COL_BG));
            let card_brush = CreateSolidBrush(COLORREF(COL_CARD));

            let cfg = Config::load_or_create();
            let c1_bgr = crate::border::parse_color_to_colorref(&cfg.border_color);
            let c1_hex = crate::border::colorref_to_hex(c1_bgr);
            let c2_bgr = crate::border::parse_color_to_colorref(&cfg.border_color_2);
            let c2_hex = crate::border::colorref_to_hex(c2_bgr);

            let button_w = to_wide("BUTTON");

            // Header
            let lbl_title = make_label(hwnd, hinst, font_title, "RocaPin", 34, 14, 240, 26);
            let lbl_subtitle = make_label(
                hwnd,
                hinst,
                font_small,
                "Always on Top ligero · Sin consumo extra",
                34,
                40,
                340,
                18,
            );

            // Card 1: Comportamiento (y = 70..226)
            let chk_autostart = make_checkbox(
                hwnd, hinst, font_normal, "Iniciar automáticamente con Windows", 32, 84, 340,
                ID_CHK_AUTOSTART, autostart::is_autostart_enabled(),
            );
            let chk_restore = make_checkbox(
                hwnd, hinst, font_normal, "Restaurar si se minimiza sola", 32, 112, 340,
                ID_CHK_RESTORE, cfg.auto_restore_minimized,
            );
            let chk_topmost = make_checkbox(
                hwnd, hinst, font_normal, "Reaplicar Always on Top si se pierde", 32, 140, 340,
                ID_CHK_TOPMOST, cfg.auto_reapply_topmost,
            );
            let chk_sound = make_checkbox(
                hwnd, hinst, font_normal, "Reproducir sonido al fijar/desfijar", 32, 168, 340,
                ID_CHK_SOUND, cfg.sound_enabled,
            );
            let chk_border = make_checkbox(
                hwnd, hinst, font_normal, "Mostrar recuadro en ventanas fijadas", 32, 196, 340,
                ID_CHK_BORDER, cfg.show_border,
            );

            // Card 2: Atajo y opacidad (y = 240..324)
            make_label(hwnd, hinst, font_normal, "Atajo global", 32, 257, 120, 20);
            CAPTURED_MODS = cfg.hotkey_modifiers.clone();
            CAPTURED_KEY = cfg.hotkey_key.clone();
            CAPTURING_HOTKEY = false;

            let btn_hotkey = CreateWindowExW(
                Default::default(),
                PCWSTR(button_w.as_ptr()),
                PCWSTR(to_wide(&format_hotkey_display(&cfg.hotkey_modifiers, &cfg.hotkey_key)).as_ptr()),
                WS_CHILD
                    | WS_VISIBLE
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_OWNERDRAW as u32),
                156,
                252,
                218,
                28,
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::HMENU(ID_BTN_HOTKEY as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();
            set_font(btn_hotkey, font_bold);
            let old_proc = SetWindowLongPtrW(
                btn_hotkey,
                GWLP_WNDPROC,
                hotkey_btn_proc as *const () as usize as isize,
            );
            ORIG_BTN_PROC = Some(std::mem::transmute(old_proc));

            make_label(hwnd, hinst, font_normal, "Opacidad", 32, 293, 120, 20);
            let cmb_opacity = make_combo(hwnd, hinst, font_normal, 156, 289, 218, ID_CMB_OPACITY);
            let mut sel_op = 2usize;
            for (i, &(label, val)) in OPACITY_PRESETS.iter().enumerate() {
                let w = to_wide(label);
                SendMessageW(cmb_opacity, CB_ADDSTRING, WPARAM(0), LPARAM(w.as_ptr() as isize));
                if (cfg.default_opacity as i32 - val as i32).abs() < 20 {
                    sel_op = i;
                }
            }
            SendMessageW(cmb_opacity, CB_SETCURSEL, WPARAM(sel_op), LPARAM(0));

            // Card 3: Estilo del recuadro (y = 338..490)
            make_label(hwnd, hinst, font_normal, "Color 1", 32, 355, 110, 20);
            let cmb_color = make_combo(hwnd, hinst, font_normal, 156, 351, 168, ID_CMB_COLOR);
            for &(label, _) in COLOR_PRESETS {
                let w = to_wide(label);
                SendMessageW(cmb_color, CB_ADDSTRING, WPARAM(0), LPARAM(w.as_ptr() as isize));
            }
            SendMessageW(
                cmb_color,
                CB_SETCURSEL,
                WPARAM(find_color_preset_index(&c1_hex)),
                LPARAM(0),
            );
            let btn_color1_pick = CreateWindowExW(
                Default::default(),
                PCWSTR(button_w.as_ptr()),
                PCWSTR(to_wide("").as_ptr()),
                WS_CHILD
                    | WS_VISIBLE
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_OWNERDRAW as u32),
                332,
                351,
                42,
                24,
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::HMENU(ID_BTN_COLOR1_PICK as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();

            make_label(hwnd, hinst, font_normal, "Color 2", 32, 389, 110, 20);
            let cmb_color2 = make_combo(hwnd, hinst, font_normal, 156, 385, 168, ID_CMB_COLOR2);
            for &(label, _) in COLOR_PRESETS {
                let w = to_wide(label);
                SendMessageW(cmb_color2, CB_ADDSTRING, WPARAM(0), LPARAM(w.as_ptr() as isize));
            }
            SendMessageW(
                cmb_color2,
                CB_SETCURSEL,
                WPARAM(find_color_preset_index(&c2_hex)),
                LPARAM(0),
            );
            let btn_color2_pick = CreateWindowExW(
                Default::default(),
                PCWSTR(button_w.as_ptr()),
                PCWSTR(to_wide("").as_ptr()),
                WS_CHILD
                    | WS_VISIBLE
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_OWNERDRAW as u32),
                332,
                385,
                42,
                24,
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::HMENU(ID_BTN_COLOR2_PICK as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();

            make_label(hwnd, hinst, font_normal, "Efecto", 32, 423, 110, 20);
            let cmb_effect = make_combo(hwnd, hinst, font_normal, 156, 419, 218, ID_CMB_EFFECT);
            let mut sel_eff = 0usize;
            for (i, &(label, val)) in EFFECT_PRESETS.iter().enumerate() {
                let w = to_wide(label);
                SendMessageW(cmb_effect, CB_ADDSTRING, WPARAM(0), LPARAM(w.as_ptr() as isize));
                if cfg.border_effect.eq_ignore_ascii_case(val) {
                    sel_eff = i;
                }
            }
            SendMessageW(cmb_effect, CB_SETCURSEL, WPARAM(sel_eff), LPARAM(0));

            make_label(hwnd, hinst, font_normal, "Grosor", 32, 457, 110, 20);
            let cmb_thickness = make_combo(hwnd, hinst, font_normal, 156, 453, 218, ID_CMB_THICKNESS);
            let mut sel_th = 1usize;
            for (i, &(label, val)) in THICKNESS_PRESETS.iter().enumerate() {
                let w = to_wide(label);
                SendMessageW(cmb_thickness, CB_ADDSTRING, WPARAM(0), LPARAM(w.as_ptr() as isize));
                if cfg.border_thickness == val {
                    sel_th = i;
                }
            }
            SendMessageW(cmb_thickness, CB_SETCURSEL, WPARAM(sel_th), LPARAM(0));

            // Footer
            let lbl_footer = make_label(
                hwnd,
                hinst,
                font_small,
                "Vista previa en vivo al cambiar",
                18,
                512,
                210,
                20,
            );
            let btn_save = CreateWindowExW(
                Default::default(),
                PCWSTR(button_w.as_ptr()),
                PCWSTR(to_wide("Guardar y aplicar").as_ptr()),
                WS_CHILD
                    | WS_VISIBLE
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_OWNERDRAW as u32),
                238,
                504,
                152,
                34,
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::HMENU(ID_BTN_SAVE as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();
            set_font(btn_save, font_bold);

            let state = Box::new(SettingsControls {
                parent_hwnd,
                chk_autostart,
                chk_border,
                chk_restore,
                chk_topmost,
                chk_sound,
                btn_hotkey,
                cmb_color,
                btn_color1_pick,
                cmb_color2,
                btn_color2_pick,
                cmb_thickness,
                cmb_effect,
                cmb_opacity,
                btn_save,
                lbl_title,
                lbl_subtitle,
                lbl_footer,
                color1_hex: RefCell::new(c1_hex),
                color2_hex: RefCell::new(c2_hex),
                bg_brush,
                card_brush,
                font_normal,
                font_small,
                font_bold,
                font_title,
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);

            // Indicador verde de marca junto al título
            let dot_brush = CreateSolidBrush(COLORREF(COL_ACCENT));
            let dot_rect = RECT { left: 18, top: 20, right: 24, bottom: 52 };
            let pen = CreatePen(PS_SOLID, 1, COLORREF(COL_ACCENT));
            let old_b = SelectObject(hdc, dot_brush);
            let old_p = SelectObject(hdc, pen);
            let _ = RoundRect(hdc, dot_rect.left, dot_rect.top, dot_rect.right, dot_rect.bottom, 6, 6);
            SelectObject(hdc, old_b);
            SelectObject(hdc, old_p);
            let _ = DeleteObject(dot_brush);
            let _ = DeleteObject(pen);

            // 3 tarjetas con borde sutil
            draw_card(hdc, 16, 70, 390, 226);
            draw_card(hdc, 16, 240, 390, 326);
            draw_card(hdc, 16, 338, 390, 490);

            let _ = EndPaint(hwnd, &mut ps);
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const SettingsControls;
            if !ptr.is_null() {
                let ctrls = &*ptr;
                let ctrl_hwnd = HWND(lparam.0 as *mut _);
                let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
                SetBkMode(hdc, TRANSPARENT);
                if ctrl_hwnd == ctrls.lbl_title {
                    SetTextColor(hdc, COLORREF(COL_TEXT));
                    return LRESULT(ctrls.bg_brush.0 as isize);
                }
                if ctrl_hwnd == ctrls.lbl_subtitle || ctrl_hwnd == ctrls.lbl_footer {
                    SetTextColor(hdc, COLORREF(COL_MUTED));
                    return LRESULT(ctrls.bg_brush.0 as isize);
                }
                SetTextColor(hdc, COLORREF(COL_TEXT));
                return LRESULT(ctrls.card_brush.0 as isize);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DRAWITEM => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const SettingsControls;
            if !ptr.is_null() {
                let ctrls = &*ptr;
                let dis = &*(lparam.0 as *const DRAWITEMSTRUCT);
                let ctrl_id = dis.CtlID as usize;
                if ctrl_id == ID_BTN_COLOR1_PICK || ctrl_id == ID_BTN_COLOR2_PICK {
                    let bgr = if ctrl_id == ID_BTN_COLOR1_PICK {
                        crate::border::parse_color_to_colorref(&ctrls.color1_hex.borrow())
                    } else {
                        crate::border::parse_color_to_colorref(&ctrls.color2_hex.borrow())
                    };
                    let fill = CreateSolidBrush(COLORREF(bgr));
                    FillRect(dis.hDC, &dis.rcItem, fill);
                    let _ = DeleteObject(fill);
                    let border_brush = CreateSolidBrush(COLORREF(COL_CARD_BORDER));
                    FrameRect(dis.hDC, &dis.rcItem, border_brush);
                    let _ = DeleteObject(border_brush);
                    return LRESULT(1);
                } else if ctrl_id == ID_BTN_SAVE || ctrl_id == ID_BTN_HOTKEY {
                    let bg_col = if ctrl_id == ID_BTN_SAVE { COL_ACCENT } else { COL_BTN_SEC };
                    let br_col = if ctrl_id == ID_BTN_SAVE { COL_ACCENT } else { COL_CARD_BORDER };
                    let fill = CreateSolidBrush(COLORREF(bg_col));
                    let pen = CreatePen(PS_SOLID, 1, COLORREF(br_col));
                    let old_b = SelectObject(dis.hDC, fill);
                    let old_p = SelectObject(dis.hDC, pen);
                    let _ = RoundRect(
                        dis.hDC,
                        dis.rcItem.left,
                        dis.rcItem.top,
                        dis.rcItem.right,
                        dis.rcItem.bottom,
                        8,
                        8,
                    );
                    SelectObject(dis.hDC, old_b);
                    SelectObject(dis.hDC, old_p);
                    let _ = DeleteObject(fill);
                    let _ = DeleteObject(pen);

                    let mut text_buf = [0u16; 64];
                    let len = windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(
                        dis.hwndItem,
                        &mut text_buf,
                    ) as usize;
                    let mut rc = dis.rcItem;
                    SetBkMode(dis.hDC, TRANSPARENT);
                    SetTextColor(dis.hDC, COLORREF(0x00FFFFFF));
                    let old_f = SelectObject(dis.hDC, ctrls.font_bold);
                    let _ = DrawTextW(
                        dis.hDC,
                        &mut text_buf[..len],
                        &mut rc,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                    SelectObject(dis.hDC, old_f);
                    return LRESULT(1);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_COMMAND => {
            let ctrl_id = (wparam.0 & 0xFFFF) as usize;
            let notify_code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if notify_code == CBN_SELCHANGE
                && (ctrl_id == ID_CMB_COLOR
                    || ctrl_id == ID_CMB_COLOR2
                    || ctrl_id == ID_CMB_THICKNESS
                    || ctrl_id == ID_CMB_EFFECT)
            {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const SettingsControls;
                if !ptr.is_null() {
                    let ctrls = &*ptr;
                    if ctrl_id == ID_CMB_COLOR {
                        let sel = SendMessageW(ctrls.cmb_color, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as usize;
                        if let Some(&(_, hex)) = COLOR_PRESETS.get(sel) {
                            if !hex.is_empty() {
                                *ctrls.color1_hex.borrow_mut() = hex.to_string();
                                let _ = InvalidateRect(ctrls.btn_color1_pick, None, false);
                            }
                        }
                    } else if ctrl_id == ID_CMB_COLOR2 {
                        let sel = SendMessageW(ctrls.cmb_color2, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as usize;
                        if let Some(&(_, hex)) = COLOR_PRESETS.get(sel) {
                            if !hex.is_empty() {
                                *ctrls.color2_hex.borrow_mut() = hex.to_string();
                                let _ = InvalidateRect(ctrls.btn_color2_pick, None, false);
                            }
                        }
                    }
                    apply_live_preview(ctrls);
                }
            } else if ctrl_id == ID_BTN_COLOR1_PICK {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const SettingsControls;
                if !ptr.is_null() {
                    let ctrls = &*ptr;
                    let cur = crate::border::parse_color_to_colorref(&ctrls.color1_hex.borrow());
                    if let Some(new_bgr) = open_color_picker(hwnd, cur) {
                        let hex = crate::border::colorref_to_hex(new_bgr);
                        *ctrls.color1_hex.borrow_mut() = hex.clone();
                        SendMessageW(
                            ctrls.cmb_color,
                            CB_SETCURSEL,
                            WPARAM(find_color_preset_index(&hex)),
                            LPARAM(0),
                        );
                        let _ = InvalidateRect(ctrls.btn_color1_pick, None, false);
                        apply_live_preview(ctrls);
                    }
                }
            } else if ctrl_id == ID_BTN_COLOR2_PICK {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const SettingsControls;
                if !ptr.is_null() {
                    let ctrls = &*ptr;
                    let cur = crate::border::parse_color_to_colorref(&ctrls.color2_hex.borrow());
                    if let Some(new_bgr) = open_color_picker(hwnd, cur) {
                        let hex = crate::border::colorref_to_hex(new_bgr);
                        *ctrls.color2_hex.borrow_mut() = hex.clone();
                        SendMessageW(
                            ctrls.cmb_color2,
                            CB_SETCURSEL,
                            WPARAM(find_color_preset_index(&hex)),
                            LPARAM(0),
                        );
                        let _ = InvalidateRect(ctrls.btn_color2_pick, None, false);
                        apply_live_preview(ctrls);
                    }
                }
            } else if ctrl_id == ID_BTN_HOTKEY {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const SettingsControls;
                if !ptr.is_null() {
                    CAPTURING_HOTKEY = true;
                    let _ = SetWindowTextW(
                        (*ptr).btn_hotkey,
                        PCWSTR(to_wide("Pulsa las teclas...").as_ptr()),
                    );
                    let _ = InvalidateRect((*ptr).btn_hotkey, None, false);
                    let _ = SetFocus((*ptr).btn_hotkey);
                }
            } else if ctrl_id == ID_BTN_SAVE {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const SettingsControls;
                if !ptr.is_null() {
                    let ctrls = &*ptr;
                    let autostart_on =
                        SendMessageW(ctrls.chk_autostart, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1;
                    let border_on =
                        SendMessageW(ctrls.chk_border, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1;
                    let restore_on =
                        SendMessageW(ctrls.chk_restore, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1;
                    let topmost_on =
                        SendMessageW(ctrls.chk_topmost, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1;
                    let sound_on =
                        SendMessageW(ctrls.chk_sound, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1;

                    let sel_th = SendMessageW(ctrls.cmb_thickness, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0
                        as usize;
                    let sel_eff =
                        SendMessageW(ctrls.cmb_effect, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as usize;
                    let sel_op =
                        SendMessageW(ctrls.cmb_opacity, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as usize;

                    autostart::set_autostart(autostart_on);

                    let mut cfg = Config::load_or_create();
                    cfg.show_border = border_on;
                    cfg.auto_restore_minimized = restore_on;
                    cfg.auto_reapply_topmost = topmost_on;
                    cfg.sound_enabled = sound_on;
                    if !CAPTURED_MODS.is_empty() && !CAPTURED_KEY.is_empty() {
                        cfg.hotkey_modifiers = CAPTURED_MODS.clone();
                        cfg.hotkey_key = CAPTURED_KEY.clone();
                    }
                    cfg.border_color = ctrls.color1_hex.borrow().clone();
                    cfg.border_color_2 = ctrls.color2_hex.borrow().clone();
                    if let Some(&(_, th)) = THICKNESS_PRESETS.get(sel_th) {
                        cfg.border_thickness = th;
                    }
                    if let Some(&(_, eff)) = EFFECT_PRESETS.get(sel_eff) {
                        cfg.border_effect = eff.to_string();
                    }
                    if let Some(&(_, op)) = OPACITY_PRESETS.get(sel_op) {
                        cfg.default_opacity = op;
                    }
                    let _ = cfg.save();

                    let _ = PostMessageW(
                        ctrls.parent_hwnd,
                        WM_APP_SETTINGS_SAVED,
                        WPARAM(0),
                        LPARAM(0),
                    );
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsControls;
            if !ptr.is_null() {
                let ctrls = Box::from_raw(ptr);
                let cfg = Config::load_or_create();
                crate::border::set_border_style(
                    &cfg.border_color,
                    &cfg.border_color_2,
                    cfg.border_thickness,
                    &cfg.border_effect,
                );
                let _ = PostMessageW(
                    ctrls.parent_hwnd,
                    WM_APP_BORDER_PREVIEW,
                    WPARAM(0),
                    LPARAM(0),
                );
                let _ = DeleteObject(ctrls.bg_brush);
                let _ = DeleteObject(ctrls.card_brush);
                let _ = DeleteObject(ctrls.font_normal);
                let _ = DeleteObject(ctrls.font_small);
                let _ = DeleteObject(ctrls.font_bold);
                let _ = DeleteObject(ctrls.font_title);
                let _ = ctrls.btn_save;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            CURRENT_SETTINGS_HWND.with(|cell| {
                *cell.borrow_mut() = None;
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn open_settings_window(parent_hwnd: HWND) {
    let existing = CURRENT_SETTINGS_HWND.with(|cell| *cell.borrow());
    if let Some(hwnd) = existing {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
        }
        return;
    }

    REGISTER_ONCE.call_once(|| unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let class_w = to_wide(SETTINGS_CLASS);
        let bg_brush = CreateSolidBrush(COLORREF(COL_BG));
        let app_icon = LoadIconW(hinst, PCWSTR(1 as *const u16)).unwrap_or_default();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(settings_wnd_proc),
            hInstance: hinst.into(),
            hIcon: app_icon,
            hbrBackground: bg_brush,
            lpszClassName: PCWSTR(class_w.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
    });

    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let class_w = to_wide(SETTINGS_CLASS);
        let title_w = to_wide("RocaPin — Configuración");
        if let Ok(hwnd) = CreateWindowExW(
            Default::default(),
            PCWSTR(class_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            422,
            590,
            None,
            None,
            hinst,
            Some(parent_hwnd.0),
        ) {
            CURRENT_SETTINGS_HWND.with(|cell| {
                *cell.borrow_mut() = Some(hwnd);
            });
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
    }
}
