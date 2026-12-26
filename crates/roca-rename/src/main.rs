#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod rename;

use gpui::prelude::*;
use gpui::{
    App, Application, Bounds, Context, FocusHandle, FontWeight, KeyDownEvent, Window,
    WindowBounds, WindowOptions, div, px, rgb, rgba, size,
};
use rename::{
    CaseMode, RenameRule, SpaceMode, apply_rename, compute_preview, undo_rename,
};
use std::path::PathBuf;

const BG: u32 = 0x121210;
const CARD: u32 = 0x1c1c18;
const RAISED: u32 = 0x262621;
const BORDER: u32 = 0xffffff18;
const TEXT: u32 = 0xf2f7f3;
const SUBTLE: u32 = 0x9da9a1;
const ACCENT: u32 = 0x1cf58b;
const ACCENT_TEXT: u32 = 0x0b1911;
const DANGER: u32 = 0xf87171;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveField {
    Search,
    Replace,
    Prefix,
    Suffix,
    NumberBase,
}

struct RenameView {
    files: Vec<PathBuf>,
    rule: RenameRule,
    active_field: Option<ActiveField>,
    focus: FocusHandle,
    last_batch: Vec<(PathBuf, PathBuf)>,
    status: String,
    is_error: bool,
}

impl RenameView {
    fn new(files: Vec<PathBuf>, cx: &mut Context<Self>) -> Self {
        let status = if files.is_empty() {
            "Pulsa «Añadir archivos» para empezar.".to_owned()
        } else {
            format!("{} archivo(s) listos.", files.len())
        };
        Self {
            files,
            rule: RenameRule::default(),
            active_field: Some(ActiveField::Search),
            focus: cx.focus_handle(),
            last_batch: Vec::new(),
            status,
            is_error: false,
        }
    }

    fn field_mut(&mut self, field: ActiveField) -> &mut String {
        match field {
            ActiveField::Search => &mut self.rule.search,
            ActiveField::Replace => &mut self.rule.replace,
            ActiveField::Prefix => &mut self.rule.prefix,
            ActiveField::Suffix => &mut self.rule.suffix,
            ActiveField::NumberBase => &mut self.rule.number_base,
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.active_field else {
            return;
        };
        let ks = &event.keystroke;
        if ks.modifiers.control || ks.modifiers.alt {
            return;
        }
        let target = self.field_mut(field);
        match ks.key.as_str() {
            "backspace" => {
                target.pop();
                cx.stop_propagation();
                cx.notify();
            }
            "space" => {
                target.push(' ');
                cx.stop_propagation();
                cx.notify();
            }
            "escape" => {
                self.active_field = None;
                cx.stop_propagation();
                cx.notify();
            }
            _ => {
                if let Some(ch) = ks.key_char.as_ref() {
                    if !ch.chars().any(|c| c.is_control()) {
                        target.push_str(ch);
                        cx.stop_propagation();
                        cx.notify();
                    }
                }
            }
        }
    }
}

impl Render for RenameView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let preview = compute_preview(&self.files, &self.rule);
        let conflicts = preview.iter().filter(|p| p.conflict.is_some()).count();
        let changed = preview.iter().filter(|p| p.changed).count();

