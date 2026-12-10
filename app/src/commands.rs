//! Các lệnh giao diện gọi qua `window.__TAURI__.core.invoke`.

use std::sync::Mutex;

use tauri::State;

use crate::config::AppConfig;
use crate::foreground::{self, AppWindow};
use crate::hook::{self, Status};
use crate::hotkey::Hotkey;
use crate::{autostart, elevate, tray};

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
pub fn set_autostart(state: State<AppState>, on: bool) -> Result<bool, String> {
    let admin = state.cfg.lock().unwrap().run_as_admin;
    autostart::set_enabled(on, admin)?;
    Ok(autostart::is_enabled())
}

#[tauri::command]
pub fn is_elevated() -> bool {
    elevate::is_elevated()
}

/// Bật/tắt "luôn chạy bằng quyền admin": lưu cấu hình, đổi cách khởi động cùng Windows
/// cho khớp, rồi nếu cần thì mở lại MingKey bằng quyền admin.
#[tauri::command]
pub fn set_run_as_admin(app: tauri::AppHandle, state: State<AppState>, on: bool) -> Result<AppConfig, String> {
    let mut cfg = state.cfg.lock().unwrap().clone();
    if autostart::is_enabled() {
        autostart::set_enabled(true, on)?;
    }
    cfg.run_as_admin = on;
    let cfg = save_config(state, cfg)?;
    if on && !elevate::is_elevated() && elevate::relaunch_as_admin(false).is_ok() {
        app.exit(0);
    }
    Ok(cfg)
}

/// Mở lại MingKey bằng quyền admin (một lần, không đổi cấu hình).
#[tauri::command]
pub fn relaunch_as_admin(app: tauri::AppHandle) -> Result<(), String> {
    elevate::relaunch_as_admin(false)?;
    app.exit(0);
    Ok(())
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

#[tauri::command]
pub fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
pub async fn check_update(app: tauri::AppHandle) -> Result<Option<crate::updater::UpdateInfo>, String> {
    crate::updater::check(&app).await
}

#[tauri::command]
pub async fn install_update(app: tauri::AppHandle) -> Result<(), String> {
    crate::updater::install(&app).await
}

/// Quên chế độ Anh/Việt đã nhớ của mọi ứng dụng.
#[tauri::command]
pub fn clear_app_modes() {
    hook::clear_app_modes();
}

/// Xoá thói quen gõ đã học (dùng để xếp gợi ý).
#[tauri::command]
pub fn clear_habits() {
    hook::clear_habits();
}

/// Các lỗi gõ đã học (hiện trong phần Gợi ý từ).
#[tauri::command]
pub fn typo_profile() -> Vec<(String, u32)> {
    hook::typo_profile()
}

/// Số lỗi gõ đã học theo từng phím (bản đồ lỗi phím).
#[tauri::command]
pub fn typo_keys() -> Vec<(char, u32)> {
    hook::typo_keys()
}
