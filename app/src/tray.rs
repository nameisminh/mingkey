//! Icon khay hệ thống: V (xanh) khi đang gõ tiếng Việt, E (xám) khi tiếng Anh
//! hoặc đang tạm tắt vì game. Bấm trái để chuyển, bấm phải để mở menu.

use std::sync::OnceLock;

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::hook::{self, Status};

const TRAY_ID: &str = "main";
const ICON_VI: &[u8] = include_bytes!("../icons/tray-vi.png");
const ICON_EN: &[u8] = include_bytes!("../icons/tray-en.png");

/// Mục "Gợi ý từ" trong menu, để đánh dấu theo trạng thái.
static SUGGEST_ITEM: OnceLock<CheckMenuItem<Wry>> = OnceLock::new();

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let status = hook::status();
    let toggle = MenuItem::with_id(app, "toggle", "Chuyển Anh / Việt", true, None::<&str>)?;
    let suggest = CheckMenuItem::with_id(app, "suggest", "Gợi ý từ", true, status.suggest, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Mở MingKey", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&toggle, &suggest, &open, &sep, &quit])?;
    let _ = SUGGEST_ITEM.set(suggest);

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon_for(&status))
        .tooltip(tooltip_for(&status))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "toggle" => toggle_and_notify(app),
            // Trạng thái mới tự đi qua kênh status (cập nhật dấu tick, giao diện, cấu hình).
            "suggest" => hook::toggle_suggest(),
            "open" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => {
                toggle_and_notify(tray.app_handle())
            }
            TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => show_main(tray.app_handle()),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

fn toggle_and_notify(app: &AppHandle) {
    let s = hook::toggle();
    update(app, &s);
    let _ = app.emit("status", &s);
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn icon_for(s: &Status) -> Image<'static> {
    let bytes = if s.active { ICON_VI } else { ICON_EN };
    Image::from_bytes(bytes).expect("icon PNG hợp lệ")
}

fn tooltip_for(s: &Status) -> String {
    let mode = match (s.vietnamese, s.reason.as_str()) {
        (_, "game" | "fullscreen") if s.active => "Tiếng Việt trong khung chat game".to_string(),
        (false, _) => "Tiếng Anh".to_string(),
        (true, "game") => format!("Tạm tắt: {} là game", s.app),
        (true, "fullscreen") => "Tạm tắt: đang toàn màn hình".to_string(),
        (true, _) => "Tiếng Việt".to_string(),
    };
    format!("MingKey · {mode} · {}", s.hotkey)
}

pub fn update(app: &AppHandle, s: &Status) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_icon(Some(icon_for(s)));
        let _ = tray.set_tooltip(Some(tooltip_for(s)));
    }
    if let Some(item) = SUGGEST_ITEM.get() {
        let _ = item.set_checked(s.suggest);
    }
}
