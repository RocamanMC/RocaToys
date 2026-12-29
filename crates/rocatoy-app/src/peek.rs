use rocatoy_core::{RocaConfig, ThemeMode};
use std::collections::{HashMap, VecDeque};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetClassNameW, GetForegroundWindow, PostMessageW, WM_CLOSE,
};
use wry::http::{Response, StatusCode, header};
use wry::WebViewBuilder;

const PEEK_TITLE: &str = "RocaToys — Peek";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_TEXT_BYTES: u64 = 256 * 1024;
const MAX_RANGE_CHUNK: u64 = 4 * 1024 * 1024;

#[derive(Clone, Copy)]
struct Palette {
    bg: &'static str,
    header: &'static str,
    card: &'static str,
    raised: &'static str,
    text: &'static str,
    subtle: &'static str,
    accent: &'static str,
    accent_text: &'static str,
    accent_soft: &'static str,
}

fn palette(theme: ThemeMode) -> Palette {
    match theme {
        ThemeMode::Rocartes => Palette {
            bg: "#121210",
            header: "#171714",
            card: "#1c1c18",
            raised: "#262621",
            text: "#f2f7f3",
            subtle: "#9da9a1",
            accent: "#1cf58b",
            accent_text: "#0b1911",
            accent_soft: "rgba(28, 245, 139, 0.14)",
        },
        ThemeMode::Classic => Palette {
            bg: "#141416",
            header: "#18181b",
            card: "#1e1e22",
            raised: "#2a2a30",
            text: "#fafafa",
            subtle: "#ababb4",
            accent: "#e07a95",
            accent_text: "#202023",
            accent_soft: "rgba(224, 122, 149, 0.16)",
        },
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn close_existing_peek() -> bool {
    let title = wide(PEEK_TITLE);
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
            return true;
        }
    }
    false
}

fn selected_explorer_path() -> Option<PathBuf> {
    let fg = unsafe { GetForegroundWindow() };
    let mut class_buf = [0u16; 128];
    let len = unsafe { GetClassNameW(fg, class_buf.as_mut_ptr(), class_buf.len() as i32) };
    let class_name = if len > 0 {
        String::from_utf16_lossy(&class_buf[..len as usize])
    } else {
        String::new()
    };

    if !matches!(class_name.as_str(), "CabinetWClass" | "ExploreWClass") {
        return None;
    }

    selected_explorer_path_com(fg as isize)
}

