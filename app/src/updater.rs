//! Tự cập nhật qua GitHub Releases (tauri-plugin-updater).
//!
//! App đọc `latest.json` của bản phát hành mới nhất. Nếu có phiên bản mới hơn thì
//! tải bộ cài về, kiểm tra chữ ký bằng khoá công khai trong `tauri.conf.json`,
//! chạy bộ cài ở chế độ "passive" (chỉ hiện thanh tiến trình) rồi mở lại app.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;

use crate::commands::AppState;

/// Lần kiểm tra đầu tiên sau khi mở app, rồi định kỳ.
const FIRST_CHECK: Duration = Duration::from_secs(15);
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// Đang trong game: bao lâu xem lại một lần để tự cập nhật.
const WAIT_GAME: Duration = Duration::from_secs(60);

/// Đang chơi game hoặc dùng ứng dụng toàn màn hình.
fn in_game() -> bool {
    matches!(crate::hook::status().reason.as_str(), "game" | "fullscreen")
}

/// Đang tải hoặc cài: không cho chạy hai lần cùng lúc.
static BUSY: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub notes: String,
}

/// Tiến trình gửi cho giao diện qua sự kiện "update-progress".
#[derive(Serialize, Clone, Debug)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Progress {
    Downloading { downloaded: u64, total: Option<u64> },
    Installing,
}

/// Có bản mới không. `Ok(None)` nghĩa là đang dùng bản mới nhất.
pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(friendly)?;
    Ok(update.map(|u| UpdateInfo {
        version: u.version.clone(),
        current: u.current_version.clone(),
        notes: u.body.clone().unwrap_or_default(),
    }))
}

/// Tải, kiểm tra chữ ký, cài bản mới rồi khởi động lại app.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("Đang cập nhật rồi".into());
    }
    // Bộ cài đóng app ngay, không qua sự kiện thoát: lưu thói quen gõ trước.
    crate::hook::save_habits_now();
    let result = download_and_install(app).await;
    BUSY.store(false, Ordering::SeqCst);
    result?;
    // Trên Windows bộ cài thường đã đóng app trước khi tới đây.
    app.restart()
}

async fn download_and_install(app: &AppHandle) -> Result<(), String> {
    let update = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(friendly)?
        .ok_or("Đang dùng bản mới nhất")?;

    let progress = app.clone();
    let done = app.clone();
    let mut downloaded = 0u64;
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = progress.emit("update-progress", Progress::Downloading { downloaded, total });
            },
            move || {
                let _ = done.emit("update-progress", Progress::Installing);
            },
        )
        .await
        .map_err(friendly)
}

/// Kiểm tra nền: báo giao diện khi có bản mới, tự cài nếu bật "Tự cập nhật".
pub fn spawn_auto_check(app: AppHandle) {
    std::thread::Builder::new()
        .name("mingkey-update".into())
        .spawn(move || {
            std::thread::sleep(FIRST_CHECK);
            loop {
                if let Ok(Some(info)) = tauri::async_runtime::block_on(check(&app)) {
                    let _ = app.emit("update-available", &info);
                    let auto = app.state::<AppState>().cfg.lock().map(|c| c.auto_update).unwrap_or(false);
                    if auto {
                        // Bộ cài đóng và mở lại MingKey: không làm giữa trận, đợi rời game / toàn màn hình.
                        while in_game() {
                            std::thread::sleep(WAIT_GAME);
                        }
                        if let Err(e) = tauri::async_runtime::block_on(install(&app)) {
                            eprintln!("Tự cập nhật thất bại: {e}");
                        }
                    }
                }
                std::thread::sleep(EVERY);
            }
        })
        .expect("tạo luồng cập nhật");
}

fn friendly(e: tauri_plugin_updater::Error) -> String {
    let s = e.to_string();
    if s.contains("Could not fetch a valid release JSON") || s.contains("404") {
        "Chưa có bản phát hành nào trên máy chủ cập nhật".into()
    } else if s.to_lowercase().contains("signature") {
        "Chữ ký bản cập nhật không hợp lệ, đã huỷ cài".into()
    } else {
        format!("Không kiểm tra được cập nhật: {s}")
    }
}
