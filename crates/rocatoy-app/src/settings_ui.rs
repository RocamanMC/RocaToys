use crate::tray;
use gpui::prelude::*;
use gpui::{
    App, AssetSource, Bounds, Context, FocusHandle, FontWeight, ImageSource, KeyDownEvent,
    ObjectFit, Resource, SharedString, Window, WindowBounds, WindowOptions, div, img, px, rgb,
    rgba, size, svg,
};
use std::borrow::Cow;

struct LogoAssets;

impl AssetSource for LogoAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let bytes: Option<&'static [u8]> = match path {
            "rocatoy-logo-ui.svg" => Some(include_bytes!("../../../assets/rocatoy-logo-ui.svg")),
            "rocartes.png" => Some(include_bytes!("../../../assets/ui/rocartes-72.png")),
            "rocapin.png" => Some(include_bytes!("../../../assets/ui/rocapin-72.png")),
            "color-picker.png" => Some(include_bytes!("../../../assets/ui/color-picker-72.png")),
            "file-locksmith.png" => Some(include_bytes!("../../../assets/ui/file-locksmith-72.png")),
            "batch-rename.png" => Some(include_bytes!("../../../assets/ui/batch-rename-72.png")),
            "vm-paste.png" => Some(include_bytes!("../../../assets/ui/vm-paste-72.png")),
            "plain-paste.png" => Some(include_bytes!("../../../assets/ui/plain-paste-72.png")),
            "roca-converter.png" => Some(include_bytes!("../../../assets/ui/roca-converter-72.png")),
            "rocatraductor.png" => Some(include_bytes!("../../../assets/ui/rocatraductor-72.png")),
            "peek.png" => Some(include_bytes!("../../../assets/ui/peek-72.png")),
            "rocamonitor.png" => Some(include_bytes!("../../../assets/ui/rocamonitor-72.png")),
            _ => None,
        };
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(vec![
            "rocatoy-logo-ui.svg".into(),
            "rocartes.png".into(),
            "rocapin.png".into(),
            "color-picker.png".into(),
            "file-locksmith.png".into(),
            "batch-rename.png".into(),
            "vm-paste.png".into(),
            "plain-paste.png".into(),
            "roca-converter.png".into(),
            "rocatraductor.png".into(),
            "peek.png".into(),
            "rocamonitor.png".into(),
        ])
    }
}
use rocatoy_core::{
    OptionKind, OptionValue, RocaConfig, RocaModule, ThemeMode, format_hotkey, register_all,
    startup,
};

struct Palette {
    bg: u32,
    sidebar: u32,
    card: u32,
    raised: u32,
    border: u32,
    text: u32,
    subtle: u32,
    quiet: u32,
    accent: u32,
    accent_text: u32,
    accent_soft: u32,
}

fn palette(theme: ThemeMode) -> Palette {
    match theme {
        ThemeMode::Rocartes => Palette {
            bg: 0x121210,
            sidebar: 0x171714,
            card: 0x1c1c18,
            raised: 0x262621,
            border: 0xffffff16,
            text: 0xf2f7f3,
            subtle: 0x9da9a1,
            quiet: 0x6b776f,
            accent: 0x1cf58b,
            accent_text: 0x0b1911,
            accent_soft: 0x1cf58b22,
        },
        ThemeMode::Classic => Palette {
            bg: 0x141416,
            sidebar: 0x18181b,
            card: 0x1e1e22,
            raised: 0x2a2a30,
            border: 0xffffff18,
            text: 0xfafafa,
            subtle: 0xababb4,
            quiet: 0x7a7a84,
            accent: 0xe07a95,
            accent_text: 0x202023,
            accent_soft: 0xe07a9526,
        },
    }
}

struct SettingsView {
    modules: Vec<Box<dyn RocaModule>>,
    cfg: RocaConfig,
    selected_category: Option<&'static str>,
    recording: Option<(String, String)>,
    focus: FocusHandle,
    status: Option<String>,
    startup_on: bool,
    info_modal: Option<String>,
    config_modal: Option<String>,
    rocapin_cfg: rocapin::Config,
    rocamonitor_cfg: roca_monitor::config::AppConfig,
}