fn selected_explorer_path_com(target_hwnd: isize) -> Option<PathBuf> {
    use core::ffi::c_void;
    use windows_sys::Win32::Foundation::{S_FALSE, S_OK, SysFreeString, SysStringLen};
    use windows_sys::Win32::System::Com::{
        CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPPARAMS,
    };
    use windows_sys::Win32::System::Ole::DISPID_UNKNOWN;
    use windows_sys::Win32::System::Variant::{
        VARIANT, VT_BSTR, VT_DISPATCH, VT_I4, VT_I8, VariantClear,
    };
    use windows_sys::core::{GUID, HRESULT};

    const CLSID_SHELL_WINDOWS: GUID = GUID {
        data1: 0x9BA0_5972,
        data2: 0xF6A8,
        data3: 0x11CF,
        data4: [0xA4, 0x42, 0x00, 0xA0, 0xC9, 0x0A, 0x8F, 0x39],
    };
    const IID_IDISPATCH: GUID = GUID {
        data1: 0x0002_0400,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const LOCALE_USER_DEFAULT: u32 = 0x0400;

    #[repr(C)]
    struct IDispatchVtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_type_info_count: usize,
        get_type_info: usize,
        get_ids_of_names: unsafe extern "system" fn(
            *mut c_void,
            *const GUID,
            *const *const u16,
            u32,
            u32,
            *mut i32,
        ) -> HRESULT,
        invoke: unsafe extern "system" fn(
            *mut c_void,
            i32,
            *const GUID,
            u32,
            u16,
            *const DISPPARAMS,
            *mut VARIANT,
            *mut c_void,
            *mut u32,
        ) -> HRESULT,
    }

    struct DispPtr(*mut c_void);

    impl Drop for DispPtr {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let vtbl = *(self.0 as *const *const IDispatchVtbl);
                    ((*vtbl).release)(self.0);
                }
            }
        }
    }

    impl DispPtr {
        unsafe fn call(&self, name: &str, flags: u16, args: &mut [VARIANT]) -> Option<VariantGuard> {
            let vtbl = unsafe { *(self.0 as *const *const IDispatchVtbl) };
            let wname = wide(name);
            let names = [wname.as_ptr()];
            let mut dispid: i32 = DISPID_UNKNOWN;
            let hr = unsafe {
                ((*vtbl).get_ids_of_names)(
                    self.0,
                    &GUID {
                        data1: 0,
                        data2: 0,
                        data3: 0,
                        data4: [0; 8],
                    },
                    names.as_ptr(),
                    1,
                    LOCALE_USER_DEFAULT,
                    &mut dispid,
                )
            };
            if hr < 0 {
                return None;
            }
            let dp = DISPPARAMS {
                rgvarg: if args.is_empty() {
                    std::ptr::null_mut()
                } else {
                    args.as_mut_ptr()
                },
                rgdispidNamedArgs: std::ptr::null_mut(),
                cArgs: args.len() as u32,
                cNamedArgs: 0,
            };
            let mut res: VARIANT = unsafe { std::mem::zeroed() };
            let hr = unsafe {
                ((*vtbl).invoke)(
                    self.0,
                    dispid,
                    &GUID {
                        data1: 0,
                        data2: 0,
                        data3: 0,
                        data4: [0; 8],
                    },
                    LOCALE_USER_DEFAULT,
                    flags,
                    &dp,
                    &mut res,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if hr < 0 {
                return None;
            }
            Some(VariantGuard(res))
        }
    }

    struct VariantGuard(VARIANT);

    impl Drop for VariantGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = VariantClear(&mut self.0);
            }
        }
    }

    impl VariantGuard {
        fn as_i64(&self) -> Option<i64> {
            unsafe {
                let vt = self.0.Anonymous.Anonymous.vt;
                if vt == VT_I4 {
                    Some(self.0.Anonymous.Anonymous.Anonymous.lVal as i64)
                } else if vt == VT_I8 {
                    Some(self.0.Anonymous.Anonymous.Anonymous.llVal)
                } else {
                    None
                }
            }
        }

        fn take_dispatch(mut self) -> Option<DispPtr> {
            unsafe {
                if self.0.Anonymous.Anonymous.vt != VT_DISPATCH {
                    return None;
                }
                let p = self.0.Anonymous.Anonymous.Anonymous.pdispVal as *mut c_void;
                if p.is_null() {
                    return None;
                }
                self.0.Anonymous.Anonymous.vt = 0;
                self.0.Anonymous.Anonymous.Anonymous.pdispVal = std::ptr::null_mut();
                Some(DispPtr(p))
            }
        }

        fn as_string(&self) -> Option<String> {
            unsafe {
                if self.0.Anonymous.Anonymous.vt != VT_BSTR {
                    return None;
                }
                let bstr = self.0.Anonymous.Anonymous.Anonymous.bstrVal;
                if bstr.is_null() {
                    return None;
                }
                let len = SysStringLen(bstr) as usize;
                let slice = std::slice::from_raw_parts(bstr, len);
                let s = String::from_utf16_lossy(slice);
                // No liberar aquí: VariantClear en Drop libera bstrVal.
                let _ = SysFreeString;
                Some(s)
            }
        }
    }

    let make_i4 = |val: i32| -> VARIANT {
        let mut v: VARIANT = unsafe { std::mem::zeroed() };
        unsafe {
            v.Anonymous.Anonymous.vt = VT_I4;
            v.Anonymous.Anonymous.Anonymous.lVal = val;
        }
        v
    };

    struct ComUninitGuard;
    impl Drop for ComUninitGuard {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }

    unsafe {
        let hr_init = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let should_uninit = hr_init == S_OK || hr_init == S_FALSE;
        let _uninit = should_uninit.then_some(ComUninitGuard);

        let mut sw_raw: *mut c_void = std::ptr::null_mut();
        let hr = CoCreateInstance(
            &CLSID_SHELL_WINDOWS,
            std::ptr::null_mut(),
            CLSCTX_LOCAL_SERVER,
            &IID_IDISPATCH,
            &mut sw_raw,
        );
        if hr < 0 || sw_raw.is_null() {
            return None;
        }
        let sw = DispPtr(sw_raw);

        let count = sw.call("Count", DISPATCH_PROPERTYGET, &mut [])?.as_i64()?;
        for i in 0..count.min(64) {
            let mut idx_arg = [make_i4(i as i32)];
            let Some(win) = sw
                .call("Item", DISPATCH_METHOD, &mut idx_arg)
                .and_then(|v| v.take_dispatch())
            else {
                continue;
            };
            let Some(hwnd_val) = win.call("HWND", DISPATCH_PROPERTYGET, &mut []).and_then(|v| v.as_i64()) else {
                continue;
            };
            if hwnd_val as isize != target_hwnd {
                continue;
            }
            let doc = win
                .call("Document", DISPATCH_PROPERTYGET, &mut [])?
                .take_dispatch()?;
            let sel = doc
                .call("SelectedItems", DISPATCH_METHOD, &mut [])?
                .take_dispatch()?;
            let sel_count = sel.call("Count", DISPATCH_PROPERTYGET, &mut [])?.as_i64()?;
            if sel_count <= 0 {
                return None;
            }
            let mut zero = [make_i4(0)];
            let item0 = sel
                .call("Item", DISPATCH_METHOD, &mut zero)?
                .take_dispatch()?;
            let path_str = item0
                .call("Path", DISPATCH_PROPERTYGET, &mut [])?
                .as_string()?;
            let path = PathBuf::from(path_str);
            return path.exists().then_some(path);
        }
        None
    }
}

