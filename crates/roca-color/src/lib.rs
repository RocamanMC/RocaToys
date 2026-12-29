pub mod color;
pub mod picker;

use color::{Rgb, copy_to_clipboard, load_history, parse_hex, push_history};
use gpui::prelude::*;
use gpui::{
    App, Application, Bounds, Context, FontWeight, Window, WindowBounds, WindowOptions, div, px,
    rgb, rgba, size,
};

const BG: u32 = 0x121210;
const CARD: u32 = 0x1c1c18;
const RAISED: u32 = 0x262621;
const BORDER: u32 = 0xffffff18;
const TEXT: u32 = 0xf2f7f3;
const SUBTLE: u32 = 0x9da9a1;
const ACCENT: u32 = 0x1cf58b;
const ACCENT_TEXT: u32 = 0x0b1911;

struct ColorCardView {
    current: Rgb,
    history: Vec<Rgb>,
    copied_msg: Option<String>,
    embedded: bool,
}

impl ColorCardView {
    fn new(current: Rgb, history: Vec<Rgb>, initial_msg: Option<String>, embedded: bool) -> Self {
        Self {
            current,
            history,
            copied_msg: initial_msg,
            embedded,
        }
    }

    fn copy(&mut self, label: &str, value: String) {
        if copy_to_clipboard(&value).is_ok() {
            self.copied_msg = Some(format!("Copiado {label}: {value}"));
        }
    }
}

impl Render for ColorCardView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = self.current;
        let hex = c.to_hex();
        let rgb_s = c.to_rgb_string();
        let hsl_s = c.to_hsl_string();
        let tw = c.nearest_tailwind().to_owned();
        let on_swatch = if c.is_light() { 0x111111 } else { 0xffffff };

        let format_row = |id: &'static str, label: &'static str, value: String| {
            let val_clone = value.clone();
            div()
                .id(id)
                .px(px(12.0))
                .py(px(9.0))
                .rounded(px(8.0))
                .bg(rgb(CARD))
                .border_1()
                .border_color(rgba(BORDER))
                .flex()
                .items_center()
                .justify_between()
                .cursor_pointer()
                .hover(|s| s.bg(rgb(RAISED)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.copy(label, val_clone.clone());
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .w(px(64.0))
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(SUBTLE))
                                .child(label),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(TEXT))
                                .child(value),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(rgb(ACCENT))
                        .child("Copiar"),
                )
        };

        let mut hist_row = div().flex().flex_wrap().gap(px(6.0));
        for (idx, hc) in self.history.iter().copied().enumerate() {
            let active = hc == c;
            hist_row = hist_row.child(
                div()
                    .id(("hist", idx))
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded(px(6.0))
                    .bg(rgb(hc.to_u32()))
                    .border_1()
                    .border_color(if active {
                        rgb(ACCENT).into()
                    } else {
                        rgba(0xffffff38)
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.current = hc;
                        this.copy("HEX", hc.to_hex());
                        cx.notify();
                    })),
            );
        }

        div()
            .size_full()
            .bg(rgb(BG))
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT))
                            .child("Color Picker"),
                    )
                    .child(
                        div()
                            .id("btn-pick-again")
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(rgb(ACCENT))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(ACCENT_TEXT))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, _| {
                                if let Ok(exe) = std::env::current_exe() {
                                    let mut cmd = std::process::Command::new(exe);
                                    if this.embedded {
                                        cmd.arg("--color");
                                    }
                                    let _ = cmd.spawn();
                                    std::process::exit(0);
                                }
                            }))
                            .child("Coger otro"),
                    ),
            )
            .child(
                div()
                    .h(px(76.0))
                    .rounded(px(10.0))
                    .bg(rgb(c.to_u32()))
                    .border_1()
                    .border_color(rgba(0xffffff38))
                    .flex()
                    .items_end()
                    .justify_between()
                    .p(px(12.0))
                    .child(
                        div()
                            .text_size(px(20.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(on_swatch))
                            .child(hex.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(on_swatch))
                            .child(format!("~{tw}")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(format_row("copy-hex", "HEX", hex))
                    .child(format_row("copy-rgb", "RGB", rgb_s))
                    .child(format_row("copy-hsl", "HSL", hsl_s))
                    .child(format_row("copy-tw", "Tailwind", tw)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(SUBTLE))
                            .child("Historial reciente"),
                    )
                    .child(hist_row),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(rgb(ACCENT))
                    .child(self.copied_msg.clone().unwrap_or_default()),
            )
    }
}

pub fn run(args: &[String], embedded: bool) {
    if let Some(pos) = args.iter().position(|a| a == "--format") {
        if let Some(raw) = args.get(pos + 1) {
            if let Some(c) = parse_hex(raw) {
                println!("HEX={}", c.to_hex());
                println!("RGB={}", c.to_rgb_string());
                println!("HSL={}", c.to_hsl_string());
                println!("TW={}", c.nearest_tailwind());
                return;
            }
        }
        std::process::exit(1);
    }

    let (current, history, msg) = if args.iter().any(|a| a == "--history") {
        let hist = load_history();
        let cur = hist.first().copied().unwrap_or(Rgb { r: 28, g: 245, b: 139 });
        (cur, hist, None)
    } else {
        match picker::pick_screen_color() {
            Some(c) => {
                let hex = c.to_hex();
                let _ = copy_to_clipboard(&hex);
                let hist = push_history(c);
                (c, hist, Some(format!("Copiado HEX: {hex}")))
            }
            None => return,
        }
    };

    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(380.0), px(440.0)), cx);
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("Color Picker — RocaToys".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let hist_clone = history.clone();
        let msg_clone = msg.clone();
        cx.open_window(opts, move |_, cx| {
            cx.new(|_| ColorCardView::new(current, hist_clone, msg_clone, embedded))
        })
        .expect("open color card");
        cx.activate(true);
    });
}
