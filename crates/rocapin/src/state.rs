use crate::border;
use crate::config::Config;
use crate::win32;
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct PinnedWindow {
    pub hwnd: isize,
    pub title: String,
    pub semi_transparent: bool,
    pub click_through: bool,
    pub border_hwnd: Option<isize>,
    pub manually_minimized: bool,
    pub saved_w: i32,
    pub saved_h: i32,
    pub saved_rect: Option<windows::Win32::Foundation::RECT>,
    pub last_restore_at: Option<Instant>,
}

pub struct AppState {
    pub config: Config,
    pub paused: bool,
    pub pinned: HashMap<isize, PinnedWindow>,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            paused: false,
            pinned: HashMap::new(),
        }
    }

    /// Alterna el estado Always on Top de la ventana activa.
    /// Devuelve `Some((hwnd, true))` si se fijó, `Some((hwnd, false))` si se desfijó.
    pub fn toggle_foreground(&mut self) -> Option<(isize, bool)> {
        let hwnd = win32::get_foreground_hwnd()?;
        let id = win32::hwnd_to_isize(hwnd);

        if self.pinned.contains_key(&id) {
            self.unpin_window(id);
            Some((id, false))
        } else {
            let title = win32::get_window_title(hwnd);
            win32::set_topmost(hwnd, true);
            let border_hwnd = border::create_border_overlay();
            if let Some(bh) = border_hwnd {
                border::update_border_overlay(bh, hwnd, self.config.show_border && !self.paused);
            }
            let saved_rect = win32::get_window_rect(hwnd);
            let (saved_w, saved_h) = saved_rect
                .map(|r| (r.right - r.left, r.bottom - r.top))
                .unwrap_or((0, 0));
            self.pinned.insert(
                id,
                PinnedWindow {
                    hwnd: id,
                    title,
                    semi_transparent: false,
                    click_through: false,
                    border_hwnd,
                    manually_minimized: false,
                    saved_w,
                    saved_h,
                    saved_rect,
                    last_restore_at: None,
                },
            );
            Some((id, true))
        }
    }

    pub fn unpin_window(&mut self, id: isize) {
        if let Some(win) = self.pinned.remove(&id) {
            if let Some(bh) = win.border_hwnd {
                border::destroy_border_overlay(bh);
            }
            let hwnd = win32::isize_to_hwnd(win.hwnd);
            if win32::is_valid_window(hwnd) {
                if win.click_through {
                    win32::set_click_through(hwnd, false);
                }
                if win.semi_transparent {
                    win32::set_opacity(hwnd, None);
                }
                win32::set_topmost(hwnd, false);
            }
        }
    }

    pub fn unpin_all(&mut self) {
        let ids: Vec<isize> = self.pinned.keys().copied().collect();
        for id in ids {
            self.unpin_window(id);
        }
    }

    pub fn toggle_semi_transparent(&mut self, id: isize) {
        let default_opacity = self.config.default_opacity;
        if let Some(win) = self.pinned.get_mut(&id) {
            win.semi_transparent = !win.semi_transparent;
            let hwnd = win32::isize_to_hwnd(id);
            if win32::is_valid_window(hwnd) {
                if win.semi_transparent {
                    win32::set_opacity(hwnd, Some(default_opacity));
                } else {
                    win32::set_opacity(hwnd, None);
                }
            }
        }
    }

    pub fn toggle_click_through(&mut self, id: isize) {
        if let Some(win) = self.pinned.get_mut(&id) {
            win.click_through = !win.click_through;
            let hwnd = win32::isize_to_hwnd(id);
            if win32::is_valid_window(hwnd) {
                win32::set_click_through(hwnd, win.click_through);
            }
        }
    }

    /// Vigila las ventanas fijadas: limpia las cerradas, restaura si se minimizaron y reaplica TOPMOST.
    pub fn watch_tick(&mut self) -> bool {
        if self.paused || self.pinned.is_empty() {
            return false;
        }

        let anim_frame = border::advance_animation();
        let mut to_remove = Vec::new();
        for (&id, win) in &mut self.pinned {
            let hwnd = win32::isize_to_hwnd(id);
            if !win32::is_valid_window(hwnd) {
                to_remove.push(id);
                continue;
            }

            // Actualizar título por si cambió (ej. llamada entrante)
            let current_title = win32::get_window_title(hwnd);
            if !current_title.is_empty() {
                win.title = current_title;
            }

            if self.config.auto_restore_minimized {
                if !win32::is_window_visible(hwnd) {
                    win32::show_no_activate(hwnd);
                }
                if win32::is_minimized(hwnd) {
                    win32::restore_no_activate(hwnd);
                } else if let (Some(orig), Some(cur)) = (win.saved_rect, win32::get_window_rect(hwnd)) {
                    let cur_w = cur.right - cur.left;
                    let cur_h = cur.bottom - cur.top;
                    let cooldown_ok = win
                        .last_restore_at
                        .map(|t| t.elapsed() >= Duration::from_millis(500))
                        .unwrap_or(true);
                    if cooldown_ok
                        && win.saved_w > 200
                        && win.saved_h > 200
                        && cur_w > 0
                        && cur_h > 0
                        && cur_w < (win.saved_w * 45 / 100)
                        && cur_h < (win.saved_h * 45 / 100)
                    {
                        win32::set_window_rect_topmost(hwnd, orig);
                        win.last_restore_at = Some(Instant::now());
                    }
                }
            }

            if self.config.auto_reapply_topmost && !win32::is_topmost(hwnd) {
                win32::set_topmost(hwnd, true);
            }

            if let Some(bh) = win.border_hwnd {
                let show = self.config.show_border && !self.paused && !win32::is_minimized(hwnd);
                border::update_border_overlay(bh, hwnd, show);
                if show && anim_frame {
                    border::invalidate_border(bh);
                }
            }
        }

        let changed = !to_remove.is_empty();
        for id in to_remove {
            if let Some(win) = self.pinned.remove(&id) {
                if let Some(bh) = win.border_hwnd {
                    border::destroy_border_overlay(bh);
                }
            }
        }
        changed
    }

    pub fn refresh_borders(&self) {
        for win in self.pinned.values() {
            if let Some(bh) = win.border_hwnd {
                let hwnd = win32::isize_to_hwnd(win.hwnd);
                let show = self.config.show_border
                    && !self.paused
                    && win32::is_valid_window(hwnd)
                    && !win32::is_minimized(hwnd);
                border::update_border_overlay(bh, hwnd, show);
                if show {
                    border::invalidate_border(bh);
                }
            }
        }
    }
}
