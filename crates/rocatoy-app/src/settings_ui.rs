use crate::tray;
use gpui::prelude::*;
use gpui::{
    App, AssetSource, Bounds, Context, FocusHandle, FontWeight, KeyDownEvent, SharedString,
    Window, WindowBounds, WindowOptions, div, px, rgb, rgba, size, svg,
};
use std::borrow::Cow;

struct LogoAssets;

impl AssetSource for LogoAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok((path == "rocatoy-logo-ui.svg").then(|| {
            Cow::Borrowed(include_bytes!("../../../assets/rocatoy-logo-ui.svg").as_slice())
        }))
    }

    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(vec!["rocatoy-logo-ui.svg".into()])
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
}

impl SettingsView {
    fn save_and_reload(&mut self) {
        let _ = self.cfg.save();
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
        let Some((mod_id, hk_id)) = self.recording.clone() else {
            return;
        };
        let stroke = &event.keystroke;
        let key = stroke.key.to_ascii_lowercase();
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

    fn render_module_card(&self, idx: usize, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let m = &self.modules[idx];
        let meta = m.meta();
        let mod_id = meta.id.to_owned();
        let mcfg = self.cfg.modules.get(meta.id).cloned().unwrap_or_default();
        let enabled = mcfg.enabled;
        let mod_id_toggle = mod_id.clone();
        let mod_id_run = mod_id.clone();
        let accent = p.accent;
        let accent_soft = p.accent_soft;
        let border = p.border;
        let raised = p.raised;
        let subtle = p.subtle;
        let quiet = p.quiet;
        let text = p.text;
        let accent_text = p.accent_text;

        let mut card = div()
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
                                    .child(div().w(px(7.)).h(px(7.)).rounded_full().bg(rgb(if enabled { accent } else { quiet })))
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
                                    ),
                            )
                            .child(div().text_size(px(12.)).text_color(rgb(subtle)).child(meta.description)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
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
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(self.cfg.theme);
        let cats = self.categories();
        let active_count = self.modules.iter().filter(|m| self.cfg.is_enabled(m.meta().id)).count();
        let total_count = self.modules.len();
        let startup_on = startup::is_enabled();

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
                        let next = !startup::is_enabled();
                        let _ = startup::set_enabled(next);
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

        let mut cards = div().flex().flex_col().gap(px(10.));
        for idx in 0..self.modules.len() {
            let meta = self.modules[idx].meta();
            if let Some(sel) = self.selected_category
                && meta.category != sel
            {
                continue;
            }
            cards = cards.child(self.render_module_card(idx, &p, cx));
        }
        list = list.child(cards);

        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .size_full()
            .flex()
            .bg(rgb(p.bg))
            .text_color(rgb(p.text))
            .child(sidebar)
            .child(list)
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

        let bounds = Bounds::centered(None, size(px(860.), px(640.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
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
            })
        });
        cx.activate(true);
    });
}