        let text_input = |id: &'static str, label: &'static str, field: ActiveField, val: String| {
            let active = self.active_field == Some(field);
            let display = if val.is_empty() {
                "—".to_owned()
            } else {
                val.clone()
            };
            let display_color = if val.is_empty() { SUBTLE } else { TEXT };
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .flex_1()
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(rgb(SUBTLE))
                        .child(label),
                )
                .child(
                    div()
                        .id(id)
                        .px(px(10.0))
                        .py(px(7.0))
                        .rounded(px(6.0))
                        .bg(rgb(RAISED))
                        .border_1()
                        .border_color(if active {
                            rgb(ACCENT).into()
                        } else {
                            rgba(BORDER)
                        })
                        .text_size(px(12.5))
                        .text_color(rgb(display_color))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.active_field = Some(field);
                            this.focus.focus(window);
                            cx.notify();
                        }))
                        .child(display),
                )
        };

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .pb(px(10.0))
            .border_b_1()
            .border_color(rgba(BORDER))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(18.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT))
                            .child("Renombrador en lote"),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(SUBTLE))
                            .child("Numerar, buscar y reemplazar con vista previa · RocaToys"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("btn-add")
                            .px(px(11.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(rgb(RAISED))
                            .border_1()
                            .border_color(rgba(BORDER))
                            .text_size(px(12.0))
                            .text_color(rgb(TEXT))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                let added = open_files_dialog();
                                if !added.is_empty() {
                                    for p in added {
                                        if !this.files.contains(&p) {
                                            this.files.push(p);
                                        }
                                    }
                                    this.is_error = false;
                                    this.status = format!("{} archivo(s) cargados.", this.files.len());
                                    cx.notify();
                                }
                            }))
                            .child("Añadir archivos"),
                    )
                    .child(
                        div()
                            .id("btn-clear")
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(rgb(RAISED))
                            .border_1()
                            .border_color(rgba(BORDER))
                            .text_size(px(12.0))
                            .text_color(rgb(SUBTLE))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.files.clear();
                                this.is_error = false;
                                this.status = "Lista vacía.".to_owned();
                                cx.notify();
                            }))
                            .child("Limpiar"),
                    ),
            );

        let controls = div()
            .p(px(12.0))
            .rounded(px(8.0))
            .bg(rgb(CARD))
            .border_1()
            .border_color(rgba(BORDER))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(text_input("in-search", "Buscar", ActiveField::Search, self.rule.search.clone()))
                    .child(text_input("in-replace", "Reemplazar por", ActiveField::Replace, self.rule.replace.clone()))
                    .child(text_input("in-prefix", "Prefijo", ActiveField::Prefix, self.rule.prefix.clone()))
                    .child(text_input("in-suffix", "Sufijo", ActiveField::Suffix, self.rule.suffix.clone())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .id("toggle-num")
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(if self.rule.number_enabled {
                                rgb(ACCENT)
                            } else {
                                rgb(RAISED)
                            })
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if self.rule.number_enabled {
                                rgb(ACCENT_TEXT)
                            } else {
                                rgb(TEXT)
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.rule.number_enabled = !this.rule.number_enabled;
                                cx.notify();
                            }))
                            .child(if self.rule.number_enabled { "Numerar: ON" } else { "Numerar: OFF" }),
                    )
                    .child(text_input(
                        "in-num-base",
                        "Base de numeración",
                        ActiveField::NumberBase,
                        self.rule.number_base.clone(),
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(div().text_size(px(11.0)).text_color(rgb(SUBTLE)).child("Inicio:"))
                            .child(
                                div()
                                    .id("num-dec")
                                    .px(px(7.0))
                                    .py(px(3.0))
                                    .rounded(px(4.0))
                                    .bg(rgb(RAISED))
                                    .text_color(rgb(TEXT))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.rule.number_start = this.rule.number_start.saturating_sub(1);
                                        cx.notify();
                                    }))
                                    .child("-"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(TEXT))
                                    .child(self.rule.number_start.to_string()),
                            )
                            .child(
                                div()
                                    .id("num-inc")
                                    .px(px(7.0))
                                    .py(px(3.0))
                                    .rounded(px(4.0))
                                    .bg(rgb(RAISED))
                                    .text_color(rgb(TEXT))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.rule.number_start += 1;
                                        cx.notify();
                                    }))
                                    .child("+"),
                            ),
                    )
                    .child(
                        div()
                            .id("case-cycle")
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(rgb(RAISED))
                            .text_size(px(11.5))
                            .text_color(rgb(TEXT))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.rule.case_mode = match this.rule.case_mode {
                                    CaseMode::Keep => CaseMode::Lower,
                                    CaseMode::Lower => CaseMode::Upper,
                                    CaseMode::Upper => CaseMode::Keep,
                                };
                                cx.notify();
                            }))
                            .child(match self.rule.case_mode {
                                CaseMode::Keep => "Aa: igual",
                                CaseMode::Lower => "aa: minús",
                                CaseMode::Upper => "AA: MAYÚS",
                            }),
                    )
                    .child(
                        div()
                            .id("space-cycle")
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(rgb(RAISED))
                            .text_size(px(11.5))
                            .text_color(rgb(TEXT))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.rule.space_mode = match this.rule.space_mode {
                                    SpaceMode::Keep => SpaceMode::Underscore,
                                    SpaceMode::Underscore => SpaceMode::Dash,
                                    SpaceMode::Dash => SpaceMode::Keep,
                                };
                                cx.notify();
                            }))
                            .child(match self.rule.space_mode {
                                SpaceMode::Keep => "Espacios: igual",
                                SpaceMode::Underscore => "Espacios → _",
                                SpaceMode::Dash => "Espacios → -",
                            }),
                    ),
            );

        let mut table = div()
            .id("preview-list")
            .flex_1()
            .rounded(px(8.0))
            .bg(rgb(CARD))
            .border_1()
            .border_color(rgba(BORDER))
            .p(px(10.0))
            .flex()
            .flex_col()
            .gap(px(5.0))
            .overflow_y_scroll();

        if preview.is_empty() {
            table = table.child(
                div()
                    .p(px(16.0))
                    .text_size(px(12.5))
                    .text_color(rgb(SUBTLE))
                    .child("Sin archivos todavía. Usa «Añadir archivos» o clic derecho → «Renombrar en lote»."),
            );
        } else {
            for item in &preview {
                let new_color = if item.conflict.is_some() {
                    DANGER
                } else if item.changed {
                    ACCENT
                } else {
                    SUBTLE
                };
                table = table.child(
                    div()
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(5.0))
                        .bg(rgb(RAISED))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(12.0))
                                .text_color(rgb(SUBTLE))
                                .child(item.old_name.clone()),
                        )
                        .child(div().text_size(px(12.0)).text_color(rgb(SUBTLE)).child("→"))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(12.0))
                                .font_weight(if item.changed { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                .text_color(rgb(new_color))
                                .child(if let Some(ref c) = item.conflict {
                                    format!("{} ({c})", item.new_name)
                                } else {
                                    item.new_name.clone()
                                }),
                        ),
                );
            }
        }

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(rgb(if self.is_error || conflicts > 0 { DANGER } else { SUBTLE }))
                    .child(if conflicts > 0 {
                        format!("{conflicts} conflicto(s) detectado(s).")
                    } else {
                        self.status.clone()
                    }),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("btn-undo")
                            .px(px(12.0))
                            .py(px(7.0))
                            .rounded(px(6.0))
                            .bg(rgb(RAISED))
                            .border_1()
                            .border_color(rgba(BORDER))
                            .text_size(px(12.0))
                            .text_color(if self.last_batch.is_empty() { rgb(SUBTLE) } else { rgb(TEXT) })
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                match undo_rename(&this.last_batch) {
                                    Ok(n) => {
                                        this.files = this.last_batch.iter().map(|(o, _)| o.clone()).collect();
                                        this.last_batch.clear();
                                        this.is_error = false;
                                        this.status = format!("Deshechos {n} archivo(s).");
                                    }
                                    Err(e) => {
                                        this.is_error = true;
                                        this.status = e;
                                    }
                                }
                                cx.notify();
                            }))
                            .child("Deshacer"),
                    )
                    .child(
                        div()
                            .id("btn-apply")
                            .px(px(14.0))
                            .py(px(7.0))
                            .rounded(px(6.0))
                            .bg(if conflicts > 0 || changed == 0 {
                                rgb(RAISED)
                            } else {
                                rgb(ACCENT)
                            })
                            .text_size(px(12.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(if conflicts > 0 || changed == 0 {
                                rgb(SUBTLE)
                            } else {
                                rgb(ACCENT_TEXT)
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                let prev = compute_preview(&this.files, &this.rule);
                                match apply_rename(&prev) {
                                    Ok(hist) => {
                                        let n = hist.len();
                                        this.files = prev.into_iter().map(|p| p.new_path).collect();
                                        this.last_batch = hist;
                                        this.is_error = false;
                                        this.status = format!("Renombrados {n} archivo(s).");
                                    }
                                    Err(e) => {
                                        this.is_error = true;
                                        this.status = e;
                                    }
                                }
                                cx.notify();
                            }))
                            .child(format!("Renombrar ({changed})")),
                    ),
            );

        div()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .bg(rgb(BG))
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(header)
            .child(controls)
            .child(table)
            .child(footer)
    }
}