fn open_with_default(path: &Path) {
    let _ = Command::new("cmd")
        .args(["/C", "start", "", &path.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn mime_for_ext(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml",
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "pdf" => "application/pdf",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "flac" => "audio/flac",
        "m4a" | "aac" => "audio/mp4",
        "wma" => "audio/x-ms-wma",
        _ => "application/octet-stream",
    }
}

fn is_image_ext(ext: &str) -> bool {
    matches!(ext, "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" | "ico")
}
fn is_archive_ext(ext: &str) -> bool {
    matches!(ext, "zip" | "rar" | "7z" | "tar" | "cbz" | "cbr")
}
fn is_video_ext(ext: &str) -> bool {
    matches!(ext, "mp4" | "webm" | "mov" | "m4v" | "mkv" | "avi")
}
fn is_audio_ext(ext: &str) -> bool {
    matches!(ext, "mp3" | "wav" | "ogg" | "oga" | "opus" | "flac" | "m4a" | "aac" | "wma")
}
fn is_text_ext(ext: &str) -> bool {
    matches!(
        ext,
        "txt" | "rs" | "toml" | "json" | "js" | "mjs" | "cjs" | "ts" | "tsx" | "jsx" | "py"
            | "css" | "scss" | "yml" | "yaml" | "xml" | "csv" | "ini" | "cfg" | "conf" | "log"
            | "ps1" | "bat" | "cmd" | "sh" | "sql" | "c" | "cpp" | "h" | "hpp" | "java" | "kt"
            | "go" | "env" | "gitignore"
    )
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn seven_zip_path() -> Option<&'static str> {
    let p = r"C:\Program Files\7-Zip\7z.exe";
    if Path::new(p).exists() {
        Some(p)
    } else {
        None
    }
}

fn list_archive_entries(path: &Path) -> Vec<String> {
    // 1) Probar bsdtar nativo de Windows (soporta zip, rar, 7z, tar, cbz, cbr)
    if let Ok(out) = Command::new("tar")
        .args(["-tf", &path.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        if out.status.success() {
            let entries: Vec<String> = String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(|l| l.trim().replace('\\', "/"))
                .filter(|l| !l.is_empty() && !l.ends_with('/'))
                .collect();
            if !entries.is_empty() {
                return entries;
            }
        }
    }

    // 2) Respaldo: 7-Zip (para RAR5 u otros formatos especiales)
    if let Some(sz) = seven_zip_path() {
        if let Ok(out) = Command::new(sz)
            .args(["l", "-ba", "-slt", &path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            if out.status.success() {
                let mut entries = Vec::new();
                let mut cur_path: Option<String> = None;
                let mut is_folder = false;
                for raw in String::from_utf8_lossy(&out.stdout).lines() {
                    let line = raw.trim();
                    if let Some(p) = line.strip_prefix("Path = ") {
                        if let Some(prev) = cur_path.take() {
                            if !is_folder {
                                entries.push(prev.replace('\\', "/"));
                            }
                        }
                        cur_path = Some(p.to_owned());
                        is_folder = false;
                    } else if let Some(a) = line.strip_prefix("Folder = ") {
                        is_folder = a == "+";
                    } else if line.is_empty() {
                        if let Some(prev) = cur_path.take() {
                            if !is_folder {
                                entries.push(prev.replace('\\', "/"));
                            }
                        }
                        is_folder = false;
                    }
                }
                if let Some(prev) = cur_path.take() {
                    if !is_folder {
                        entries.push(prev.replace('\\', "/"));
                    }
                }
                // Quitar la primera entrada si coincide con la ruta del propio archivo
                let self_name = path
                    .to_string_lossy()
                    .replace('\\', "/");
                entries.retain(|e| e != &self_name && !e.is_empty());
                return entries;
            }
        }
    }
    Vec::new()
}

fn extract_archive_entry_bytes(archive: &Path, entry: &str) -> Option<Vec<u8>> {
    // 1) Probar bsdtar en memoria (-xOf)
    if let Ok(out) = Command::new("tar")
        .args(["-xOf", &archive.to_string_lossy(), entry])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        if out.status.success() && !out.stdout.is_empty() {
            return Some(out.stdout);
        }
    }
    // 2) Respaldo: 7-Zip en memoria (e -so)
    if let Some(sz) = seven_zip_path() {
        let entry_win = entry.replace('/', "\\");
        if let Ok(out) = Command::new(sz)
            .args(["e", "-so", &archive.to_string_lossy(), &entry_win])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            if out.status.success() && !out.stdout.is_empty() {
                return Some(out.stdout);
            }
        }
    }
    None
}

fn build_siblings(path: &Path) -> (Vec<PathBuf>, usize) {
    let Some(parent) = path.parent() else {
        return (vec![path.to_path_buf()], 0);
    };
    let Ok(rd) = fs::read_dir(parent) else {
        return (vec![path.to_path_buf()], 0);
    };
    let mut items: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|x| x.path())).collect();
    items.sort_by(|a, b| {
        let an = a.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        let bn = b.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        an.cmp(&bn)
    });
    let idx = items.iter().position(|p| p == path).unwrap_or(0);
    (items, idx)
}

struct PeekState {
    theme: ThemeMode,
    siblings: Vec<PathBuf>,
    index: usize,
    raw_mode: bool,
    /// Si se abrió un archivo virtual dentro de un ZIP/RAR (ej. `cosas.zip\sprite_1.png`),
    /// guarda el nombre interno para mostrarlo directamente en grande.
    initial_archive_entry: Option<String>,
}

impl PeekState {
    fn current_path(&self) -> Option<&Path> {
        self.siblings.get(self.index).map(PathBuf::as_path)
    }

    fn step(&mut self, delta: isize) {
        if self.siblings.len() <= 1 {
            return;
        }
        let len = self.siblings.len() as isize;
        self.index = (self.index as isize + delta).rem_euclid(len) as usize;
        self.raw_mode = false;
        self.initial_archive_entry = None;
    }
}

/// Si el Explorador devuelve una ruta virtual dentro de un comprimido
/// (ej. `C:\carpeta\pack.zip\sub\sprite_1.png`), la separa en `(pack.zip, "sub/sprite_1.png")`.
fn split_virtual_archive_path(raw: &str) -> Option<(PathBuf, String)> {
    let normalized = raw.replace('\\', "/");
    for ext in [".zip/", ".rar/", ".7z/", ".tar/", ".cbz/", ".cbr/"] {
        if let Some(pos) = normalized.to_ascii_lowercase().find(ext) {
            let split_at = pos + ext.len() - 1;
            let archive = PathBuf::from(&normalized[..split_at]);
            let inner = normalized[split_at + 1..].trim_start_matches('/').to_owned();
            if archive.exists() && !inner.is_empty() {
                return Some((archive, inner));
            }
        }
    }
    None
}

fn read_text_preview(path: &Path) -> (String, bool) {
    match fs::read(path) {
        Ok(bytes) => {
            let truncated = (bytes.len() as u64) > MAX_TEXT_BYTES;
            let slice = if truncated {
                &bytes[..MAX_TEXT_BYTES as usize]
            } else {
                &bytes[..]
            };
            (String::from_utf8_lossy(slice).into_owned(), truncated)
        }
        Err(e) => (format!("No se pudo leer el archivo: {e}"), false),
    }
}

