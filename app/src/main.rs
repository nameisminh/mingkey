//! MingKey: bộ gõ tiếng Việt cho Windows, tự tắt khi chơi game.

// Bản release không mở cửa sổ console.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
compile_error!("MingKey hiện chỉ hỗ trợ Windows.");

mod autostart;
mod commands;
mod config;
mod elevate;
mod foreground;
mod hook;
mod hotkey;
mod popup;
mod signal;
mod tray;
mod updater;

use std::sync::Mutex;
use std::sync::mpsc;

use tauri::{Emitter, Manager, WindowEvent};

use commands::AppState;
use config::AppConfig;

/// Chỉ cho chạy một MingKey: hai hook cùng lúc sẽ thêm dấu hai lần.
fn already_running() -> bool {
    use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::core::w;
    unsafe {
        let Ok(h) = CreateMutexW(None, true, w!("Local\\MingKey.SingleInstance")) else { return false };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(h); // không giữ mutex của bản kia
            return true;
        }
        // Handle cố ý không đóng: giữ suốt vòng đời tiến trình.
        false
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let start_in_tray = args.iter().any(|a| a == "--tray");
    // Vừa được chạy lại (vd. để lấy quyền admin): chờ bản cũ thoát hẳn.
    let restarted = args.iter().any(|a| a == elevate::RESTART_FLAG);
    let mut tries = if restarted { 50 } else { 1 };
    while already_running() {
        tries -= 1;
        if tries == 0 {
            eprintln!("MingKey đang chạy rồi (xem icon ở khay hệ thống).");
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    let cfg = AppConfig::load();
    // Luôn chạy bằng quyền admin: xin quyền rồi để bản mới chạy thay.
    // Người dùng bấm "Không" ở hộp thoại UAC thì cứ chạy quyền thường.
    if cfg.run_as_admin && !elevate::is_elevated() && elevate::relaunch_as_admin(start_in_tray).is_ok() {
        return;
    }

    let show_window = !start_in_tray || cfg.show_on_start;
    let (tx, rx) = mpsc::channel();
    hook::start(cfg.clone(), tx);
    signal::start(hook::status().active);

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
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
            commands::is_elevated,
            commands::set_run_as_admin,
            commands::relaunch_as_admin,
            commands::clear_app_modes,
            commands::clear_habits,
            commands::typo_profile,
            commands::typo_keys,
            commands::open_config_folder,
            commands::config_path,
            commands::app_version,
            commands::check_update,
            commands::install_update,
        ])
        .setup(move |app| {
            tray::create(app.handle())?;
            updater::spawn_auto_check(app.handle().clone());
            if show_window {
                tray::show_main(app.handle());
            }
            // Chuyển thông báo trạng thái từ luồng hook sang giao diện và icon khay.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                for status in rx {
                    // Phím bật/tắt gợi ý đổi cấu hình ngay trong hook: giữ bản ở đây khớp theo.
                    if let Ok(mut cfg) = handle.state::<AppState>().cfg.lock() {
                        cfg.suggest = status.suggest;
                    }
                    signal::publish(status.active);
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
        .build(tauri::generate_context!())
        .expect("không chạy được MingKey")
        .run(|_, event| {
            // Thoát (menu khay, đóng cửa sổ, mở lại bằng quyền admin): lưu thói quen gõ chưa kịp lưu.
            if let tauri::RunEvent::Exit = event {
                hook::save_habits_now();
                signal::exit();
            }
        });
}
