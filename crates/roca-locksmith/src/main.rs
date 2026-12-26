#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod locksmith;

use gpui::prelude::*;
use gpui::{
    App, Application, Bounds, Context, FontWeight, Window, WindowBounds, WindowOptions, div, px,
    rgb, rgba, size,
};
use locksmith::{LockingProcess, find_locking_processes, kill_process};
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
const DANGER_SOFT: u32 = 0xf8717122;

struct LocksmithView {
    target: Option<PathBuf>,
    processes: Vec<LockingProcess>,
    status: String,
    error: Option<String>,
}

impl LocksmithView {
    fn new(target: Option<PathBuf>) -> Self {
        let mut view = Self {
            target,
            processes: Vec::new(),
            status: "Selecciona un archivo o carpeta para revisar.".to_owned(),
            error: None,
        };
        view.refresh();
        view
    }

    fn refresh(&mut self) {
        self.error = None;
        let Some(ref path) = self.target else {
            self.processes.clear();
            self.status = "Haz clic derecho en un archivo → «¿Qué bloquea esto?» o usa Abrir archivo.".to_owned();
            return;
        };
        match find_locking_processes(path) {
            Ok(list) => {
                if list.is_empty() {
                    self.status = "Libre: ningún programa está bloqueando esta ruta.".to_owned();
                } else {
                    self.status = format!(
                        "{} proceso(s) bloqueando esta ruta.",
                        list.len()
                    );
                }
                self.processes = list;
            }
            Err(e) => {
                self.processes.clear();
                self.error = Some(e);
            }
        }
    }

    fn pick_file(&mut self) {
        if let Some(p) = open_file_dialog() {
            self.target = Some(p);
            self.refresh();
        }
    }
}

impl Render for LocksmithView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let path_text = self
            .target
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Ninguna ruta seleccionada".to_owned());

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .pb(px(12.0))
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
                            .child("¿Qué bloquea esto?"),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgb(SUBTLE))
                            .child("Desbloqueador de archivos y carpetas · RocaToys"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("btn-pick")
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(rgb(RAISED))
                            .border_1()
                            .border_color(rgba(BORDER))
                            .text_size(px(12.0))
                            .text_color(rgb(TEXT))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0x32322c)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pick_file();
                                cx.notify();
                            }))
                            .child("Abrir archivo"),
                    )
                    .child(
                        div()
                            .id("btn-refresh")
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(rgb(ACCENT))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(ACCENT_TEXT))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh();
                                cx.notify();
                            }))
                            .child("Refrescar"),
                    ),
            );

        let target_box = div()
            .p(px(10.0))
            .rounded(px(8.0))
            .bg(rgb(CARD))
            .border_1()
            .border_color(rgba(BORDER))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(rgb(SUBTLE))
                    .child("Ruta inspeccionada"),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(rgb(TEXT))
                    .child(path_text),
            );

        let status_color = if self.error.is_some() {
            DANGER
        } else if self.processes.is_empty() {
            ACCENT
        } else {
            TEXT
        };
        let status_msg = self.error.clone().unwrap_or_else(|| self.status.clone());

        let mut list = div()
            .id("proc-list")
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .overflow_y_scroll();

        if self.processes.is_empty() {
            list = list.child(
                div()
                    .p(px(20.0))
                    .rounded(px(8.0))
                    .bg(rgb(CARD))
                    .border_1()
                    .border_color(rgba(BORDER))
                    .text_size(px(13.0))
                    .text_color(rgb(SUBTLE))
                    .child(if self.error.is_some() {
                        "No se pudo completar el análisis."
                    } else {
                        "Todo despejado. No hay procesos manteniendo abierto este elemento."
                    }),
            );
        } else {
            for proc in self.processes.clone() {
                let pid = proc.pid;
                let row = div()
                    .p(px(12.0))
                    .rounded(px(8.0))
                    .bg(rgb(CARD))
                    .border_1()
                    .border_color(rgba(BORDER))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(13.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT))
                                            .child(proc.name),
                                    )
                                    .child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(1.0))
                                            .rounded(px(4.0))
                                            .bg(rgb(RAISED))
                                            .text_size(px(10.5))
                                            .text_color(rgb(SUBTLE))
                                            .child(format!("PID {} · {}", proc.pid, proc.app_type)),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgb(SUBTLE))
                                    .child(proc.exe_path.unwrap_or_default()),
                            ),
                    )
                    .child(
                        div()
                            .id(("kill", pid as usize))
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(rgba(DANGER_SOFT))
                            .border_1()
                            .border_color(rgba(0xf8717144))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(DANGER))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(0xf8717138)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                match kill_process(pid) {
                                    Ok(()) => {
                                        std::thread::sleep(std::time::Duration::from_millis(200));
                                        this.refresh();
                                        this.status = format!("Proceso PID {pid} cerrado.");
                                    }
                                    Err(e) => {
                                        this.error = Some(e);
                                    }
                                }
                                cx.notify();
                            }))
                            .child("Cerrar"),
                    );
                list = list.child(row);
            }
        }

        div()
            .size_full()
            .bg(rgb(BG))
            .p(px(18.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(header)
            .child(target_box)
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(status_color))
                    .child(status_msg),
            )
            .child(list)
    }
}

fn open_file_dialog() -> Option<PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };
    unsafe {
        let mut buf = vec![0u16; 1024];
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
        if GetOpenFileNameW(&mut ofn) != 0 {
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            Some(PathBuf::from(String::from_utf16_lossy(&buf[..end])))
        } else {
            None
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--register-menu") {
        let _ = locksmith::register_context_menu();
        return;
    }
    if args.iter().any(|a| a == "--unregister-menu") {
        let _ = locksmith::unregister_context_menu();
        return;
    }
    if let Some(pos) = args.iter().position(|a| a == "--check") {
        if let Some(p) = args.get(pos + 1) {
            match find_locking_processes(&PathBuf::from(p)) {
                Ok(list) => {
                    for proc in list {
                        println!("{}|{}|{}", proc.pid, proc.name, proc.exe_path.unwrap_or_default());
                    }
                    std::process::exit(0);
                }
                Err(e) => {
                    eprintln!("ERROR: {e}");
                    std::process::exit(1);
                }
            }
        }
        return;
    }

    let target = args.into_iter().find(|a| !a.starts_with('-')).map(PathBuf::from);

    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(580.0), px(440.0)), cx);
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("¿Qué bloquea esto? — RocaToys".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let target_clone = target.clone();
        cx.open_window(opts, move |_, cx| cx.new(|_| LocksmithView::new(target_clone)))
            .expect("open locksmith window");
        cx.activate(true);
    });
}