fn open_files_dialog() -> Vec<PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_ALLOWMULTISELECT, OFN_EXPLORER, OFN_FILEMUSTEXIST, OPENFILENAMEW,
    };
    unsafe {
        let mut buf = vec![0u16; 32768];
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.Flags = OFN_ALLOWMULTISELECT | OFN_EXPLORER | OFN_FILEMUSTEXIST;
        if GetOpenFileNameW(&mut ofn) == 0 {
            return Vec::new();
        }
        let parts: Vec<String> = buf
            .split(|&c| c == 0)
            .take_while(|s| !s.is_empty())
            .map(String::from_utf16_lossy)
            .collect();
        if parts.is_empty() {
            Vec::new()
        } else if parts.len() == 1 {
            vec![PathBuf::from(&parts[0])]
        } else {
            let dir = PathBuf::from(&parts[0]);
            parts[1..].iter().map(|name| dir.join(name)).collect()
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--register-menu") {
        let _ = rename::register_context_menu();
        return;
    }
    if args.iter().any(|a| a == "--unregister-menu") {
        let _ = rename::unregister_context_menu();
        return;
    }

    let files: Vec<PathBuf> = args
        .into_iter()
        .filter(|a| !a.starts_with('-'))
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .collect();

    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(760.0), px(520.0)), cx);
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("Renombrador en lote — RocaToys".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let files_clone = files.clone();
        cx.open_window(opts, move |_, cx| {
            cx.new(|cx| RenameView::new(files_clone, cx))
        })
        .expect("open rename window");
        cx.activate(true);
    });
}