struct ModuleGuide {
    what: &'static str,
    how: &'static [&'static str],
    why: &'static str,
    previews: [(&'static str, &'static str, &'static str); 2],
    screenshot: Option<&'static str>,
}

fn module_guide(id: &str) -> ModuleGuide {
    match id {
        "rocartes" => ModuleGuide {
            what: "Herramienta de capturas de pantalla rápidas con editor de anotaciones (flechas, recuadros, texto, pixelado), OCR y selector de color.",
            how: &[
                "Pulsa Impr Pant para abrir el recorte con 8 tiradores y barra de herramientas.",
                "Pulsa Ctrl+Alt+S para captura rápida (copia y guarda al soltar).",
                "En el editor, arrastra desde un hueco vacío para seleccionar varias anotaciones a la vez.",
            ],
            why: "Ideal para mandar capturas claras, tapar datos privados o copiar texto de una imagen en segundos.",
            previews: [
                ("1. Recorte y selección", "Impr Pant · 8 tiradores · Marco de ventana", "Captura"),
                ("2. Editor de anotaciones", "Flechas · Texto · Pixelar · Multiselección", "Editor"),
            ],
            screenshot: None,
        },
        "rocapin" => ModuleGuide {
            what: "Fija cualquier ventana para que se quede siempre encima del resto (Always on Top), incluso si minimizas o haces capturas.",
            how: &[
                "Pon el ratón/foco en la ventana que quieras fijar y pulsa Ctrl+Win+T.",
                "Repite el atajo para desfijarla cuando termines.",
                "Si una app (como WhatsApp) intenta quitarle el estado fijado, RocaPin lo auto-restaura.",
            ],
            why: "Perfecto para tener un chat, una calculadora, un tutorial o una videollamada siempre a la vista mientras trabajas.",
            previews: [
                ("1. Fijar ventana", "Ctrl+Win+T sobre cualquier app abierta", "Always on Top"),
                ("2. Auto-restauración", "Mantiene el borde discreto y modo translúcido", "Estable"),
            ],
            screenshot: Some(r"E:\anti\rocastore-web\public\screenshots\rocapin\1.png"),
        },
        "rocatraductor" => ModuleGuide {
            what: "Traductor instantáneo de pantalla con modo in-situ (tapa el texto original con la traducción encima), recorte OCR y lectura en voz alta.",
            how: &[
                "Pulsa Ctrl+Alt+W, selecciona un rectángulo y traduce el texto directamente encima de la imagen.",
                "Pulsa Ctrl+Alt+T para recorte OCR rápido, o Ctrl+Alt+D para traducir el texto seleccionado.",
                "Pulsa Abrir en esta tarjeta para cambiar idiomas o el orden de los 6 proveedores.",
            ],
            why: "Muy útil para juegos, webs, mangas, PDFs o programas en otros idiomas sin salir de la ventana.",
            previews: [
                ("1. Traducción in-situ", "Ctrl+Alt+W · Misma posición · Modo en vivo", "En vivo"),
                ("2. Visor y proveedores", "6 motores + LibreTranslate local con fallback", "Ajustes"),
            ],
            screenshot: Some(r"E:\anti\rocastore-web\public\screenshots\rocatraductor\1.png"),
        },
        "color-picker" => ModuleGuide {
            what: "Cuentagotas y lupa de píxeles directa. Al hacer clic copia automáticamente el color en HEX y guarda un historial reciente.",
            how: &[
                "Pulsa Ctrl+Alt+C desde cualquier pantalla para activar la lupa.",
                "Haz clic sobre el píxel exacto para copiarlo al portapapeles.",
                "En la tarjeta de color puedes copiarlo en HEX, RGB, HSL o clase Tailwind.",
            ],
            why: "Imprescindible si diseñas webs, interfaces o editas imágenes y necesitas clavar un color exacto.",
            previews: [
                ("1. Lupa de píxeles", "Ctrl+Alt+C · Zoom nítido en cualquier monitor", "Picker"),
                ("2. Formatos e historial", "HEX · RGB · HSL · Tailwind en 1 clic", "Historial"),
            ],
            screenshot: None,
        },
        "vm-paste" => ModuleGuide {
            what: "Escribe el contenido de tu portapapeles dentro de máquinas virtuales (QEMU, noVNC, VirtualBox, VMware) simulando teclas reales.",
            how: &[
                "Copia el comando o texto en Windows normalmente.",
                "Pulsa Ctrl+Alt+V y haz clic dentro de la consola de la VM durante la cuenta atrás.",
                "Pulsa Esc en cualquier momento para cancelar la escritura al instante.",
            ],
            why: "Soluciona para siempre el problema de no poder pegar con Ctrl+V en consolas tty1 o VMs sin portapapeles compartido.",
            previews: [
                ("1. Cuenta atrás segura", "Te da tiempo a pinchar en la ventana de la VM", "Scancodes"),
                ("2. Teclado ISO ES real", "Símbolos exactos: | @ # { } [ ] / - _", "Nativo"),
            ],
            screenshot: None,
        },
        "plain-paste" => ModuleGuide {
            what: "Limpia colores, tamaños, fuentes y HTML del portapapeles antes de pegar, dejando únicamente texto plano.",
            how: &[
                "Copia cualquier texto desde una web, Word o correo.",
                "Pulsa Ctrl+Shift+Alt+V en el sitio donde quieras pegarlo.",
                "Se pega limpio al instante, respetando el estilo del documento destino.",
            ],
            why: "Evita que al pegar un texto en un documento, correo o chat te salgan fondos raros o letras gigantes.",
            previews: [
                ("1. Limpieza instantánea", "Quita HTML, colores, negritas y tamaños", "Texto puro"),
                ("2. Pega con Ctrl+V", "100 % nativo Win32 sin esperar", "Rápido"),
            ],
            screenshot: None,
        },
        "roca-converter" => ModuleGuide {
            what: "Conversor universal de archivos (imágenes, audio, vídeo, subtítulos, PDF, Markdown y Office) y redimensionador de fotos.",
            how: &[
                "Haz clic derecho en un archivo del Explorador → «Convertir con RocaConverter ▸».",
                "Elige una conversión rápida (ej. OGG → MP3, PNG → WEBP, PDF → MD) o abre la ventana completa.",
                "En Windows 11 aparece dentro de «Mostrar más opciones» (o Shift + clic derecho).",
            ],
            why: "Te permite cambiar de formato cualquier archivo en 2 clics sin subirlo a webs llenas de anuncios ni límites.",
            previews: [
                ("1. Clic derecho rápido", "Submenú por tipo: imagen, audio, vídeo, PDF, MD", "Menú"),
                ("2. Ventana por lotes", "Arrastra carpetas enteras o redimensiona fotos", "Lotes"),
            ],
            screenshot: None,
        },
        "file-locksmith" => ModuleGuide {
            what: "Descubre exactamente qué programa o proceso de Windows está reteniendo un archivo o carpeta que no te deja borrar ni mover.",
            how: &[
                "Haz clic derecho en el archivo o carpeta bloqueada → «¿Qué bloquea esto?».",
                "O pulsa Abrir aquí y selecciona la ruta manualmente.",
                "Pulsa Cerrar junto al proceso que lo bloquea para liberarlo al instante.",
            ],
            why: "Se acabó el clásico «no se puede eliminar porque está abierto en otro programa» sin saber cuál es.",
            previews: [
                ("1. Clic derecho", "«¿Qué bloquea esto?» en archivos y carpetas", "Windows"),
                ("2. Lista de procesos", "Muestra nombre, PID y botón Cerrar", "Desbloquear"),
            ],
            screenshot: None,
        },
        "batch-rename" => ModuleGuide {
            what: "Renombra muchos archivos a la vez con vista previa en tiempo real, detección de duplicados y botón para deshacer.",
            how: &[
                "Haz clic derecho → «Renombrar en lote» o pulsa Abrir y añade tus archivos.",
                "Combina buscar/reemplazar, prefijo, sufijo, numeración, mayúsculas y espacios.",
                "Revisa la tabla en verde antes de aplicar; si te equivocas, pulsa Deshacer.",
            ],
            why: "Ahorra muchísimo tiempo al ordenar carpetas con decenas de fotos, sprites o documentos.",
            previews: [
                ("1. Reglas combinables", "Numerar · Buscar/Reemplazar · Espacios → _", "Reglas"),
                ("2. Vista previa segura", "Avisa de conflictos y permite Deshacer", "Seguro"),
            ],
            screenshot: None,
        },
        "peek" => ModuleGuide {
            what: "Vista rápida real al estilo macOS: selecciona un archivo en el Explorador y míralo en una ventana flotante sin abrir otra app.",
            how: &[
                "Haz 1 clic en un archivo en una carpeta y pulsa Ctrl+Espacio.",
                "Soporta imágenes, SVG, HTML, PDF, vídeos MP4, audio, Markdown, código y fotos dentro de ZIP/RAR.",
                "Usa ← / → para pasar al siguiente archivo, Enter para abrirlo normal y Esc para cerrar.",
            ],
            why: "Te permite ojear carpetas llenas de fotos, vídeos, PDFs o ZIPs rapidísimo sin abrir cinco programas.",
            previews: [
                ("1. Vista previa real", "SVG · HTML · PDF · MP4 · Audio · Código", "WebView2"),
                ("2. Galería en ZIP/RAR", "Miniaturas en memoria sin descomprimir al disco", "Archivos"),
            ],
            screenshot: None,
        },
        "rocamonitor" => ModuleGuide {
            what: "Monitor ultraligero de CPU, RAM, GPU y red en tiempo real con iconos dinámicos en la bandeja, panel rápido y alertas de carga alta.",
            how: &[
                "Cuando está activo, muestra el uso en vivo de CPU y RAM directamente en la bandeja.",
                "Pulsa Abrir en esta tarjeta (o clic central en su icono) para abrir el panel con gráficas y procesos.",
                "Clic derecho en su icono para alternar estilo (Pixel/Barra), modo combinado o abrir sus ajustes.",
            ],
            why: "Te permite ver al instante si algo está comiendo CPU o RAM sin tener el Administrador de tareas abierto todo el día.",
            previews: [
                ("1. Icono en vivo", "CPU · RAM · GPU · Alertas de umbral", "Tiempo real"),
                ("2. Panel rápido", "Gráficas en tiempo real y Top procesos", "Nativo"),
            ],
            screenshot: Some(r"E:\anti\rocastore-web\public\screenshots\rocamonitor\1.png"),
        },
        _ => ModuleGuide {
            what: "Utilidad modular integrada dentro de la suite RocaToys.",
            how: &["Activa o desactiva el módulo desde esta misma pantalla."],
            why: "Ahorra memoria ejecutándose solo cuando la necesitas.",
            previews: [
                ("Vista rápida", "Configura su atajo arriba", "Módulo"),
                ("Control total", "Activable desde el reloj", "RocaToys"),
            ],
            screenshot: None,
        },
    }
}

impl SettingsView {
    fn save_and_reload(&mut self) {
        let _ = self.cfg.save();
        tray::notify_reload();
    }

    fn save_rocapin(&mut self) {
        let _ = self.rocapin_cfg.save();
        tray::notify_reload();
    }

    fn save_rocamonitor(&mut self) {
        self.rocamonitor_cfg.save();
        roca_monitor::service::reload_config();
        tray::notify_reload();
    }

    fn categories(&self) -> Vec<&'static str> {
        let mut cats = Vec::new();
        for m in &self.modules {
            let c = m.meta().category;
            if !cats.contains(&c) {
                cats.push(c);
            }
        }
        cats
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let key = stroke.key.to_ascii_lowercase();
        if self.config_modal.is_some() && key == "escape" {
            self.config_modal = None;
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.info_modal.is_some() && key == "escape" {
            self.info_modal = None;
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let Some((mod_id, hk_id)) = self.recording.clone() else {
            return;
        };
        cx.stop_propagation();

        if key == "escape" {
            self.recording = None;
            cx.notify();
            return;
        }
        if matches!(key.as_str(), "backspace" | "delete") && !stroke.modifiers.control && !stroke.modifiers.alt {
            if let Some(mcfg) = self.cfg.modules.get_mut(&mod_id) {
                mcfg.hotkeys.insert(hk_id, "Off".to_owned());
            }
            self.recording = None;
            self.save_and_reload();
            self.status = Some("Atajo desactivado".to_owned());
            cx.notify();
            return;
        }
        if matches!(key.as_str(), "shift" | "control" | "alt" | "platform" | "function" | "super" | "meta") {
            return;
        }

        let mut parts: Vec<String> = Vec::new();
        if stroke.modifiers.control {
            parts.push("Ctrl".to_owned());
        }
        if stroke.modifiers.alt {
            parts.push("Alt".to_owned());
        }
        if stroke.modifiers.shift {
            parts.push("Shift".to_owned());
        }
        if stroke.modifiers.platform {
            parts.push("Win".to_owned());
        }
        let main_key = match key.as_str() {
            "printscreen" | "snapshot" | "prtsc" | "prtscr" => "Impr Pant".to_owned(),
            "space" => "Espacio".to_owned(),
            k => k.to_ascii_uppercase(),
        };
        let has_modifier = !parts.is_empty();
        let is_function_key = key
            .strip_prefix('f')
            .and_then(|n| n.parse::<u8>().ok())
            .is_some_and(|n| (1..=12).contains(&n));
        let allowed_solo = main_key == "Impr Pant" || is_function_key;
        if !has_modifier && !allowed_solo {
            self.status = Some("Añade Ctrl, Alt, Shift o Win (o usa Impr Pant / F1–F12)".to_owned());
            cx.notify();
            return;
        }
        parts.push(main_key);
        let shortcut = parts.join("+");
        self.finish_recording(&mod_id, &hk_id, shortcut, cx);
    }

    fn finish_recording(&mut self, mod_id: &str, hk_id: &str, shortcut: String, cx: &mut Context<Self>) {
        if let Some(mcfg) = self.cfg.modules.get_mut(mod_id) {
            mcfg.hotkeys.insert(hk_id.to_owned(), shortcut.clone());
        }
        self.recording = None;
        self.save_and_reload();
        self.status = Some(format!("Atajo guardado: {}", format_hotkey(&shortcut)));
        cx.notify();
    }

    fn start_recording(&mut self, mod_id: String, hk_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.recording = Some((mod_id.clone(), hk_id.clone()));
        self.focus.focus(window);
        cx.notify();

        // Windows no siempre envía WM_KEYDOWN para Impr Pant (VK_SNAPSHOT);
        // sondeamos GetAsyncKeyState mientras está grabando para capturarlo siempre
        // (tanto solo como con Ctrl / Alt / Shift / Win).
        cx.spawn(async move |this, cx| {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_SNAPSHOT,
            };
            let down = |vk: i32| unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 };
            // Esperar a que suelte Impr Pant si ya estaba pulsada al hacer clic
            let mut prev_prtsc = down(VK_SNAPSHOT as i32);
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(25))
                    .await;
                let still_recording = this
                    .update(cx, |view, _| {
                        view.recording
                            .as_ref()
                            .is_some_and(|(m, h)| m == &mod_id && h == &hk_id)
                    })
                    .unwrap_or(false);
                if !still_recording {
                    break;
                }
                let prtsc = down(VK_SNAPSHOT as i32);
                if prtsc && !prev_prtsc {
                    let mut parts: Vec<String> = Vec::new();
                    if down(VK_CONTROL as i32) {
                        parts.push("Ctrl".to_owned());
                    }
                    if down(VK_MENU as i32) {
                        parts.push("Alt".to_owned());
                    }
                    if down(VK_SHIFT as i32) {
                        parts.push("Shift".to_owned());
                    }
                    if down(VK_LWIN as i32) || down(VK_RWIN as i32) {
                        parts.push("Win".to_owned());
                    }
                    parts.push("Impr Pant".to_owned());
                    let shortcut = parts.join("+");
                    let _ = this.update(cx, |view, cx| {
                        if view
                            .recording
                            .as_ref()
                            .is_some_and(|(m, h)| m == &mod_id && h == &hk_id)
                        {
                            view.finish_recording(&mod_id, &hk_id, shortcut, cx);
                        }
                    });
                    break;
                }
                prev_prtsc = prtsc;
            }
        })
        .detach();
    }

    fn switch_el(on: bool, p: &Palette) -> impl IntoElement {
        div()
            .relative()
            .flex_none()
            .w(px(36.))
            .h(px(20.))
            .rounded_full()
            .bg(rgb(if on { p.accent } else { 0x333530 }))
            .child(
                div()
                    .absolute()
                    .top(px(3.))
                    .left(px(if on { 19. } else { 3. }))
                    .size(px(14.))
                    .rounded_full()
                    .bg(rgb(if on { p.accent_text } else { 0xd0d8d2 })),
            )
    }

    fn module_icon(mod_id: &str, size_px: f32, p: &Palette) -> impl IntoElement {
        let asset = match mod_id {
            "rocartes" => Some("rocartes.png"),
            "rocapin" => Some("rocapin.png"),
            "color-picker" => Some("color-picker.png"),
            "file-locksmith" => Some("file-locksmith.png"),
            "batch-rename" => Some("batch-rename.png"),
            "vm-paste" => Some("vm-paste.png"),
            "plain-paste" => Some("plain-paste.png"),
            "roca-converter" => Some("roca-converter.png"),
            "rocatraductor" => Some("rocatraductor.png"),
            "peek" => Some("peek.png"),
            "rocamonitor" => Some("rocamonitor.png"),
            _ => None,
        };
        let radius = px((size_px * 0.24).max(4.));
        if let Some(path) = asset {
            div()
                .flex_none()
                .size(px(size_px))
                .rounded(radius)
                .overflow_hidden()
                .child(
                    img(ImageSource::Resource(Resource::Embedded(path.into())))
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                )
        } else {
            let label = match mod_id {
                "vm-paste" => "VM",
                "plain-paste" => "Aa",
                "peek" => "PK",
                _ => "RT",
            };
            let font_sz = if size_px >= 28. { 11. } else { 8.5 };
            div()
                .flex_none()
                .size(px(size_px))
                .rounded(radius)
                .bg(rgba(p.accent_soft))
                .border_1()
                .border_color(rgba(p.border))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(font_sz))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.accent))
                .child(label)
        }
    }

    fn render_info_modal(&self, mod_id: &str, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(m) = self.modules.iter().find(|m| m.meta().id == mod_id) else {
            return div().id("info-modal-empty");
        };
        let meta = m.meta();
        let guide = module_guide(meta.id);
        let run_id = meta.id.to_owned();

        let mut how_list = div().flex().flex_col().gap(px(5.));
        for (i, step) in guide.how.iter().enumerate() {
            how_list = how_list.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_none()
                            .w(px(18.))
                            .h(px(18.))
                            .rounded_full()
                            .bg(rgba(p.accent_soft))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(10.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.accent))
                            .child((i + 1).to_string()),
                    )
                    .child(div().flex_1().text_size(px(12.)).text_color(rgb(p.text)).child(*step)),
            );
        }

        let screenshot_path = guide
            .screenshot
            .map(std::path::PathBuf::from)
            .filter(|path| path.exists());

        let preview_row = if let Some(sp) = screenshot_path {
            div()
                .flex()
                .gap(px(10.))
                .child(
                    div()
                        .flex_1()
                        .h(px(155.))
                        .rounded(px(9.))
                        .bg(rgb(p.raised))
                        .border_1()
                        .border_color(rgba(p.border))
                        .overflow_hidden()
                        .child(img(ImageSource::from(sp)).size_full().object_fit(ObjectFit::Contain)),
                )
                .child(
                    div()
                        .w(px(210.))
                        .h(px(155.))
                        .p(px(12.))
                        .rounded(px(9.))
                        .bg(rgb(p.raised))
                        .border_1()
                        .border_color(rgba(p.border))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(
                            div()
                                .px(px(7.))
                                .py(px(2.))
                                .rounded_full()
                                .bg(rgba(p.accent_soft))
                                .text_size(px(9.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.accent))
                                .child(guide.previews[1].2),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .child(div().text_size(px(12.5)).font_weight(FontWeight::BOLD).text_color(rgb(p.text)).child(guide.previews[1].0))
                                .child(div().text_size(px(11.)).text_color(rgb(p.subtle)).child(guide.previews[1].1)),
                        ),
                )
        } else {
            let mut row = div().flex().gap(px(10.));
            for (title, sub, badge) in guide.previews {
                row = row.child(
                    div()
                        .flex_1()
                        .h(px(118.))
                        .p(px(12.))
                        .rounded(px(9.))
                        .bg(rgb(p.raised))
                        .border_1()
                        .border_color(rgba(p.border))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(Self::module_icon(meta.id, 26., p))
                                .child(
                                    div()
                                        .px(px(7.))
                                        .py(px(2.))
                                        .rounded_full()
                                        .bg(rgba(p.accent_soft))
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.accent))
                                        .child(badge),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .child(div().text_size(px(12.5)).font_weight(FontWeight::BOLD).text_color(rgb(p.text)).child(title))
                                .child(div().text_size(px(11.)).text_color(rgb(p.subtle)).child(sub)),
                        ),
                );
            }
            row
        };

        div()
            .id("info-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(0x000000b8))
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.))
            .on_click(cx.listener(|this, _, _, cx| {
                this.info_modal = None;
                cx.notify();
            }))
            .child(
                div()
                    .id("info-modal-card")
                    .w(px(620.))
                    .max_h_full()
                    .p(px(20.))
                    .rounded(px(14.))
                    .bg(rgb(p.card))
                    .border_1()
                    .border_color(rgba(0xffffff24))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .overflow_y_scroll()
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.stop_propagation();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pb(px(12.))
                            .border_b_1()
                            .border_color(rgba(p.border))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .child(Self::module_icon(meta.id, 42., p))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(div().text_size(px(17.)).font_weight(FontWeight::BOLD).text_color(rgb(p.text)).child(meta.name))
                                            .child(div().text_size(px(11.5)).text_color(rgb(p.subtle)).child(meta.category)),
                                    ),
                            )
                            .child(
                                div()
                                    .id("info-modal-x")
                                    .px(px(10.))
                                    .h(px(28.))
                                    .flex()
                                    .items_center()
                                    .rounded(px(7.))
                                    .bg(rgb(p.raised))
                                    .border_1()
                                    .border_color(rgba(p.border))
                                    .text_size(px(12.))
                                    .text_color(rgb(p.subtle))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.info_modal = None;
                                        cx.notify();
                                    }))
                                    .child("Cerrar"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(div().text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(rgb(p.accent)).child("QUÉ HACE"))
                            .child(div().text_size(px(12.5)).text_color(rgb(p.text)).child(guide.what)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(div().text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(rgb(p.accent)).child("CÓMO SE USA"))
                            .child(how_list),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(div().text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(rgb(p.accent)).child("PARA QUÉ SIRVE"))
                            .child(div().text_size(px(12.)).text_color(rgb(p.subtle)).child(guide.why)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(div().text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(rgb(p.accent)).child("CAPTURAS Y VISTA RÁPIDA"))
                            .child(preview_row),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(8.))
                            .pt(px(8.))
                            .border_t_1()
                            .border_color(rgba(p.border))
                            .when(meta.ready, |bar| {
                                bar.child(
                                    div()
                                        .id("info-modal-open")
                                        .px(px(14.))
                                        .h(px(30.))
                                        .flex()
                                        .items_center()
                                        .rounded(px(7.))
                                        .bg(rgb(p.accent))
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.accent_text))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(m) = this.modules.iter().find(|m| m.meta().id == run_id) {
                                                let cfg = this.cfg.modules.get(&run_id).cloned().unwrap_or_default();
                                                this.status = Some(match m.run("default", &cfg) {
                                                    Ok(msg) => msg,
                                                    Err(err) => err,
                                                });
                                            }
                                            this.info_modal = None;
                                            cx.notify();
                                        }))
                                        .child("Abrir ahora"),
                                )
                            }),
                    ),
            )
    }

    fn render_shortcut_summary(&self, p: &Palette) -> impl IntoElement {
        let norm_key = |raw: &str| -> String {
            if let Some(hk) = rocatoy_core::parse_hotkey(raw) {
                format!("{}:{}", hk.mods, hk.vk)
            } else {
                format_hotkey(raw).to_ascii_lowercase()
            }
        };

        let mut freq: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for m in &self.modules {
            let meta = m.meta();
            let mcfg = self.cfg.modules.get(meta.id).cloned().unwrap_or_default();
            if !mcfg.enabled {
                continue;
            }
            for hk in m.hotkey_defs() {
                let raw = mcfg
                    .hotkeys
                    .get(hk.id)
                    .map(String::as_str)
                    .unwrap_or(hk.default_shortcut);
                if raw.eq_ignore_ascii_case("off") || raw.trim().is_empty() {
                    continue;
                }
                *freq.entry(norm_key(raw)).or_insert(0) += 1;
            }
        }
        let conflict_keys: usize = freq.values().filter(|&&c| c > 1).count();

        let mut rows = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .pt(px(8.))
            .border_t_1()
            .border_color(rgba(0xffffff0f));

        let mut count = 0usize;
        for m in &self.modules {
            let meta = m.meta();
            let hks = m.hotkey_defs();
            if hks.is_empty() {
                continue;
            }
            let mcfg = self.cfg.modules.get(meta.id).cloned().unwrap_or_default();
            for hk in hks {
                count += 1;
                let current_raw = mcfg
                    .hotkeys
                    .get(hk.id)
                    .map(String::as_str)
                    .unwrap_or(hk.default_shortcut);
                let is_recording = self
                    .recording
                    .as_ref()
                    .is_some_and(|(mid, hid)| mid == meta.id && hid == hk.id);
                let is_off = current_raw.eq_ignore_ascii_case("off") || current_raw.trim().is_empty();
                let is_dup = mcfg.enabled
                    && !is_off
                    && !is_recording
                    && freq.get(&norm_key(current_raw)).copied().unwrap_or(0) > 1;
                let key_text: SharedString = if is_recording {
                    "Pulsa teclas…".into()
                } else {
                    format_hotkey(current_raw).into()
                };
                let chip_color = if is_recording {
                    p.accent
                } else if is_dup {
                    0xf87171
                } else if !mcfg.enabled || is_off {
                    p.quiet
                } else {
                    p.text
                };

                rows = rows.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .py(px(3.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .min_w_0()
                                .child(Self::module_icon(meta.id, 20., p))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(if is_dup {
                                            0xf87171
                                        } else if mcfg.enabled {
                                            p.text
                                        } else {
                                            p.subtle
                                        }))
                                        .child(meta.name),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(rgb(if is_dup { 0xf87171 } else { p.subtle }))
                                        .child(format!("— {}", hk.label)),
                                )
                                .when(is_dup, |r| {
                                    r.child(
                                        div()
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded_full()
                                            .bg(rgba(0xf8717126))
                                            .border_1()
                                            .border_color(rgba(0xf8717155))
                                            .text_size(px(10.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0xf87171))
                                            .child("Repetido"),
                                    )
                                })
                                .when(!mcfg.enabled, |r| {
                                    r.child(
                                        div()
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded_full()
                                            .bg(rgba(0xffffff10))
                                            .text_size(px(10.))
                                            .text_color(rgb(p.quiet))
                                            .child("Desactivado"),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex_none()
                                .px(px(9.))
                                .h(px(23.))
                                .flex()
                                .items_center()
                                .rounded(px(6.))
                                .bg(if is_recording {
                                    rgba(p.accent_soft)
                                } else if is_dup {
                                    rgba(0xf8717126)
                                } else {
                                    rgb(p.raised).into()
                                })
                                .border_1()
                                .border_color(if is_recording {
                                    rgb(p.accent).into()
                                } else if is_dup {
                                    rgb(0xf87171).into()
                                } else {
                                    rgba(p.border)
                                })
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(chip_color))
                                .child(key_text),
                        ),
                );
            }
        }

        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .mt(px(4.))
            .p(px(14.))
            .rounded(px(12.))
            .bg(rgb(p.card))
            .border_1()
            .border_color(if conflict_keys > 0 {
                rgba(0xf8717166)
            } else {
                rgba(p.border)
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(p.text))
                                    .child("Resumen de atajos"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(if conflict_keys > 0 {
                                        0xf87171
                                    } else {
                                        p.subtle
                                    }))
                                    .child(if conflict_keys > 0 {
                                        "Hay atajos repetidos: cámbialos para que no choquen."
                                    } else {
                                        "Se actualiza al instante cuando cambias cualquier tecla arriba."
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .when(conflict_keys > 0, |d| {
                                d.child(
                                    div()
                                        .px(px(8.))
                                        .py(px(2.))
                                        .rounded_full()
                                        .bg(rgba(0xf8717126))
                                        .border_1()
                                        .border_color(rgba(0xf8717155))
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0xf87171))
                                        .child(if conflict_keys == 1 {
                                            "1 repetido".to_owned()
                                        } else {
                                            format!("{conflict_keys} repetidos")
                                        }),
                                )
                            })
                            .child(
                                div()
                                    .px(px(8.))
                                    .py(px(2.))
                                    .rounded_full()
                                    .bg(rgba(p.accent_soft))
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.accent))
                                    .child(format!("{count} atajos")),
                            ),
                    ),
            )
            .child(rows)
    }

    fn render_module_card(&self, idx: usize, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let m = &self.modules[idx];
        let meta = m.meta();
        let mod_id = meta.id.to_owned();
        let mcfg = self.cfg.modules.get(meta.id).cloned().unwrap_or_default();
        let enabled = mcfg.enabled;
        let mod_id_toggle = mod_id.clone();
        let mod_id_run = mod_id.clone();
        let mod_id_info = mod_id.clone();
        let mod_id_info_btn = mod_id.clone();
        let mod_id_cfg_btn = mod_id.clone();
        let has_config_modal = matches!(meta.id, "rocapin" | "rocamonitor");
        let accent = p.accent;
        let accent_soft = p.accent_soft;
        let border = p.border;
        let raised = p.raised;
        let subtle = p.subtle;
        let quiet = p.quiet;
        let text = p.text;
        let accent_text = p.accent_text;

        let mut card = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(14.))
            .rounded(px(12.))
            .bg(rgb(p.card))
            .border_1()
            .border_color(rgba(if enabled { border } else { 0xffffff0d }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .id(SharedString::from(format!("info-card-{}", meta.id)))
                            .flex()
                            .items_center()
                            .gap(px(11.))
                            .min_w_0()
                            .flex_1()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.info_modal = Some(mod_id_info.clone());
                                cx.notify();
                            }))
                            .child(Self::module_icon(meta.id, 36., p))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .child(div().text_size(px(14.)).font_weight(FontWeight::BOLD).text_color(rgb(text)).child(meta.name))
                                            .child(
                                                div()
                                                    .px(px(7.))
                                                    .py(px(1.))
                                                    .rounded_full()
                                                    .text_size(px(10.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .bg(rgba(if meta.ready { accent_soft } else { 0xffffff12 }))
                                                    .text_color(rgb(if meta.ready { accent } else { subtle }))
                                                    .child(if meta.ready { "Listo" } else { "Próximamente" }),
                                            )
                                            .when(!enabled, |row| {
                                                row.child(div().w(px(6.)).h(px(6.)).rounded_full().bg(rgb(quiet)))
                                            }),
                                    )
                                    .child(div().text_size(px(12.)).text_color(rgb(subtle)).child(meta.description)),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .id(SharedString::from(format!("info-btn-{}", meta.id)))
                                    .w(px(26.))
                                    .h(px(26.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(7.))
                                    .bg(rgb(raised))
                                    .border_1()
                                    .border_color(rgba(border))
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(subtle))
                                    .cursor_pointer()
                                    .hover(|s| s.text_color(rgb(text)).border_color(rgb(accent)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.info_modal = Some(mod_id_info_btn.clone());
                                        cx.notify();
                                    }))
                                    .child("i"),
                            )
                            .when(has_config_modal, |row| {
                                row.child(
                                    div()
                                        .id(SharedString::from(format!("cfg-{}", meta.id)))
                                        .px(px(10.))
                                        .h(px(28.))
                                        .flex()
                                        .items_center()
                                        .rounded(px(7.))
                                        .bg(rgb(raised))
                                        .border_1()
                                        .border_color(rgba(border))
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(text))
                                        .cursor_pointer()
                                        .hover(|s| s.border_color(rgb(accent)).text_color(rgb(accent)))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.config_modal = Some(mod_id_cfg_btn.clone());
                                            cx.notify();
                                        }))
                                        .child("Configurar"),
                                )
                            })
                            .when(meta.ready, |row| {
                                row.child(
                                    div()
                                        .id(SharedString::from(format!("run-{}", meta.id)))
                                        .px(px(10.))
                                        .h(px(28.))
                                        .flex()
                                        .items_center()
                                        .rounded(px(7.))
                                        .bg(rgb(accent))
                                        .text_color(rgb(accent_text))
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(m) = this.modules.iter().find(|m| m.meta().id == mod_id_run) {
                                                let cfg = this.cfg.modules.get(&mod_id_run).cloned().unwrap_or_default();
                                                this.status = Some(match m.run("default", &cfg) {
                                                    Ok(msg) => msg,
                                                    Err(err) => err,
                                                });
                                                cx.notify();
                                            }
                                        }))
                                        .child("Abrir"),
                                )
                            })
                            .child(
                                div()
                                    .id(SharedString::from(format!("toggle-{}", meta.id)))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let entry = this.cfg.modules.entry(mod_id_toggle.clone()).or_default();
                                        entry.enabled = !entry.enabled;
                                        let state_txt = if entry.enabled { "activado" } else { "desactivado" };
                                        this.status = Some(format!("Módulo {} {state_txt}", mod_id_toggle));
                                        this.save_and_reload();
                                        cx.notify();
                                    }))
                                    .child(Self::switch_el(enabled, p)),
                            ),
                    ),
            );

        // Atajos autogenerados
        let hks = m.hotkey_defs();
        if !hks.is_empty() {
            let mut hk_list = div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .pt(px(8.))
                .border_t_1()
                .border_color(rgba(0xffffff0f));
            for hk in hks {
                let current_raw = mcfg
                    .hotkeys
                    .get(hk.id)
                    .map(String::as_str)
                    .unwrap_or(hk.default_shortcut);
                let is_recording = self.recording.as_ref().is_some_and(|(mid, hid)| mid == meta.id && hid == hk.id);
                let label_txt: SharedString = if is_recording {
                    "Pulsa teclas…".into()
                } else {
                    format_hotkey(current_raw).into()
                };
                let mid = meta.id.to_owned();
                let hid = hk.id.to_owned();
                hk_list = hk_list.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_size(px(12.)).text_color(rgb(subtle)).child(hk.label))
                        .child(
                            div()
                                .id(SharedString::from(format!("hk-{}-{}", meta.id, hk.id)))
                                .px(px(10.))
                                .h(px(26.))
                                .flex()
                                .items_center()
                                .rounded(px(6.))
                                .bg(if is_recording { rgba(accent_soft) } else { rgb(raised).into() })
                                .border_1()
                                .border_color(if is_recording { rgb(accent).into() } else { rgba(border) })
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if is_recording { accent } else { text }))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.start_recording(mid.clone(), hid.clone(), window, cx);
                                }))
                                .child(label_txt),
                        ),
                );
            }
            card = card.child(hk_list);
        }

        // Opciones autogeneradas
        let opts = m.option_defs();
        if !opts.is_empty() {
            let mut opt_list = div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .pt(px(8.))
                .border_t_1()
                .border_color(rgba(0xffffff0f));
            for opt in opts {
                match opt.kind {
                    OptionKind::Toggle => {
                        let def_b = match opt.default_value {
                            OptionValue::Bool(b) => b,
                            _ => false,
                        };
                        let cur = mcfg.options.get(opt.id).and_then(|v| v.as_bool()).unwrap_or(def_b);
                        let mid = meta.id.to_owned();
                        let oid = opt.id.to_owned();
                        opt_list = opt_list.child(
                            div()
                                .id(SharedString::from(format!("opt-{}-{}", meta.id, opt.id)))
                                .flex()
                                .items_center()
                                .justify_between()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let entry = this.cfg.modules.entry(mid.clone()).or_default();
                                    let next = !entry.options.get(&oid).and_then(|v| v.as_bool()).unwrap_or(def_b);
                                    entry.options.insert(oid.clone(), serde_json::Value::Bool(next));
                                    this.save_and_reload();
                                    cx.notify();
                                }))
                                .child(div().text_size(px(12.)).text_color(rgb(subtle)).child(opt.label))
                                .child(Self::switch_el(cur, p)),
                        );
                    }
                    OptionKind::Stepper { min, max, step, unit } => {
                        let def_i = match opt.default_value {
                            OptionValue::Int(i) => i,
                            _ => min,
                        };
                        let cur = mcfg.options.get(opt.id).and_then(|v| v.as_i64()).unwrap_or(def_i);
                        let mid_d = meta.id.to_owned();
                        let oid_d = opt.id.to_owned();
                        let mid_u = meta.id.to_owned();
                        let oid_u = opt.id.to_owned();
                        opt_list = opt_list.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_size(px(12.)).text_color(rgb(subtle)).child(opt.label))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("opt-d-{}-{}", meta.id, opt.id)))
                                                .w(px(24.))
                                                .h(px(24.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .rounded(px(6.))
                                                .bg(rgb(raised))
                                                .border_1()
                                                .border_color(rgba(border))
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let entry = this.cfg.modules.entry(mid_d.clone()).or_default();
                                                    let v = entry.options.get(&oid_d).and_then(|v| v.as_i64()).unwrap_or(def_i);
                                                    entry.options.insert(oid_d.clone(), serde_json::Value::from((v - step).clamp(min, max)));
                                                    this.save_and_reload();
                                                    cx.notify();
                                                }))
                                                .child("−"),
                                        )
                                        .child(div().min_w(px(46.)).text_center().text_size(px(12.)).text_color(rgb(text)).child(format!("{cur}{unit}")))
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("opt-u-{}-{}", meta.id, opt.id)))
                                                .w(px(24.))
                                                .h(px(24.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .rounded(px(6.))
                                                .bg(rgb(raised))
                                                .border_1()
                                                .border_color(rgba(border))
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let entry = this.cfg.modules.entry(mid_u.clone()).or_default();
                                                    let v = entry.options.get(&oid_u).and_then(|v| v.as_i64()).unwrap_or(def_i);
                                                    entry.options.insert(oid_u.clone(), serde_json::Value::from((v + step).clamp(min, max)));
                                                    this.save_and_reload();
                                                    cx.notify();
                                                }))
                                                .child("+"),
                                        ),
                                ),
                        );
                    }
                    OptionKind::Text => {}
                }
            }
            card = card.child(opt_list);
        }

        card
    }

    fn render_config_modal(&self, mod_id: &str, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let title = match mod_id {
            "rocapin" => "Configurar RocaPin",
            "rocamonitor" => "Configurar RocaMonitor",
            _ => "Configuración",
        };
        let subtitle = "Ajustes integrados en RocaToys · se guardan y aplican en vivo";
        let bg_card = p.card;
        let raised = p.raised;
        let border = p.border;
        let text = p.text;
        let subtle = p.subtle;
        let accent = p.accent;
        let accent_text = p.accent_text;
        let is_monitor = mod_id == "rocamonitor";
        let is_pin = mod_id == "rocapin";
        let pin_show_border = is_pin && self.rocapin_cfg.show_border;
        let pin_c1 = Self::rocapin_color_hex(&self.rocapin_cfg.border_color);
        let pin_c2 = Self::rocapin_color_hex(&self.rocapin_cfg.border_color_2);
        let pin_thick = (self.rocapin_cfg.border_thickness.clamp(1, 8)) as f32;
        let pin_effect = self.rocapin_cfg.border_effect.as_str();
        let panel_border_col = if pin_show_border { rgb(pin_c1).into() } else { rgba(border) };
        let panel_border_w = if pin_show_border { px(pin_thick) } else { px(1.) };

        let body = div()
            .id("config-modal-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(18.))
            .py(px(14.))
            .when(mod_id == "rocapin", |el| el.child(self.render_rocapin_options(p, cx)))
            .when(mod_id == "rocamonitor", |el| el.child(self.render_rocamonitor_options(p, cx)));

        let mut panel = div()
            .id("config-modal-panel")
            .w(px(if is_monitor { 650. } else { 620. }))
            .max_w_full()
            .max_h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(14.))
            .bg(rgb(bg_card))
            .border(panel_border_w)
            .border_color(panel_border_col)
            .on_click(|_, _, cx| {
                cx.stop_propagation();
            });

        if pin_show_border && matches!(pin_effect, "gradient" | "wave" | "rainbow") {
            let mut strip = div().w_full().h(px(pin_thick.max(3.))).flex().flex_none();
            if pin_effect == "rainbow" {
                for seg in [0xEF4444u32, 0xF59E0B, 0x10B981, 0x06B6D4, 0x38BDF8, 0xA855F7, 0xEC4899] {
                    strip = strip.child(div().flex_1().h_full().bg(rgb(seg)));
                }
            } else {
                strip = strip
                    .child(div().flex_1().h_full().bg(rgb(pin_c1)))
                    .child(div().flex_1().h_full().bg(rgb(pin_c2)));
            }
            panel = panel.child(strip);
        }

        div()
            .id("config-modal-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(22.))
            .bg(rgba(0x000000a8))
            .on_click(cx.listener(|this, _, _, cx| {
                this.config_modal = None;
                cx.notify();
            }))
            .child(
                panel
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .px(px(18.))
                            .py(px(14.))
                            .border_b_1()
                            .border_color(rgba(0xffffff12))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(11.))
                                    .min_w_0()
                                    .child(Self::module_icon(mod_id, 36., p))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_size(px(16.))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(text))
                                                    .child(title),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(rgb(subtle))
                                                    .child(subtitle),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .id("config-modal-close-x")
                                    .w(px(28.))
                                    .h(px(28.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(7.))
                                    .bg(rgb(raised))
                                    .border_1()
                                    .border_color(rgba(border))
                                    .text_size(px(13.))
                                    .text_color(rgb(subtle))
                                    .cursor_pointer()
                                    .hover(|s| s.text_color(rgb(text)).border_color(rgb(accent)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.config_modal = None;
                                        cx.notify();
                                    }))
                                    .child("✕"),
                            ),
                    )
                    .child(body)
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .px(px(18.))
                            .py(px(12.))
                            .border_t_1()
                            .border_color(rgba(0xffffff12))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(subtle))
                                    .child("Pulsa Esc o haz clic fuera para cerrar"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .when(is_monitor, |row| {
                                        row.child(
                                            div()
                                                .id("config-modal-open-dash")
                                                .px(px(12.))
                                                .h(px(30.))
                                                .flex()
                                                .items_center()
                                                .rounded(px(7.))
                                                .bg(rgb(raised))
                                                .border_1()
                                                .border_color(rgba(border))
                                                .text_size(px(12.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(text))
                                                .cursor_pointer()
                                                .hover(|s| s.border_color(rgb(accent)).text_color(rgb(accent)))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    roca_monitor::service::show_dashboard();
                                                    this.status = Some("Panel de RocaMonitor abierto".to_owned());
                                                    cx.notify();
                                                }))
                                                .child("Abrir panel en vivo"),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id("config-modal-done")
                                            .px(px(14.))
                                            .h(px(30.))
                                            .flex()
                                            .items_center()
                                            .rounded(px(7.))
                                            .bg(rgb(accent))
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(accent_text))
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.config_modal = None;
                                                cx.notify();
                                            }))
                                            .child("Listo"),
                                    ),
                            ),
                    ),
            )
    }

    fn rocapin_color_hex(name: &str) -> u32 {
        match name.to_ascii_lowercase().as_str() {
            "blue" => 0x38BDF8,
            "red" => 0xEF4444,
            "purple" => 0xA855F7,
            "orange" => 0xF59E0B,
            "cyan" => 0x06B6D4,
            "pink" => 0xEC4899,
            "white" => 0xFFFFFF,
            _ => 0x10B981,
        }
    }

    fn monitor_combined_preview(mode: roca_monitor::icon::CombinedGpuMode) -> impl IntoElement {
        use roca_monitor::icon::CombinedGpuMode;
        const TRACK: u32 = 0x3F3A36;
        const GREEN: u32 = 0x22C55E;
        const AMBER: u32 = 0xF59E0B;
        const RED: u32 = 0xEF4444;
        const CYAN: u32 = 0x38BDF8;
        const PINK: u32 = 0xF472B6;
        const PURPLE: u32 = 0xA855F7;

        let rect = |x: f32, y: f32, w: f32, h: f32, col: u32| {
            div()
                .absolute()
                .left(px(x * 2.0))
                .top(px(y * 2.0))
                .w(px(w * 2.0))
                .h(px(h * 2.0))
                .bg(rgb(col))
        };

        let mut canvas = div()
            .relative()
            .flex_none()
            .w(px(32.))
            .h(px(32.))
            .rounded(px(6.))
            .bg(rgb(0x18181B))
            .border_1()
            .border_color(rgba(0xffffff26));

        match mode {
            CombinedGpuMode::CpuRamOnly => {
                canvas = canvas
                    .child(rect(2., 1., 5., 14., TRACK))
                    .child(rect(2., 9., 5., 6., GREEN))
                    .child(rect(9., 1., 5., 14., TRACK))
                    .child(rect(9., 5., 5., 10., AMBER));
            }
            CombinedGpuMode::GpuOnLoad => {
                canvas = canvas
                    .child(rect(2., 1., 5., 10., TRACK))
                    .child(rect(2., 7., 5., 4., GREEN))
                    .child(rect(9., 1., 5., 10., TRACK))
                    .child(rect(9., 4., 5., 7., AMBER))
                    .child(rect(2., 12., 12., 3., TRACK))
                    .child(rect(2., 12., 10., 3., RED));
            }
            CombinedGpuMode::TwoVOneH => {
                canvas = canvas
                    .child(rect(2., 1., 5., 10., TRACK))
                    .child(rect(2., 7., 5., 4., GREEN))
                    .child(rect(9., 1., 5., 10., TRACK))
                    .child(rect(9., 4., 5., 7., AMBER))
                    .child(rect(2., 12., 12., 3., TRACK))
                    .child(rect(2., 12., 9., 3., CYAN))
                    .child(rect(2., 12., 5., 3., PURPLE));
            }
            CombinedGpuMode::ThreeVertical => {
                canvas = canvas
                    .child(rect(1., 1., 4., 14., TRACK))
                    .child(rect(1., 9., 4., 6., GREEN))
                    .child(rect(6., 1., 4., 14., TRACK))
                    .child(rect(6., 5., 4., 10., AMBER))
                    .child(rect(11., 1., 4., 14., TRACK))
                    .child(rect(11., 4., 4., 11., CYAN))
                    .child(rect(11., 9., 4., 6., PURPLE));
            }
            CombinedGpuMode::ThreeHorizontal => {
                canvas = canvas
                    .child(rect(1., 2., 14., 3., TRACK))
                    .child(rect(1., 2., 6., 3., GREEN))
                    .child(rect(1., 7., 14., 3., TRACK))
                    .child(rect(1., 7., 10., 3., AMBER))
                    .child(rect(1., 12., 14., 3., TRACK))
                    .child(rect(1., 12., 11., 3., PINK))
                    .child(rect(1., 12., 6., 3., PURPLE));
            }
        }
        canvas
    }

    fn monitor_style_preview(style: roca_monitor::icon::IconStyle) -> impl IntoElement {
        use roca_monitor::icon::IconStyle;
        let base = div()
            .flex_none()
            .w(px(30.))
            .h(px(30.))
            .rounded(px(6.))
            .bg(rgb(0x18181B))
            .border_1()
            .border_color(rgba(0xffffff26))
            .flex()
            .flex_col()
            .items_center()
            .justify_center();

        match style {
            IconStyle::Pixel => base
                .text_size(px(12.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0x22C55E))
                .child("42"),
            IconStyle::Bar => base
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(10.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xFFFFFF))
                        .child("42"),
                )
                .child(
                    div()
                        .w(px(22.))
                        .h(px(3.))
                        .rounded(px(1.))
                        .bg(rgb(0x3F3A36))
                        .child(div().w(px(12.)).h_full().rounded(px(1.)).bg(rgb(0xF59E0B))),
                ),
        }
    }

    fn render_rocamonitor_options(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        use roca_monitor::config::{AppTheme, TrayPlacement};
        use roca_monitor::icon::{CombinedGpuMode, IconStyle};
        use roca_monitor::tray::TrayMode;

        let mc = &self.rocamonitor_cfg;
        let accent = p.accent;
        let accent_soft = p.accent_soft;
        let accent_text = p.accent_text;
        let raised = p.raised;
        let border = p.border;
        let text = p.text;
        let subtle = p.subtle;

        let sec_label = |label: &'static str| {
            div()
                .text_size(px(10.5))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(subtle))
                .child(label)
        };

        let toggle_row = |id: &'static str, label: &'static str, on: bool, on_click: Box<dyn Fn(&mut SettingsView)>| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_between()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    on_click(this);
                    this.save_rocamonitor();
                    this.status = Some("Ajustes de RocaMonitor guardados".to_owned());
                    cx.notify();
                }))
                .child(div().text_size(px(12.)).text_color(rgb(text)).child(label))
                .child(Self::switch_el(on, p))
        };

        // 1. Tema visual con colorines reales
        let mut theme_row = div().w_full().flex().gap(px(8.));
        for (theme, id, bg_hex, card_hex, acc_hex) in [
            (AppTheme::SlateDark, "rm-th-slate", 0x0F172Au32, 0x1E293Bu32, 0x38BDF8u32),
            (AppTheme::MidnightPurple, "rm-th-purple", 0x13111Cu32, 0x1F1B2Eu32, 0xA855F7u32),
            (AppTheme::EmeraldDark, "rm-th-emerald", 0x071412u32, 0x0F2420u32, 0x22C55Eu32),
            (AppTheme::CleanLight, "rm-th-light", 0xEEF2F6u32, 0xFFFFFFu32, 0x2563EBu32),
        ] {
            let active = mc.theme == theme;
            theme_row = theme_row.child(
                div()
                    .id(id)
                    .flex_1()
                    .min_w_0()
                    .px(px(9.))
                    .py(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .rounded(px(9.))
                    .bg(if active { rgba(accent_soft) } else { rgb(raised).into() })
                    .border_1()
                    .border_color(if active { rgb(accent).into() } else { rgba(border) })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.rocamonitor_cfg.theme = theme;
                        this.save_rocamonitor();
                        this.status = Some("Ajustes de RocaMonitor guardados".to_owned());
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w_full()
                            .h(px(22.))
                            .rounded(px(5.))
                            .bg(rgb(bg_hex))
                            .border_1()
                            .border_color(rgba(0xffffff22))
                            .px(px(4.))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .child(div().w(px(12.)).h(px(12.)).rounded_full().bg(rgb(acc_hex)))
                            .child(div().flex_1().h(px(10.)).rounded(px(3.)).bg(rgb(card_hex))),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if active { accent } else { text }))
                            .child(theme.name()),
                    ),
            );
        }

        let mut placement_row = div().w_full().flex().gap(px(7.));
        for (pl, id, label, sub) in [
            (TrayPlacement::PrimaryOnly, "rm-pl-pri", "Solo principal", "Tray normal"),
            (TrayPlacement::SecondaryOnly, "rm-pl-sec", "Solo secundaria", "Solo otra pantalla"),
            (TrayPlacement::All, "rm-pl-all", "En todas", "Principal + otras"),
        ] {
            let active = mc.tray_placement == pl;
            placement_row = placement_row.child(
                div()
                    .id(id)
                    .flex_1()
                    .min_w_0()
                    .px(px(9.))
                    .py(px(7.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.))
                    .rounded(px(8.))
                    .bg(if active { rgba(accent_soft) } else { rgb(raised).into() })
                    .border_1()
                    .border_color(if active { rgb(accent).into() } else { rgba(border) })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.rocamonitor_cfg.tray_placement = pl;
                        this.save_rocamonitor();
                        this.status = Some(format!("Icono de barritas: {}", pl.name()));
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if active { accent } else { text }))
                            .child(label),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(rgb(subtle))
                            .child(sub),
                    ),
            );
        }

        // 2. Iconos en la bandeja con mini cuadrados
        let mut mode_row = div().w_full().flex().gap(px(8.));
        for (mode, id, label, sub) in [
            (TrayMode::TwoIcons, "rm-mode-2", "2 iconos (CPU + RAM)", "Números separados"),
            (TrayMode::OneCombined, "rm-mode-1", "1 icono (Barras)", "Todo en uno"),
        ] {
            let active = mc.mode == mode;
            let icon_box = if mode == TrayMode::TwoIcons {
                div()
                    .flex_none()
                    .flex()
                    .gap(px(3.))
                    .child(
                        div()
                            .w(px(22.))
                            .h(px(22.))
                            .rounded(px(4.))
                            .bg(rgb(0x18181B))
                            .border_1()
                            .border_color(rgba(0xffffff26))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(9.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0x22C55E))
                            .child("35"),
                    )
                    .child(
                        div()
                            .w(px(22.))
                            .h(px(22.))
                            .rounded(px(4.))
                            .bg(rgb(0x18181B))
                            .border_1()
                            .border_color(rgba(0xffffff26))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(9.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xF59E0B))
                            .child("68"),
                    )
            } else {
                div()
                    .flex_none()
                    .w(px(26.))
                    .h(px(26.))
                    .rounded(px(5.))
                    .bg(rgb(0x18181B))
                    .border_1()
                    .border_color(rgba(0xffffff26))
                    .flex()
                    .items_end()
                    .justify_center()
                    .gap(px(3.))
                    .pb(px(3.))
                    .child(div().w(px(6.)).h(px(11.)).rounded(px(1.)).bg(rgb(0x22C55E)))
                    .child(div().w(px(6.)).h(px(16.)).rounded(px(1.)).bg(rgb(0xF59E0B)))
            };

            mode_row = mode_row.child(
                div()
                    .id(id)
                    .flex_1()
                    .min_w_0()
                    .px(px(10.))
                    .py(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(9.))
                    .bg(if active { rgba(accent_soft) } else { rgb(raised).into() })
                    .border_1()
                    .border_color(if active { rgb(accent).into() } else { rgba(border) })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.rocamonitor_cfg.mode = mode;
                        this.save_rocamonitor();
                        this.status = Some("Ajustes de RocaMonitor guardados".to_owned());
                        cx.notify();
                    }))
                    .child(icon_box)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(if active { accent } else { text }))
                                    .child(label),
                            )
                            .child(div().text_size(px(10.5)).text_color(rgb(subtle)).child(sub)),
                    ),
            );
        }

        // 3. Icono combinado (CPU · RAM · GPU) — 5 cuadrados de vista previa reales
        let gpu_card = |gm: CombinedGpuMode, id: &'static str, title: &'static str, sub: Option<&'static str>| {
            let active = mc.combined_gpu == gm;
            div()
                .id(id)
                .flex_1()
                .min_w_0()
                .px(px(9.))
                .py(px(7.))
                .flex()
                .items_center()
                .gap(px(9.))
                .rounded(px(9.))
                .bg(if active { rgba(accent_soft) } else { rgb(raised).into() })
                .border_1()
                .border_color(if active { rgb(accent).into() } else { rgba(border) })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.rocamonitor_cfg.combined_gpu = gm;
                    if gm.uses_gpu() {
                        this.rocamonitor_cfg.mode = TrayMode::OneCombined;
                    }
                    this.save_rocamonitor();
                    this.status = Some("Ajustes de RocaMonitor guardados".to_owned());
                    cx.notify();
                }))
                .child(Self::monitor_combined_preview(gm))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if active { accent } else { text }))
                                .child(title),
                        )
                        .when_some(sub, |col, s| {
                            col.child(div().text_size(px(10.)).text_color(rgb(subtle)).child(s))
                        }),
                )
        };

        let gpu_grid = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(7.))
            .child(
                div()
                    .w_full()
                    .flex()
                    .gap(px(7.))
                    .child(gpu_card(CombinedGpuMode::CpuRamOnly, "rm-gpu-0", "Sin GPU", Some("Solo CPU + RAM")))
                    .child(gpu_card(CombinedGpuMode::GpuOnLoad, "rm-gpu-1", "1. GPU >= 60%", Some("Aparece abajo"))),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .gap(px(7.))
                    .child(gpu_card(CombinedGpuMode::TwoVOneH, "rm-gpu-2", "2. 2V + 1H", None))
                    .child(gpu_card(CombinedGpuMode::ThreeVertical, "rm-gpu-3", "3. 3 Vert.", None))
                    .child(gpu_card(CombinedGpuMode::ThreeHorizontal, "rm-gpu-4", "4. 3 Horiz.", None)),
            );

        // 4. Estilo de dígitos con vista previa
        let mut style_row = div().w_full().flex().gap(px(8.));
        for (style, id, label, sub) in [
            (IconStyle::Pixel, "rm-style-pix", "Pixel / Minecraft", "Número de color"),
            (IconStyle::Bar, "rm-style-bar", "Blanco + Barra", "Número + barrita"),
        ] {
            let active = mc.style == style;
            style_row = style_row.child(
                div()
                    .id(id)
                    .flex_1()
                    .min_w_0()
                    .px(px(10.))
                    .py(px(7.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(9.))
                    .bg(if active { rgba(accent_soft) } else { rgb(raised).into() })
                    .border_1()
                    .border_color(if active { rgb(accent).into() } else { rgba(border) })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.rocamonitor_cfg.style = style;
                        this.save_rocamonitor();
                        this.status = Some("Ajustes de RocaMonitor guardados".to_owned());
                        cx.notify();
                    }))
                    .child(Self::monitor_style_preview(style))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(if active { accent } else { text }))
                                    .child(label),
                            )
                            .child(div().text_size(px(10.5)).text_color(rgb(subtle)).child(sub)),
                    ),
            );
        }

        // 5. Intervalo
        let mut interval_row = div().w_full().flex().gap(px(7.));
        for (ms, id, label) in [
            (1000u32, "rm-int-1000", "1 seg"),
            (1500u32, "rm-int-1500", "1.5 seg"),
            (3000u32, "rm-int-3000", "3 seg"),
        ] {
            let active = mc.interval_ms == ms;
            interval_row = interval_row.child(
                div()
                    .id(id)
                    .flex_1()
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(7.))
                    .bg(if active { rgb(accent) } else { rgb(raised) })
                    .border_1()
                    .border_color(if active { rgb(accent).into() } else { rgba(border) })
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if active { rgb(accent_text) } else { rgb(subtle) })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.rocamonitor_cfg.interval_ms = ms;
                        this.save_rocamonitor();
                        this.status = Some("Ajustes de RocaMonitor guardados".to_owned());
                        cx.notify();
                    }))
                    .child(label),
            );
        }

        // 6. Presets umbral rojo/alerta
        let mut th_presets = div().flex().items_center().gap(px(6.));
        for (th, id, label) in [(70u8, "rm-th-70", "70%"), (80u8, "rm-th-80", "80%"), (90u8, "rm-th-90", "90%")] {
            let active = mc.alert_threshold == th;
            th_presets = th_presets.child(
                div()
                    .id(id)
                    .px(px(10.))
                    .h(px(26.))
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .bg(if active { rgb(accent) } else { rgb(raised) })
                    .border_1()
                    .border_color(if active { rgb(accent).into() } else { rgba(border) })
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if active { rgb(accent_text) } else { rgb(subtle) })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.rocamonitor_cfg.alert_threshold = th;
                        this.save_rocamonitor();
                        this.status = Some("Ajustes de RocaMonitor guardados".to_owned());
                        cx.notify();
                    }))
                    .child(label),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(sec_label("TEMA VISUAL"))
                    .child(
                        div()
                            .px(px(7.))
                            .py(px(1.))
                            .rounded_full()
                            .bg(rgba(accent_soft))
                            .text_size(px(9.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(accent))
                            .child("Integrado en vivo"),
                    ),
            )
            .child(theme_row)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(sec_label("ICONOS EN LA BANDEJA"))
                    .child(mode_row),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(sec_label("ICONO COMBINADO (CPU · RAM · GPU)"))
                    .child(gpu_grid),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(sec_label("ESTILO DE DÍGITOS"))
                    .child(style_row),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(sec_label("INTERVALO DE ACTUALIZACIÓN"))
                    .child(interval_row),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .pt(px(4.))
                    .child(sec_label("MÉTRICAS Y SISTEMA"))
                    .child(toggle_row(
                        "rm-show-net",
                        "Red en tooltip y panel",
                        mc.show_net,
                        Box::new(|t| t.rocamonitor_cfg.show_net = !t.rocamonitor_cfg.show_net),
                    ))
                    .child(toggle_row(
                        "rm-alerts",
                        "Alertas activas de carga alta",
                        mc.alerts_enabled,
                        Box::new(|t| t.rocamonitor_cfg.alerts_enabled = !t.rocamonitor_cfg.alerts_enabled),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .pt(px(2.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(sec_label("DÓNDE MOSTRAR EL ICONO DE BARRITAS"))
                            .when(mc.tray_placement.show_secondary(), |row| {
                                row.child(
                                    div()
                                        .id("rm-sec-reset-pos")
                                        .px(px(7.))
                                        .py(px(2.))
                                        .rounded(px(5.))
                                        .bg(rgb(raised))
                                        .border_1()
                                        .border_color(rgba(border))
                                        .text_size(px(10.))
                                        .text_color(rgb(subtle))
                                        .cursor_pointer()
                                        .hover(|s| s.text_color(rgb(text)).border_color(rgb(accent)))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.rocamonitor_cfg.secondary_tray_offset_x =
                                                roca_monitor::secondary_tray::DEFAULT_RIGHT_OFFSET;
                                            this.save_rocamonitor();
                                            this.status = Some("Posición del icono secundario restablecida".to_owned());
                                            cx.notify();
                                        }))
                                        .child("Restablecer posición"),
                                )
                            }),
                    )
                    .child(placement_row)
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(rgb(subtle))
                            .child(format!(
                                "Sincronizado en el mismo tick cada {:.1} s · Arrástralo en la barra para pegarlo al reloj",
                                mc.interval_ms as f32 / 1000.0
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(sec_label("UMBRAL ROJO / ALERTA (50% - 99%)"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .child(th_presets)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .id("rm-th-dec")
                                            .w(px(26.))
                                            .h(px(26.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .rounded(px(6.))
                                            .bg(rgb(raised))
                                            .border_1()
                                            .border_color(rgba(border))
                                            .text_size(px(13.))
                                            .text_color(rgb(text))
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.rocamonitor_cfg.alert_threshold =
                                                    this.rocamonitor_cfg.alert_threshold.saturating_sub(1).max(50);
                                                this.save_rocamonitor();
                                                this.status = Some("Ajustes de RocaMonitor guardados".to_owned());
                                                cx.notify();
                                            }))
                                            .child("−"),
                                    )
                                    .child(
                                        div()
                                            .min_w(px(46.))
                                            .flex()
                                            .justify_center()
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(text))
                                            .child(format!("{}%", mc.alert_threshold)),
                                    )
                                    .child(
                                        div()
                                            .id("rm-th-inc")
                                            .w(px(26.))
                                            .h(px(26.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .rounded(px(6.))
                                            .bg(rgb(raised))
                                            .border_1()
                                            .border_color(rgba(border))
                                            .text_size(px(13.))
                                            .text_color(rgb(text))
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.rocamonitor_cfg.alert_threshold =
                                                    this.rocamonitor_cfg.alert_threshold.saturating_add(1).min(99);
                                                this.save_rocamonitor();
                                                this.status = Some("Ajustes de RocaMonitor guardados".to_owned());
                                                cx.notify();
                                            }))
                                            .child("+"),
                                    ),
                            ),
                    ),
            )
    }

    fn render_rocapin_options(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let rc = &self.rocapin_cfg;
        let accent = p.accent;
        let accent_soft = p.accent_soft;
        let accent_text = p.accent_text;
        let raised = p.raised;
        let border = p.border;
        let text = p.text;
        let subtle = p.subtle;

        let toggle_row = |id: &'static str, label: &'static str, on: bool, on_click: Box<dyn Fn(&mut SettingsView)>| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_between()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    on_click(this);
                    this.save_rocapin();
                    this.status = Some("Ajustes de RocaPin guardados".to_owned());
                    cx.notify();
                }))
                .child(div().text_size(px(12.)).text_color(rgb(text)).child(label))
                .child(Self::switch_el(on, p))
        };

        let stepper_row = |dec_id: &'static str,
                           inc_id: &'static str,
                           label: &'static str,
                           val_text: String,
                           on_dec: Box<dyn Fn(&mut SettingsView)>,
                           on_inc: Box<dyn Fn(&mut SettingsView)>| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(12.)).text_color(rgb(text)).child(label))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .id(dec_id)
                                .w(px(24.))
                                .h(px(24.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(6.))
                                .bg(rgb(raised))
                                .border_1()
                                .border_color(rgba(border))
                                .text_size(px(13.))
                                .text_color(rgb(text))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    on_dec(this);
                                    this.save_rocapin();
                                    cx.notify();
                                }))
                                .child("−"),
                        )
                        .child(
                            div()
                                .min_w(px(54.))
                                .flex()
                                .justify_center()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(text))
                                .child(val_text),
                        )
                        .child(
                            div()
                                .id(inc_id)
                                .w(px(24.))
                                .h(px(24.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(6.))
                                .bg(rgb(raised))
                                .border_1()
                                .border_color(rgba(border))
                                .text_size(px(13.))
                                .text_color(rgb(text))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    on_inc(this);
                                    this.save_rocapin();
                                    cx.notify();
                                }))
                                .child("+"),
                        ),
                )
        };

        let effects: &[(&'static str, &'static str)] = &[
            ("static", "Estático"),
            ("pulse", "Pulso"),
            ("gradient", "Degradado"),
            ("rainbow", "Arcoíris"),
            ("wave", "Ola"),
        ];
        let mut effect_row = div().flex().flex_wrap().gap(px(5.));
        for &(key, label) in effects {
            let active = rc.border_effect == key;
            effect_row = effect_row.child(
                div()
                    .id(SharedString::from(format!("rp-eff-{key}")))
                    .px(px(9.))
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .bg(if active { rgb(accent) } else { rgb(raised) })
                    .border_1()
                    .border_color(if active { rgb(accent).into() } else { rgba(border) })
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if active { rgb(accent_text) } else { rgb(subtle) })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.rocapin_cfg.border_effect = key.to_owned();
                        this.save_rocapin();
                        cx.notify();
                    }))
                    .child(label),
            );
        }

        let colors: &[(&'static str, u32)] = &[
            ("green", 0x10B981),
            ("blue", 0x38BDF8),
            ("red", 0xEF4444),
            ("purple", 0xA855F7),
            ("orange", 0xF59E0B),
            ("cyan", 0x06B6D4),
            ("pink", 0xEC4899),
            ("white", 0xFFFFFF),
        ];
        let mut color1_row = div().flex().flex_wrap().gap(px(6.));
        for &(name, hex) in colors {
            let active = rc.border_color.eq_ignore_ascii_case(name);
            color1_row = color1_row.child(
                div()
                    .id(SharedString::from(format!("rp-c1-{name}")))
                    .w(px(22.))
                    .h(px(22.))
                    .rounded_full()
                    .bg(rgb(hex))
                    .border_2()
                    .border_color(if active { rgb(text).into() } else { rgba(0xffffff22) })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.rocapin_cfg.border_color = name.to_owned();
                        this.save_rocapin();
                        cx.notify();
                    })),
            );
        }

        let mut color2_row = div().flex().flex_wrap().gap(px(6.));
        for &(name, hex) in colors {
            let active = rc.border_color_2.eq_ignore_ascii_case(name);
            color2_row = color2_row.child(
                div()
                    .id(SharedString::from(format!("rp-c2-{name}")))
                    .w(px(22.))
                    .h(px(22.))
                    .rounded_full()
                    .bg(rgb(hex))
                    .border_2()
                    .border_color(if active { rgb(text).into() } else { rgba(0xffffff22) })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.rocapin_cfg.border_color_2 = name.to_owned();
                        this.save_rocapin();
                        cx.notify();
                    })),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(11.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(accent))
                            .child("AJUSTES DE ROCAPIN"),
                    )
                    .child(
                        div()
                            .px(px(7.))
                            .py(px(1.))
                            .rounded_full()
                            .bg(rgba(accent_soft))
                            .text_size(px(9.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(accent))
                            .child("Integrado en vivo"),
                    ),
            )
            .child(toggle_row(
                "rp-auto-min",
                "Auto-restaurar si se minimiza",
                rc.auto_restore_minimized,
                Box::new(|t| t.rocapin_cfg.auto_restore_minimized = !t.rocapin_cfg.auto_restore_minimized),
            ))
            .child(toggle_row(
                "rp-auto-top",
                "Reaplicar Always on Top si lo pierde",
                rc.auto_reapply_topmost,
                Box::new(|t| t.rocapin_cfg.auto_reapply_topmost = !t.rocapin_cfg.auto_reapply_topmost),
            ))
            .child(toggle_row(
                "rp-border",
                "Mostrar borde en ventanas fijadas",
                rc.show_border,
                Box::new(|t| t.rocapin_cfg.show_border = !t.rocapin_cfg.show_border),
            ))
            .child(toggle_row(
                "rp-sound",
                "Sonido al fijar / desfijar",
                rc.sound_enabled,
                Box::new(|t| t.rocapin_cfg.sound_enabled = !t.rocapin_cfg.sound_enabled),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(div().text_size(px(12.)).text_color(rgb(text)).child("Efecto del borde"))
                    .child(effect_row),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(div().text_size(px(12.)).text_color(rgb(text)).child("Color del borde"))
                    .child(color1_row),
            )
            .when(rc.border_effect == "gradient" || rc.border_effect == "wave", |col| {
                col.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .child(div().text_size(px(12.)).text_color(rgb(text)).child("Segundo color"))
                        .child(color2_row),
                )
            })
            .child(stepper_row(
                "rp-thick-dec",
                "rp-thick-inc",
                "Grosor del borde",
                format!("{} px", rc.border_thickness),
                Box::new(|t| t.rocapin_cfg.border_thickness = (t.rocapin_cfg.border_thickness - 1).max(1)),
                Box::new(|t| t.rocapin_cfg.border_thickness = (t.rocapin_cfg.border_thickness + 1).min(8)),
            ))
            .child(stepper_row(
                "rp-opac-dec",
                "rp-opac-inc",
                "Opacidad semitransparente",
                format!("{}%", (rc.default_opacity as f32 / 255.0 * 100.0).round() as i32),
                Box::new(|t| t.rocapin_cfg.default_opacity = t.rocapin_cfg.default_opacity.saturating_sub(15).max(60)),
                Box::new(|t| t.rocapin_cfg.default_opacity = t.rocapin_cfg.default_opacity.saturating_add(15).min(255)),
            ))
            .child(stepper_row(
                "rp-int-dec",
                "rp-int-inc",
                "Intervalo de vigilancia",
                format!("{} ms", rc.watch_interval_ms),
                Box::new(|t| t.rocapin_cfg.watch_interval_ms = t.rocapin_cfg.watch_interval_ms.saturating_sub(16).max(16)),
                Box::new(|t| t.rocapin_cfg.watch_interval_ms = (t.rocapin_cfg.watch_interval_ms + 16).min(500)),
            ))
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(self.cfg.theme);
        let cats = self.categories();
        let active_count = self.modules.iter().filter(|m| self.cfg.is_enabled(m.meta().id)).count();
        let total_count = self.modules.len();
        let startup_on = self.startup_on;

        let mut sidebar = div()
            .w(px(220.))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .justify_between()
            .p(px(14.))
            .bg(rgb(p.sidebar))
            .border_r_1()
            .border_color(rgba(p.border));

        let mut nav = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .px(px(6.))
                    .pb(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(28.))
                                    .h(px(28.))
                                    .rounded(px(7.))
                                    .bg(rgb(0x13261c))
                                    .border_1()
                                    .border_color(rgba(p.accent_soft))
                                    .child(svg().path("rocatoy-logo-ui.svg").flex_none().size(px(20.)).text_color(rgb(p.accent))),
                            )
                            .child(div().text_size(px(18.)).font_weight(FontWeight::BOLD).text_color(rgb(p.text)).child("RocaToys")),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(p.subtle))
                            .child(format!("{active_count}/{total_count} módulos activos")),
                    ),
            );

        let all_active = self.selected_category.is_none();
        nav = nav.child(
            div()
                .id("cat-all")
                .px(px(10.))
                .py(px(7.))
                .rounded(px(8.))
                .cursor_pointer()
                .bg(if all_active { rgba(p.accent_soft) } else { rgba(0x00000000) })
                .text_color(rgb(if all_active { p.accent } else { p.subtle }))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.selected_category = None;
                    cx.notify();
                }))
                .child("Todos los módulos"),
        );

        for cat in cats {
            let active = self.selected_category == Some(cat);
            nav = nav.child(
                div()
                    .id(SharedString::from(format!("cat-{cat}")))
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .bg(if active { rgba(p.accent_soft) } else { rgba(0x00000000) })
                    .text_color(rgb(if active { p.accent } else { p.subtle }))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_category = Some(cat);
                        cx.notify();
                    }))
                    .child(cat),
            );
        }

        let bottom = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .pt(px(12.))
            .border_t_1()
            .border_color(rgba(p.border))
            .child(
                div()
                    .id("startup-toggle")
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        let next = !this.startup_on;
                        let _ = startup::set_enabled(next);
                        this.startup_on = next;
                        this.cfg.start_with_windows = next;
                        this.save_and_reload();
                        this.status = Some(if next { "Inicio con Windows activado" } else { "Inicio con Windows desactivado" }.to_owned());
                        cx.notify();
                    }))
                    .child(div().text_size(px(12.)).text_color(rgb(p.text)).child("Iniciar con Windows"))
                    .child(Self::switch_el(startup_on, &p)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(12.)).text_color(rgb(p.subtle)).child("Tema"))
                    .child(
                        div()
                            .flex()
                            .gap(px(3.))
                            .p(px(2.))
                            .rounded(px(7.))
                            .bg(rgb(p.raised))
                            .child(
                                div()
                                    .id("theme-rocartes")
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(5.))
                                    .text_size(px(11.))
                                    .cursor_pointer()
                                    .bg(if self.cfg.theme == ThemeMode::Rocartes { rgba(p.accent_soft) } else { rgba(0x00000000) })
                                    .text_color(rgb(if self.cfg.theme == ThemeMode::Rocartes { p.accent } else { p.subtle }))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cfg.theme = ThemeMode::Rocartes;
                                        this.save_and_reload();
                                        cx.notify();
                                    }))
                                    .child("Verde"),
                            )
                            .child(
                                div()
                                    .id("theme-classic")
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(5.))
                                    .text_size(px(11.))
                                    .cursor_pointer()
                                    .bg(if self.cfg.theme == ThemeMode::Classic { rgba(p.accent_soft) } else { rgba(0x00000000) })
                                    .text_color(rgb(if self.cfg.theme == ThemeMode::Classic { p.accent } else { p.subtle }))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cfg.theme = ThemeMode::Classic;
                                        this.save_and_reload();
                                        cx.notify();
                                    }))
                                    .child("Clásico"),
                            ),
                    ),
            )
            .child(
                div()
                    .id("open-config")
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(7.))
                    .bg(rgb(p.raised))
                    .border_1()
                    .border_color(rgba(p.border))
                    .text_size(px(11.5))
                    .text_color(rgb(p.subtle))
                    .cursor_pointer()
                    .on_click(|_, _, _| {
                        let path = RocaConfig::config_path();
                        let _ = std::process::Command::new("notepad").arg(path).spawn();
                    })
                    .child("Abrir config.json"),
            );

        sidebar = sidebar.child(nav).child(bottom);

        let mut list = div()
            .id("modules-list")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(18.))
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text))
                            .child(self.selected_category.unwrap_or("Todos los módulos")),
                    )
                    .when_some(self.status.clone(), |row, msg| {
                        row.child(div().text_size(px(11.5)).text_color(rgb(p.accent)).child(msg))
                    }),
            );

        let mut cards = div().w_full().min_w_0().flex().flex_col().gap(px(10.));
        for idx in 0..self.modules.len() {
            let meta = self.modules[idx].meta();
            if let Some(sel) = self.selected_category
                && meta.category != sel
            {
                continue;
            }
            cards = cards.child(self.render_module_card(idx, &p, cx));
        }
        list = list.child(cards).child(self.render_shortcut_summary(&p));

        let modal_id = self.info_modal.clone();
        let config_modal_id = self.config_modal.clone();
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .relative()
            .size_full()
            .flex()
            .bg(rgb(p.bg))
            .text_color(rgb(p.text))
            .child(sidebar)
            .child(list)
            .when_some(modal_id, |root, id| {
                root.child(self.render_info_modal(&id, &p, cx))
            })
            .when_some(config_modal_id, |root, id| {
                root.child(self.render_config_modal(&id, &p, cx))
            })
    }
}

pub fn run() {
    gpui::Application::new().with_assets(LogoAssets).run(|cx: &mut App| {
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(980.), px(700.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(820.), px(560.))),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("RocaToys — Ajustes".into()),
                ..Default::default()
            }),
            is_resizable: true,
            ..Default::default()
        };

        let _ = cx.open_window(options, |_window, cx| {
            let modules = register_all();
            let mut cfg = RocaConfig::load();
            if cfg.sync_with_registry(&modules) {
                let _ = cfg.save();
            }
            cx.new(|cx| SettingsView {
                modules,
                cfg,
                selected_category: None,
                recording: None,
                focus: cx.focus_handle(),
                status: None,
                startup_on: startup::is_enabled(),
                info_modal: None,
                config_modal: None,
                rocapin_cfg: rocapin::Config::load_or_create(),
                rocamonitor_cfg: roca_monitor::config::AppConfig::load(),
            })
        });
        cx.activate(true);
    });
}
