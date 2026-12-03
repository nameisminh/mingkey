//! Các lệnh giao diện gọi qua `window.__TAURI__.core.invoke`.

use std::sync::Mutex;

use tauri::State;

use crate::config::AppConfig;
use crate::foreground::{self, AppWindow};
use crate::hook::{self, Status};
use crate::hotkey::Hotkey;
use crate::{autostart, tray};

pub struct AppState {
    pub cfg: Mutex<AppConfig>,
}

#[tauri::command]
pub fn get_config(state: State<AppState>) -> AppConfig {
    state.cfg.lock().unwrap().clone()
}

/// Kiểm tra, lưu file và áp dụng ngay cho hook.
#[tauri::command]
pub fn save_config(state: State<AppState>, cfg: AppConfig) -> Result<AppConfig, String> {
    cfg.validate()?;
    cfg.save()?;
    hook::apply_config(cfg.clone());
    *state.cfg.lock().unwrap() = cfg.clone();
    Ok(cfg)
}

#[tauri::command]
pub fn reset_config(state: State<AppState>) -> Result<AppConfig, String> {
    save_config(state, AppConfig::default())
}

#[tauri::command]
pub fn get_status() -> Status {
    hook::status()
}

#[tauri::command]
pub fn set_vietnamese(app: tauri::AppHandle, on: bool) -> Status {
    let s = hook::set_vietnamese(on);
    tray::update(&app, &s);
    s
}

/// Chuẩn hoá chuỗi phím chuyển ("ctrl + shift" → "Ctrl+Shift") hoặc báo lỗi.
#[tauri::command]
pub fn check_hotkey(text: String) -> Result<String, String> {
    text.parse::<Hotkey>().map(|h| h.to_string()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_apps() -> Vec<AppWindow> {
    foreground::list_windows()
}

#[tauri::command]
pub fn get_autostart() -> bool {
    autostart::is_enabled()
}

#[tauri::command]
pub fn set_autostart(on: bool) -> Result<bool, String> {
    autostart::set_enabled(on)?;
    Ok(autostart::is_enabled())
}

/// Chuyển cả đoạn văn gõ Telex không dấu ("Tieengs Vieetj") sang tiếng Việt,
/// theo cấu hình hiện tại. Dùng cho ô "Chuyển đoạn văn" trong giao diện.
#[tauri::command]
pub fn convert_text(state: State<AppState>, text: String) -> String {
    let cfg = state.cfg.lock().unwrap().engine_config();
    let mut out = String::with_capacity(text.len());
    let mut word: Vec<char> = Vec::new();
    let flush = |word: &mut Vec<char>, out: &mut String| {
        if !word.is_empty() {
            out.push_str(&mingkey_engine::transform(word, &cfg));
            word.clear();
        }
    };
    for c in text.chars() {
        if c.is_ascii_alphabetic() {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

#[tauri::command]
pub fn open_config_folder() -> Result<(), String> {
    let path = AppConfig::path();
    std::process::Command::new("explorer")
        .arg("/select,")
        .arg(&path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn config_path() -> String {
    AppConfig::path().display().to_string()
}
