#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ipc;
mod peek;
mod settings_ui;
mod tray;

use rocatoy_core::{RocaConfig, find_module, register_all};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--settings") {
        settings_ui::run();
        return;
    }
    if let Some(pos) = args.iter().position(|a| a == "--peek") {
        let path = args.get(pos + 1).cloned();
        peek::run(path);
        return;
    }
    if let Some(pos) = args.iter().position(|a| a == "--color") {
        roca_color::run(&args[pos + 1..], true);
        return;
    }
    if let Some(pos) = args.iter().position(|a| a == "--locksmith") {
        roca_locksmith::run(&args[pos + 1..], true);
        return;
    }
    if let Some(pos) = args.iter().position(|a| a == "--rename") {
        roca_rename::run(&args[pos + 1..], true);
        return;
    }
    if let Some(pos) = args.iter().position(|a| a == "--run") {
        let Some(id) = args.get(pos + 1) else {
            return;
        };
        let action = args.get(pos + 2).map(String::as_str).unwrap_or("default");
        let modules = register_all();
        let mut cfg = RocaConfig::load();
        if cfg.sync_with_registry(&modules) {
            let _ = cfg.save();
        }
        if let Some(m) = find_module(&modules, id) {
            let mcfg = cfg.modules.get(id).cloned().unwrap_or_default();
            let _ = m.run(action, &mcfg);
        }
        return;
    }
    tray::run();
}
