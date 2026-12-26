use crate::state::AppState;
use muda::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub const MENU_TOGGLE_PAUSE: &str = "toggle_pause";
pub const MENU_UNPIN_ALL: &str = "unpin_all";
pub const MENU_OPEN_CONFIG: &str = "open_config";
pub const MENU_EXIT: &str = "exit";

const TRAY_ICON_RGBA: &[u8] = include_bytes!("../assets/tray_32.rgba");

/// Devuelve el icono RGBA 32x32 oficial de RocaPin (y lo atenúa en gris si está pausado).
pub fn generate_pin_icon(_active_pins: usize, paused: bool) -> Icon {
    let size = 32u32;
    let mut rgba = TRAY_ICON_RGBA.to_vec();

    if paused {
        for px in rgba.chunks_exact_mut(4) {
            let lum = ((px[0] as u16 * 77 + px[1] as u16 * 150 + px[2] as u16 * 29) >> 8) as u8;
            px[0] = lum;
            px[1] = lum;
            px[2] = lum;
            px[3] = (px[3] as u16 * 180 / 255) as u8;
        }
    }

    Icon::from_rgba(rgba, size, size).expect("Icono RGBA válido")
}

pub fn build_menu(state: &AppState) -> Menu {
    let menu = Menu::new();

    let hotkey_label = format!(
        "RocaPin  •  {}+{}",
        state.config.hotkey_modifiers.to_uppercase(),
        state.config.hotkey_key.to_uppercase()
    );
    let header = MenuItem::new(hotkey_label, false, None);
    let _ = menu.append(&header);
    let _ = menu.append(&PredefinedMenuItem::separator());

    if state.pinned.is_empty() {
        let empty = MenuItem::new("Sin ventanas fijadas", false, None);
        let _ = menu.append(&empty);
    } else {
        let mut windows: Vec<_> = state.pinned.values().collect();
        windows.sort_by(|a, b| a.title.cmp(&b.title));

        for win in windows {
            let short_title = if win.title.chars().count() > 32 {
                let mut s: String = win.title.chars().take(30).collect();
                s.push_str("...");
                s
            } else {
                win.title.clone()
            };

            let sub = Submenu::new(format!("📌 {}", short_title), true);
            let unpin_item = MenuItem::with_id(format!("unpin:{}", win.hwnd), "Desfijar ventana", true, None);
            let alpha_item = CheckMenuItem::with_id(
                format!("alpha:{}", win.hwnd),
                "Semitransparente",
                true,
                win.semi_transparent,
                None,
            );
            let click_item = CheckMenuItem::with_id(
                format!("click:{}", win.hwnd),
                "Click-through (atravesar clics)",
                true,
                win.click_through,
                None,
            );

            let _ = sub.append(&unpin_item);
            let _ = sub.append(&alpha_item);
            let _ = sub.append(&click_item);
            let _ = menu.append(&sub);
        }

        let _ = menu.append(&MenuItem::with_id(
            MENU_UNPIN_ALL,
            "Desfijar todas",
            true,
            None,
        ));
    }

    let _ = menu.append(&PredefinedMenuItem::separator());

    let pause_item = CheckMenuItem::with_id(
        MENU_TOGGLE_PAUSE,
        "Pausar protección automática",
        true,
        state.paused,
        None,
    );
    let config_item = MenuItem::with_id(MENU_OPEN_CONFIG, "Configuración...", true, None);
    let exit_item = MenuItem::with_id(MENU_EXIT, "Salir", true, None);

    let _ = menu.append(&pause_item);
    let _ = menu.append(&config_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&exit_item);

    menu
}

pub fn create_tray(state: &AppState) -> TrayIcon {
    let icon = generate_pin_icon(state.pinned.len(), state.paused);
    let menu = build_menu(state);

    TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("RocaPin — Always on Top protegido")
        .with_icon(icon)
        .build()
        .expect("No se pudo crear el icono en la bandeja del sistema")
}

pub fn refresh_tray(tray: &TrayIcon, state: &AppState) {
    let icon = generate_pin_icon(state.pinned.len(), state.paused);
    let _ = tray.set_icon(Some(icon));
    let menu = build_menu(state);
    tray.set_menu(Some(Box::new(menu)));

    let tooltip = if state.paused {
        "RocaPin — Pausado".to_string()
    } else if state.pinned.is_empty() {
        format!(
            "RocaPin — Pulsa {}+{} para fijar",
            state.config.hotkey_modifiers.to_uppercase(),
            state.config.hotkey_key.to_uppercase()
        )
    } else {
        format!("RocaPin — {} ventana(s) protegida(s)", state.pinned.len())
    };
    let _ = tray.set_tooltip(Some(tooltip));
}