fn render_markdown_basic(md: &str) -> String {
    let mut html = String::new();
    let mut in_code = false;
    let mut in_list = false;
    for raw_line in md.lines() {
        let line = raw_line.trim_end();
        if line.starts_with("```") {
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
            if in_code {
                html.push_str("</code></pre>");
                in_code = false;
            } else {
                html.push_str("<pre><code>");
                in_code = true;
            }
            continue;
        }
        if in_code {
            html.push_str(&escape_html(line));
            html.push('\n');
            continue;
        }
        if line.is_empty() {
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("### ") {
            if in_list { html.push_str("</ul>"); in_list = false; }
            html.push_str(&format!("<h3>{}</h3>", escape_html(rest)));
        } else if let Some(rest) = line.strip_prefix("## ") {
            if in_list { html.push_str("</ul>"); in_list = false; }
            html.push_str(&format!("<h2>{}</h2>", escape_html(rest)));
        } else if let Some(rest) = line.strip_prefix("# ") {
            if in_list { html.push_str("</ul>"); in_list = false; }
            html.push_str(&format!("<h1>{}</h1>", escape_html(rest)));
        } else if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            if !in_list {
                html.push_str("<ul>");
                in_list = true;
            }
            html.push_str(&format!("<li>{}</li>", escape_html(rest)));
        } else if let Some(rest) = line.strip_prefix("> ") {
            if in_list { html.push_str("</ul>"); in_list = false; }
            html.push_str(&format!("<blockquote>{}</blockquote>", escape_html(rest)));
        } else {
            if in_list { html.push_str("</ul>"); in_list = false; }
            html.push_str(&format!("<p>{}</p>", escape_html(line)));
        }
    }
    if in_list { html.push_str("</ul>"); }
    if in_code { html.push_str("</code></pre>"); }
    html
}

