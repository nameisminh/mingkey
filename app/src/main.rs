//! MingKey: bộ gõ tiếng Việt cho Windows, tự tắt khi chơi game.

// Bản release không mở cửa sổ console.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
compile_error!("MingKey hiện chỉ hỗ trợ Windows.");

mod autostart;
mod commands;
mod config;
mod foreground;
mod hook;
mod hotkey;
mod tray;

use std::sync::Mutex;
use std::sync::mpsc;

use tauri::{Emitter, Manager, WindowEvent};

use commands::AppState;
use config::AppConfig;

/// Chỉ cho chạy một MingKey: hai hook cùng lúc sẽ thêm dấu hai lần.
fn already_running() -> bool {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::core::w;
    unsafe {
        // Handle cố ý không đóng: giữ suốt vòng đời tiến trình.
        let _ = CreateMutexW(None, true, w!("Local\\MingKey.SingleInstance"));
        GetLastError() == ERROR_ALREADY_EXISTS
    }
}

fn main() {
    if already_running() {
        eprintln!("MingKey đang chạy rồi (xem icon ở khay hệ thống).");
        return;
    }

    let cfg = AppConfig::load();
    let start_in_tray = std::env::args().any(|a| a == "--tray");

    let (tx, rx) = mpsc::channel();
    hook::start(cfg.clone(), tx);

    tauri::Builder::default()
        .manage(AppState { cfg: Mutex::new(cfg) })
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::save_config,
            commands::reset_config,
            commands::get_status,
            commands::set_vietnamese,
            commands::check_hotkey,
            commands::list_apps,
            commands::get_autostart,
            commands::set_autostart,
            commands::convert_text,
            commands::open_config_folder,
            commands::config_path,
        ])
        .setup(move |app| {
            tray::create(app.handle())?;
            if !start_in_tray {
                tray::show_main(app.handle());
            }
            // Chuyển thông báo trạng thái từ luồng hook sang giao diện và icon khay.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                for status in rx {
                    tray::update(&handle, &status);
                    let _ = handle.emit("status", &status);
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let to_tray = window.state::<AppState>().cfg.lock().map(|c| c.close_to_tray).unwrap_or(true);
                if to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    window.app_handle().exit(0);
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("không chạy được MingKey");
}
