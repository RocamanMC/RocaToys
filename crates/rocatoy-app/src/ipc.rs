use crate::tray;
use rocatoy_core::{RocaConfig, find_module, register_all};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{FlushFileBuffers, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
    PIPE_WAIT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

pub const PIPE_NAME: &str = r"\\.\pipe\rocatoy";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn start(tray_hwnd: isize) {
    let _ = std::thread::Builder::new()
        .name("rocatoy-ipc".to_owned())
        .spawn(move || run_server(tray_hwnd));
}

fn run_server(tray_hwnd: isize) {
    let pipe_name = wide(PIPE_NAME);
    loop {
        let pipe = unsafe {
            CreateNamedPipeW(
                pipe_name.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                4,
                4096,
                4096,
                0,
                null(),
            )
        };
        if pipe == INVALID_HANDLE_VALUE || pipe.is_null() {
            std::thread::sleep(std::time::Duration::from_millis(500));
            continue;
        }

        let connected = unsafe { ConnectNamedPipe(pipe, null_mut()) } != 0
            || unsafe { windows_sys::Win32::Foundation::GetLastError() } == ERROR_PIPE_CONNECTED;
        if connected {
            let mut buf = [0u8; 4096];
            let mut read: u32 = 0;
            let ok = unsafe { ReadFile(pipe, buf.as_mut_ptr(), buf.len() as u32, &mut read, null_mut()) };
            let reply = if ok != 0 && read > 0 {
                let req = String::from_utf8_lossy(&buf[..read as usize]).trim().to_owned();
                handle_command(&req, tray_hwnd)
            } else {
                "err empty\n".to_owned()
            };

            let mut written: u32 = 0;
            unsafe {
                WriteFile(
                    pipe,
                    reply.as_ptr(),
                    reply.len() as u32,
                    &mut written,
                    null_mut(),
                );
                FlushFileBuffers(pipe);
                DisconnectNamedPipe(pipe);
            }
        }
        unsafe { CloseHandle(pipe) };
    }
}

fn handle_command(raw: &str, tray_hwnd: isize) -> String {
    let mut parts = raw.splitn(3, ' ');
    let cmd = parts.next().unwrap_or("").trim().to_ascii_lowercase();
    let arg1 = parts.next().map(str::trim).unwrap_or("");
    let arg2 = parts.next().map(str::trim).unwrap_or("");

    match cmd.as_str() {
        "ping" => "ok pong\n".to_owned(),
        "reload" => {
            tray::notify_reload();
            "ok reloaded\n".to_owned()
        }
        "settings" => {
            if let Ok(exe) = std::env::current_exe() {
                let _ = std::process::Command::new(exe).arg("--settings").spawn();
            }
            "ok settings\n".to_owned()
        }
        "pin" => {
            rocapin::service::toggle_pin();
            "ok pin toggled\n".to_owned()
        }
        "monitor" => {
            roca_monitor::service::show_dashboard();
            "ok monitor opened\n".to_owned()
        }
        "peek" => {
            if let Ok(exe) = std::env::current_exe() {
                let mut c = std::process::Command::new(exe);
                c.arg("--peek");
                if !arg1.is_empty() {
                    let rest = if arg2.is_empty() {
                        arg1.to_owned()
                    } else {
                        format!("{arg1} {arg2}")
                    };
                    c.arg(rest);
                }
                let _ = c.spawn();
            }
            "ok peek\n".to_owned()
        }
        "list" => {
            let modules = register_all();
            let mut cfg = RocaConfig::load();
            cfg.sync_with_registry(&modules);
            let items: Vec<serde_json::Value> = modules
                .iter()
                .map(|m| {
                    let meta = m.meta();
                    serde_json::json!({
                        "id": meta.id,
                        "name": meta.name,
                        "category": meta.category,
                        "enabled": cfg.is_enabled(meta.id),
                        "ready": meta.ready,
                    })
                })
                .collect();
            format!("ok {}\n", serde_json::Value::Array(items))
        }
        "run" => {
            if arg1.is_empty() {
                return "err missing module id\n".to_owned();
            }
            let action = if arg2.is_empty() { "default" } else { arg2 };
            let modules = register_all();
            let mut cfg = RocaConfig::load();
            if cfg.sync_with_registry(&modules) {
                let _ = cfg.save();
            }
            if let Some(m) = find_module(&modules, arg1) {
                if arg1 == "rocapin" {
                    rocapin::service::toggle_pin();
                    return "ok RocaPin toggled\n".to_owned();
                }
                if arg1 == "rocamonitor" {
                    roca_monitor::service::show_dashboard();
                    return "ok RocaMonitor opened\n".to_owned();
                }
                let mcfg = cfg.modules.get(arg1).cloned().unwrap_or_default();
                match m.run(action, &mcfg) {
                    Ok(msg) => format!("ok {msg}\n"),
                    Err(err) => format!("err {err}\n"),
                }
            } else {
                format!("err unknown module: {arg1}\n")
            }
        }
        "quit" => {
            unsafe {
                PostMessageW(tray_hwnd as _, WM_CLOSE, 0, 0);
            }
            "ok quitting\n".to_owned()
        }
        _ => format!("err unknown command: {cmd}\n"),
    }
}
