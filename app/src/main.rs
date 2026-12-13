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

/// Số lần tự mở lại tối đa khi khởi động cùng Windows bị lỗi.
const MAX_RETRY: u32 = 5;

/// Ghi một dòng vào `%APPDATA%\mingkey\crash.log` (bản release không có console để xem lỗi).
fn log_crash(text: &str) {
    use std::io::Write;
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let line = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} v{} {}\n",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, env!("CARGO_PKG_VERSION"), text
    );
    let path = AppConfig::path().with_file_name("crash.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// Lỗi làm MingKey dừng: ghi vào crash.log. Lúc vừa đăng nhập Windows chưa sẵn sàng hẳn
/// (WebView2, thanh tác vụ...), nên khi đang tự khởi động (`--tray`) thì đợi vài giây rồi
/// mở lại chính nó, tối đa `MAX_RETRY` lần, thay vì để người dùng không có bộ gõ.
fn install_panic_hook(args: &[String]) {
    let autostart = args.iter().any(|a| a == "--tray");
    let retry: u32 = args.iter().find_map(|a| a.strip_prefix("--retry=")?.parse().ok()).unwrap_or(0);
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let main_thread = std::thread::current().name() == Some("main");
        log_crash(&format!("lỗi{}: {info}", if retry > 0 { format!(" (lần mở lại {retry})") } else { String::new() }));
        if autostart && main_thread && retry < MAX_RETRY {
            std::thread::sleep(std::time::Duration::from_secs(3));
            if let Ok(exe) = std::env::current_exe() {
                let next = format!("--retry={}", retry + 1);
                let spawned = std::process::Command::new(exe).args([elevate::RESTART_FLAG, "--tray", &next]).spawn();
                log_crash(&format!("tự mở lại ({next}): {}", if spawned.is_ok() { "ok" } else { "không được" }));
            }
        }
        default(info);
    }));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    install_panic_hook(&args);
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