fn build_page_html(state: &PeekState) -> String {
    let p = palette(state.theme);
    let cur = state.current_path();
    let media_url = format!("http://rocapeek.localhost/file?i={}", state.index);

    let (title, subtitle, has_toggle, body_html, is_media) = match cur {
        None => (
            "Vista rápida (Peek)".to_owned(),
            "Selecciona un archivo en el Explorador de Windows y pulsa el atajo de Peek.".to_owned(),
            false,
            format!(
                "<div class='center'><h2>RocaToys Peek</h2><p class='muted'>Soporta SVG, HTML, MP4, audio, PDF, imágenes, ZIP/RAR, Markdown y código.</p></div>"
            ),
            false,
        ),
        Some(path) => {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Archivo")
                .to_owned();
            let meta = fs::metadata(path).ok();
            let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
            let size_label = meta
                .as_ref()
                .filter(|m| m.is_file())
                .map(|m| format_size(m.len()))
                .unwrap_or_else(|| "Carpeta".to_owned());
            let pos = if state.siblings.len() > 1 {
                format!(" · {} / {}", state.index + 1, state.siblings.len())
            } else {
                String::new()
            };
            let sub = format!("{size_label}{pos}");

            if is_dir {
                let count = fs::read_dir(path).map(|rd| rd.count()).unwrap_or(0);
                let mut preview_items = String::new();
                if let Ok(rd) = fs::read_dir(path) {
                    for entry in rd.flatten().take(30) {
                        let nm = entry.file_name().to_string_lossy().into_owned();
                        let icon = if entry.path().is_dir() { "📁" } else { "📄" };
                        preview_items.push_str(&format!("<div class='dir-item'><span>{icon}</span><span>{}</span></div>", escape_html(&nm)));
                    }
                }
                (
                    name,
                    sub,
                    false,
                    format!("<div class='dir-wrap'><div class='badge'>Carpeta · {count} elementos</div><div class='dir-list'>{preview_items}</div></div>"),
                    false,
                )
            } else {
                let ext = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();

                if ext == "svg" {
                    if state.raw_mode {
                        let (txt, trunc) = read_text_preview(path);
                        let note = if trunc { "<p class='muted'>… recortado a 256 KB</p>" } else { "" };
                        (name, sub, true, format!("<pre class='code'>{}</pre>{note}", escape_html(&txt)), false)
                    } else {
                        (
                            name,
                            sub,
                            true,
                            format!("<div class='media-wrap checkerboard'><img class='img-preview' src='{media_url}' alt='SVG'/></div>"),
                            false,
                        )
                    }
                } else if ext == "html" || ext == "htm" {
                    if state.raw_mode {
                        let (txt, trunc) = read_text_preview(path);
                        let note = if trunc { "<p class='muted'>… recortado a 256 KB</p>" } else { "" };
                        (name, sub, true, format!("<pre class='code'>{}</pre>{note}", escape_html(&txt)), false)
                    } else {
                        (
                            name,
                            sub,
                            true,
                            format!("<iframe class='frame' src='{media_url}' sandbox='allow-scripts allow-same-origin'></iframe>"),
                            false,
                        )
                    }
                } else if ext == "md" {
                    let (txt, trunc) = read_text_preview(path);
                    let note = if trunc { "<p class='muted'>… recortado a 256 KB</p>" } else { "" };
                    if state.raw_mode {
                        (name, sub, true, format!("<pre class='code'>{}</pre>{note}", escape_html(&txt)), false)
                    } else {
                        (name, sub, true, format!("<div class='md'>{}</div>{note}", render_markdown_basic(&txt)), false)
                    }
                } else if ext == "pdf" {
                    (
                        name,
                        sub,
                        false,
                        format!("<iframe class='frame' src='{media_url}'></iframe>"),
                        false,
                    )
                } else if is_image_ext(&ext) {
                    (
                        name,
                        sub,
                        false,
                        format!("<div class='media-wrap'><img class='img-preview' src='{media_url}' alt='Imagen'/></div>"),
                        false,
                    )
                } else if is_video_ext(&ext) {
                    (
                        name,
                        sub,
                        false,
                        format!("<div class='media-wrap'><video class='video-preview' src='{media_url}' controls autoplay playsinline></video></div>"),
                        true,
                    )
                } else if is_audio_ext(&ext) {
                    (
                        name.clone(),
                        sub,
                        false,
                        format!(
                            "<div class='center audio-box'><div class='audio-badge'>AUDIO</div><h2>{}</h2><audio class='audio-preview' src='{media_url}' controls autoplay></audio></div>",
                            escape_html(&name)
                        ),
                        true,
                    )
                } else if is_archive_ext(&ext) {
                    let entries = list_archive_entries(path);
                    let total_entries = entries.len();
                    let images: Vec<String> = entries
                        .iter()
                        .filter(|e| {
                            let e_ext = Path::new(e.as_str())
                                .extension()
                                .and_then(|s| s.to_str())
                                .unwrap_or("")
                                .to_ascii_lowercase();
                            is_image_ext(&e_ext) || e_ext == "svg"
                        })
                        .cloned()
                        .collect();
                    let img_count = images.len();

                    let mut gallery = String::new();
                    for entry in images.iter().take(40) {
                        let short_name = Path::new(entry.as_str())
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(entry.as_str());
                        let enc = percent_encode(entry);
                        let src = format!("http://rocapeek.localhost/archive?i={}&e={enc}", state.index);
                        gallery.push_str(&format!(
                            "<div class='arch-card' onclick=\"openArchImg('{src}', '{}')\">\
                               <div class='arch-thumb'><img src='{src}' loading='lazy' alt=''/></div>\
                               <div class='arch-name'>{}</div>\
                             </div>",
                            escape_html(short_name),
                            escape_html(short_name),
                        ));
                    }

                    let mut other_list = String::new();
                    for entry in entries.iter().take(120) {
                        other_list.push_str(&format!(
                            "<div class='dir-item'><span>📄</span><span>{}</span></div>",
                            escape_html(entry)
                        ));
                    }

                    let header_info = if total_entries == 0 {
                        "Archivo comprimido vacío o no legible".to_owned()
                    } else if img_count > 0 {
                        format!("{img_count} imágenes dentro · {total_entries} archivos en total")
                    } else {
                        format!("{total_entries} archivos dentro (sin imágenes)")
                    };

                    let gallery_html = if img_count > 0 {
                        let extra = if img_count > 40 {
                            format!("<p class='muted'>Mostrando las primeras 40 de {img_count} imágenes.</p>")
                        } else {
                            String::new()
                        };
                        format!("<div class='arch-grid'>{gallery}</div>{extra}")
                    } else {
                        String::new()
                    };

                    let list_html = if total_entries > 0 {
                        format!(
                            "<details class='arch-details' {}><summary>Ver lista de archivos ({total_entries})</summary><div class='dir-list'>{other_list}</div></details>",
                            if img_count == 0 { "open" } else { "" }
                        )
                    } else {
                        String::new()
                    };

                    let initial_modal = state.initial_archive_entry.as_ref().map(|entry| {
                        let e_name = Path::new(entry.as_str())
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(entry.as_str());
                        let enc = percent_encode(entry);
                        let src = format!("http://rocapeek.localhost/archive?i={}&e={enc}", state.index);
                        (src, escape_html(e_name))
                    });
                    let (modal_cls, modal_title, modal_src) = match initial_modal {
                        Some((src, title)) => ("arch-modal open", title, src),
                        None => ("arch-modal", String::new(), String::new()),
                    };

                    (
                        name,
                        sub,
                        false,
                        format!(
                            "<div class='dir-wrap'>\
                               <div class='badge'>{header_info}</div>\
                               {gallery_html}\
                               {list_html}\
                             </div>\
                             <div id='arch-modal' class='{modal_cls}' onclick='closeArchImg()'>\
                               <div class='arch-modal-bar' onclick='event.stopPropagation()'>\
                                 <span id='arch-modal-title'>{modal_title}</span>\
                                 <button class='btn' onclick='closeArchImg()'>Volver</button>\
                               </div>\
                               <img id='arch-modal-img' src='{modal_src}' alt=''/>\
                             </div>"
                        ),
                        false,
                    )
                } else if is_text_ext(&ext) || meta.as_ref().is_some_and(|m| m.len() <= 16 * 1024) {
                    let (txt, trunc) = read_text_preview(path);
                    let note = if trunc { "<p class='muted'>… recortado a 256 KB</p>" } else { "" };
                    (name, sub, false, format!("<pre class='code'>{}</pre>{note}", escape_html(&txt)), false)
                } else {
                    let ext_up = if ext.is_empty() { "ARCHIVO".to_owned() } else { ext.to_uppercase() };
                    (
                        name,
                        sub,
                        false,
                        format!(
                            "<div class='center'><div class='badge'>{ext_up}</div><p class='muted'>Sin vista previa integrada · {size_label}</p><p class='muted'>Pulsa <b>Enter</b> o «Abrir» para abrirlo con Windows.</p></div>"
                        ),
                        false,
                    )
                }
            }
        }
    };

    let nav_btns = if state.siblings.len() > 1 {
        "<button class='btn' onclick=\"send('prev')\" title='Anterior (←)'>←</button>\
         <button class='btn' onclick=\"send('next')\" title='Siguiente (→)'>→</button>"
    } else {
        ""
    };
    let toggle_btn = if has_toggle {
        let lbl = if state.raw_mode { "Vista" } else { "Código" };
        format!("<button class='btn' onclick=\"send('toggle_raw')\" title='Alternar Vista / Código (C)'>{lbl}</button>")
    } else {
        String::new()
    };
    let open_btn = if cur.is_some() {
        "<button class='btn primary' onclick=\"send('open')\" title='Abrir (Enter)'>Abrir</button>"
    } else {
        ""
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="es">
<head>
<meta charset="utf-8" />
<style>
  :root {{
    --bg: {bg};
    --header: {header};
    --card: {card};
    --raised: {raised};
    --text: {text};
    --subtle: {subtle};
    --accent: {accent};
    --accent-text: {accent_text};
    --accent-soft: {accent_soft};
  }}
  * {{ box-sizing: border-box; }}
  html, body {{
    margin: 0; padding: 0; height: 100%; width: 100%;
    background: var(--bg); color: var(--text);
    font-family: "Segoe UI", system-ui, sans-serif;
    overflow: hidden;
    display: flex; flex-direction: column;
  }}
  header {{
    flex: 0 0 auto;
    display: flex; align-items: center; justify-content: space-between; gap: 12px;
    padding: 10px 14px;
    background: var(--header);
    border-bottom: 1px solid rgba(255,255,255,0.09);
  }}
  .meta {{ min-width: 0; flex: 1; }}
  .title {{
    font-size: 14px; font-weight: 700;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }}
  .sub {{ font-size: 11.5px; color: var(--subtle); margin-top: 1px; }}
  .actions {{ display: flex; align-items: center; gap: 6px; flex: 0 0 auto; }}
  .btn {{
    height: 28px; padding: 0 10px;
    border-radius: 7px; border: 1px solid rgba(255,255,255,0.12);
    background: var(--raised); color: var(--text);
    font-size: 12px; font-weight: 600; cursor: pointer;
  }}
  .btn:hover {{ filter: brightness(1.15); }}
  .btn.primary {{
    background: var(--accent); color: var(--accent-text); border-color: transparent;
  }}
  main {{
    flex: 1 1 auto; min-height: 0; width: 100%;
    display: flex; flex-direction: column; overflow: auto;
  }}
  .media-wrap {{
    flex: 1; width: 100%; height: 100%;
    display: flex; align-items: center; justify-content: center;
    padding: 14px;
  }}
  .checkerboard {{
    background-image: linear-gradient(45deg, #1b1c1a 25%, transparent 25%),
                      linear-gradient(-45deg, #1b1c1a 25%, transparent 25%),
                      linear-gradient(45deg, transparent 75%, #1b1c1a 75%),
                      linear-gradient(-45deg, transparent 75%, #1b1c1a 75%);
    background-size: 20px 20px;
    background-position: 0 0, 0 10px, 10px -10px, -10px 0px;
  }}
  .img-preview {{ max-width: 100%; max-height: 100%; object-fit: contain; border-radius: 6px; }}
  .video-preview {{ max-width: 100%; max-height: 100%; width: 100%; background: #000; border-radius: 8px; outline: none; }}
  .audio-box {{ gap: 14px; }}
  .audio-badge {{
    padding: 5px 12px; border-radius: 999px;
    background: var(--accent-soft); color: var(--accent);
    font-size: 11px; font-weight: 700; letter-spacing: 0.08em;
  }}
  .audio-preview {{ width: min(460px, 85%); }}
  .frame {{ width: 100%; height: 100%; border: 0; background: #fff; flex: 1; }}
  .code {{
    margin: 0; padding: 16px; flex: 1; overflow: auto;
    background: var(--card); color: var(--text);
    font-family: "Consolas", "Cascadia Mono", monospace;
    font-size: 12.5px; line-height: 1.55;
    white-space: pre-wrap; word-break: break-word;
  }}
  .md {{
    padding: 20px 26px; max-width: 820px; line-height: 1.65;
  }}
  .md h1, .md h2, .md h3 {{ color: var(--text); margin: 0.8em 0 0.4em; }}
  .md pre {{ background: var(--card); padding: 12px; border-radius: 8px; overflow: auto; }}
  .md blockquote {{ border-left: 3px solid var(--accent); margin: 8px 0; padding-left: 12px; color: var(--subtle); }}
  .center {{
    flex: 1; display: flex; flex-direction: column;
    align-items: center; justify-content: center; gap: 8px;
    padding: 24px; text-align: center;
  }}
  .badge {{
    padding: 6px 14px; border-radius: 999px;
    background: var(--accent-soft); color: var(--accent);
    font-size: 13px; font-weight: 700;
  }}
  .muted {{ color: var(--subtle); font-size: 13px; margin: 0; }}
  .dir-wrap {{ padding: 18px; display: flex; flex-direction: column; gap: 12px; }}
  .dir-list {{ display: flex; flex-direction: column; gap: 4px; }}
  .dir-item {{
    display: flex; align-items: center; gap: 8px;
    padding: 6px 10px; border-radius: 6px;
    background: var(--card); font-size: 12.5px;
    word-break: break-all;
  }}
  .arch-grid {{
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
    gap: 10px;
  }}
  .arch-card {{
    background: var(--card);
    border: 1px solid rgba(255,255,255,0.08);
    border-radius: 9px;
    overflow: hidden;
    cursor: pointer;
    transition: border-color 0.12s ease, transform 0.12s ease;
  }}
  .arch-card:hover {{ border-color: var(--accent); transform: translateY(-1px); }}
  .arch-thumb {{
    width: 100%; height: 112px;
    background: #0d0e0d;
    display: flex; align-items: center; justify-content: center;
    padding: 6px;
  }}
  .arch-thumb img {{ max-width: 100%; max-height: 100%; object-fit: contain; }}
  .arch-name {{
    padding: 6px 8px;
    font-size: 11.5px; color: var(--subtle);
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }}
  .arch-details summary {{
    cursor: pointer; color: var(--subtle); font-size: 12.5px;
    margin: 6px 0 8px; font-weight: 600;
  }}
  .arch-modal {{
    position: fixed; inset: 0;
    background: rgba(10, 11, 10, 0.94);
    display: none; flex-direction: column;
    align-items: center; justify-content: center;
    padding: 16px; gap: 12px; z-index: 50;
  }}
  .arch-modal.open {{ display: flex; }}
  .arch-modal-bar {{
    width: 100%; display: flex; align-items: center; justify-content: space-between;
    font-size: 13px; font-weight: 600; color: var(--text);
  }}
  .arch-modal img {{ max-width: 100%; max-height: calc(100% - 52px); object-fit: contain; border-radius: 6px; }}
</style>
</head>
<body>
  <header>
    <div class="meta">
      <div class="title">{title}</div>
      <div class="sub">{subtitle}</div>
    </div>
    <div class="actions">
      {toggle_btn}
      {nav_btns}
      {open_btn}
      <button class="btn" onclick="send('close')" title="Cerrar (Esc)">Esc</button>
    </div>
  </header>
  <main>{body_html}</main>
<script>
  const IS_MEDIA = {is_media};
  function send(msg) {{ window.ipc.postMessage(msg); }}
  function openArchImg(src, name) {{
    const m = document.getElementById('arch-modal');
    if (!m) return;
    document.getElementById('arch-modal-title').textContent = name;
    document.getElementById('arch-modal-img').src = src;
    m.classList.add('open');
  }}
  function closeArchImg() {{
    const m = document.getElementById('arch-modal');
    if (m) m.classList.remove('open');
  }}
  window.addEventListener('keydown', (e) => {{
    const k = e.key;
    const modal = document.getElementById('arch-modal');
    if (k === 'Escape' && modal && modal.classList.contains('open')) {{
      e.preventDefault(); closeArchImg(); return;
    }}
    if (k === 'Escape') {{ e.preventDefault(); send('close'); }}
    else if (k === ' ' && !IS_MEDIA) {{ e.preventDefault(); send('close'); }}
    else if (k === 'ArrowLeft') {{ e.preventDefault(); send('prev'); }}
    else if (k === 'ArrowRight') {{ e.preventDefault(); send('next'); }}
    else if (k === 'Enter') {{ e.preventDefault(); send('open'); }}
    else if ((k === 'c' || k === 'C') && !e.ctrlKey && !e.altKey) {{ send('toggle_raw'); }}
  }});
</script>
</body>
</html>"#,
        bg = p.bg,
        header = p.header,
        card = p.card,
        raised = p.raised,
        text = p.text,
        subtle = p.subtle,
        accent = p.accent,
        accent_text = p.accent_text,
        accent_soft = p.accent_soft,
        title = escape_html(&title),
        subtitle = escape_html(&subtitle),
        toggle_btn = toggle_btn,
        nav_btns = nav_btns,
        open_btn = open_btn,
        body_html = body_html,
        is_media = if is_media { "true" } else { "false" },
    )
}

const MAX_ARCHIVE_CACHE_BYTES: usize = 64 * 1024 * 1024;
const MAX_ARCHIVE_CACHE_ENTRIES: usize = 64;

struct ArchiveCache {
    map: HashMap<(PathBuf, String), Vec<u8>>,
    order: VecDeque<(PathBuf, String)>,
    total_bytes: usize,
}

impl ArchiveCache {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            total_bytes: 0,
        }
    }

    fn get(&self, archive: &Path, entry: &str) -> Option<Vec<u8>> {
        self.map
            .get(&(archive.to_path_buf(), entry.to_owned()))
            .cloned()
    }

    fn insert(&mut self, archive: PathBuf, entry: String, data: Vec<u8>) {
        if data.len() > MAX_ARCHIVE_CACHE_BYTES / 2 {
            return;
        }
        let key = (archive, entry);
        if self.map.contains_key(&key) {
            return;
        }
        while self.order.len() >= MAX_ARCHIVE_CACHE_ENTRIES
            || self.total_bytes + data.len() > MAX_ARCHIVE_CACHE_BYTES
        {
            if let Some(old_key) = self.order.pop_front() {
                if let Some(old_val) = self.map.remove(&old_key) {
                    self.total_bytes = self.total_bytes.saturating_sub(old_val.len());
                }
            } else {
                break;
            }
        }
        self.total_bytes += data.len();
        self.order.push_back(key.clone());
        self.map.insert(key, data);
    }
}

fn serve_file_response(path: &Path, range_header: Option<&str>) -> Response<std::borrow::Cow<'static, [u8]>> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = mime_for_ext(&ext);

    let Ok(mut file) = File::open(path) else {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(std::borrow::Cow::Borrowed(&b"Not found"[..]))
            .unwrap();
    };
    let total = file.metadata().map(|m| m.len()).unwrap_or(0);

    // Soporte Range (HTTP 206) para seek instantáneo en MP4 / audio
    if let Some(rng) = range_header.and_then(|s| s.strip_prefix("bytes=")) {
        if let Some((start_s, end_s)) = rng.split_once('-') {
            if let Ok(start) = start_s.parse::<u64>() {
                if start < total {
                    let end = if end_s.is_empty() {
                        (start + MAX_RANGE_CHUNK - 1).min(total - 1)
                    } else {
                        end_s.parse::<u64>().unwrap_or(total - 1).min(total - 1)
                    };
                    let len = (end - start + 1) as usize;
                    let mut buf = vec![0u8; len];
                    if file.seek(SeekFrom::Start(start)).is_ok() && file.read_exact(&mut buf).is_ok() {
                        return Response::builder()
                            .status(StatusCode::PARTIAL_CONTENT)
                            .header(header::CONTENT_TYPE, mime)
                            .header(header::ACCEPT_RANGES, "bytes")
                            .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{total}"))
                            .header(header::CONTENT_LENGTH, len.to_string())
                            .body(std::borrow::Cow::Owned(buf))
                            .unwrap();
                    }
                }
            }
        }
    }

    if total > MAX_RANGE_CHUNK && (is_video_ext(&ext) || matches!(ext.as_str(), "mp3" | "wav" | "ogg" | "oga" | "opus" | "flac" | "m4a" | "aac" | "wma")) {
        let len = MAX_RANGE_CHUNK as usize;
        let mut buf = vec![0u8; len];
        if file.read_exact(&mut buf).is_ok() {
            return Response::builder()
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_TYPE, mime)
                .header(header::ACCEPT_RANGES, "bytes")
                .header(header::CONTENT_RANGE, format!("bytes 0-{}/{total}", MAX_RANGE_CHUNK - 1))
                .header(header::CONTENT_LENGTH, len.to_string())
                .body(std::borrow::Cow::Owned(buf))
                .unwrap();
        }
    }

    let mut buf = Vec::with_capacity(total.min(MAX_RANGE_CHUNK) as usize);
    let _ = file.read_to_end(&mut buf);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, buf.len().to_string())
        .body(std::borrow::Cow::Owned(buf))
        .unwrap()
}

#[derive(Debug)]
enum PeekEvent {
    Cmd(String),
}

pub fn run(explicit_path: Option<String>) {
    if explicit_path.is_none() && close_existing_peek() {
        return;
    }

    let raw_target = explicit_path.or_else(|| {
        selected_explorer_path().map(|p| p.to_string_lossy().into_owned())
    });

    let mut initial_archive_entry: Option<String> = None;
    let target: Option<PathBuf> = match raw_target {
        Some(raw) => {
            let direct = PathBuf::from(&raw);
            if direct.exists() {
                Some(direct)
            } else if let Some((arch, inner)) = split_virtual_archive_path(&raw) {
                initial_archive_entry = Some(inner);
                Some(arch)
            } else {
                None
            }
        }
        None => None,
    };

    let cfg = RocaConfig::load();
    let (siblings, index) = match target {
        Some(path) => build_siblings(&path),
        None => (Vec::new(), 0),
    };

    let state = Arc::new(Mutex::new(PeekState {
        theme: cfg.theme,
        siblings,
        index,
        raw_mode: false,
        initial_archive_entry,
    }));

    let event_loop = EventLoopBuilder::<PeekEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title(PEEK_TITLE)
        .with_inner_size(LogicalSize::new(980.0, 680.0))
        .with_resizable(true)
        .build(&event_loop)
        .expect("No se pudo crear la ventana de Peek");

    let proto_state = Arc::clone(&state);
    let archive_cache = Arc::new(Mutex::new(ArchiveCache::new()));
    let ipc_proxy = proxy.clone();

    let webview = WebViewBuilder::new()
        .with_custom_protocol("rocapeek".into(), move |_id, request| {
            let uri = request.uri();
            let path_part = uri.path();
            if path_part == "/archive" {
                let query = uri.query().unwrap_or("");
                let mut idx_opt: Option<usize> = None;
                let mut entry_opt: Option<String> = None;
                for kv in query.split('&') {
                    if let Some(v) = kv.strip_prefix("i=") {
                        idx_opt = v.parse::<usize>().ok();
                    } else if let Some(v) = kv.strip_prefix("e=") {
                        entry_opt = Some(percent_decode(v));
                    }
                }
                if let (Some(i), Some(entry)) = (idx_opt, entry_opt) {
                    let arch_path = {
                        let guard = proto_state.lock().unwrap();
                        guard.siblings.get(i).cloned()
                    };
                    if let Some(ap) = arch_path {
                        let cached = archive_cache.lock().unwrap().get(&ap, &entry);
                        let bytes_opt = cached.or_else(|| {
                            let extracted = extract_archive_entry_bytes(&ap, &entry)?;
                            archive_cache
                                .lock()
                                .unwrap()
                                .insert(ap.clone(), entry.clone(), extracted.clone());
                            Some(extracted)
                        });
                        if let Some(bytes) = bytes_opt {
                            let e_ext = Path::new(&entry)
                                .extension()
                                .and_then(|s| s.to_str())
                                .unwrap_or("")
                                .to_ascii_lowercase();
                            return Response::builder()
                                .status(StatusCode::OK)
                                .header(header::CONTENT_TYPE, mime_for_ext(&e_ext))
                                .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
                                .header(header::CONTENT_LENGTH, bytes.len().to_string())
                                .body(std::borrow::Cow::Owned(bytes))
                                .unwrap();
                        }
                    }
                }
                return Response::builder()
                    .status(StatusCode::NOT_FOUND)
                    .body(std::borrow::Cow::Borrowed(&b"Entry not found"[..]))
                    .unwrap();
            }

            if path_part == "/file" {
                let idx_opt = uri
                    .query()
                    .and_then(|q| q.strip_prefix("i="))
                    .and_then(|v| v.parse::<usize>().ok());
                let file_path = {
                    let guard = proto_state.lock().unwrap();
                    idx_opt
                        .and_then(|i| guard.siblings.get(i).cloned())
                        .or_else(|| guard.current_path().map(Path::to_path_buf))
                };
                if let Some(fp) = file_path {
                    let rng = request
                        .headers()
                        .get(header::RANGE)
                        .and_then(|v| v.to_str().ok());
                    return serve_file_response(&fp, rng);
                }
                return Response::builder()
                    .status(StatusCode::NOT_FOUND)
                    .body(std::borrow::Cow::Borrowed(&b"Not found"[..]))
                    .unwrap();
            }

            let html = {
                let guard = proto_state.lock().unwrap();
                build_page_html(&guard)
            };
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
                .body(std::borrow::Cow::Owned(html.into_bytes()))
                .unwrap()
        })
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(PeekEvent::Cmd(req.body().to_owned()));
        })
        .with_url("http://rocapeek.localhost/")
        .build(&window)
        .expect("No se pudo inicializar WebView2 para Peek");

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(PeekEvent::Cmd(cmd)) => match cmd.as_str() {
                "close" => *control_flow = ControlFlow::Exit,
                "prev" => {
                    state.lock().unwrap().step(-1);
                    let _ = webview.load_url("http://rocapeek.localhost/");
                }
                "next" => {
                    state.lock().unwrap().step(1);
                    let _ = webview.load_url("http://rocapeek.localhost/");
                }
                "toggle_raw" => {
                    {
                        let mut g = state.lock().unwrap();
                        g.raw_mode = !g.raw_mode;
                    }
                    let _ = webview.load_url("http://rocapeek.localhost/");
                }
                "open" => {
                    if let Some(p) = state.lock().unwrap().current_path().map(Path::to_path_buf) {
                        open_with_default(&p);
                    }
                    *control_flow = ControlFlow::Exit;
                }
                _ => {}
            },
            _ => {}
        }
    });
}
