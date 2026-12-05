//! Phát trạng thái V/E cho ứng dụng khác (vd. Dynamic Island).
//!
//! Hai cách đọc:
//! - Hỏi ngay: `FindWindowW("MingKey.Mode", null)` rồi `GetWindowTextW`: "V" (đang gõ tiếng Việt)
//!   hoặc "E". Không tìm thấy cửa sổ = MingKey không chạy.
//! - Nghe thay đổi: `RegisterWindowMessageW("MingKey.Mode")`; mỗi khi đổi chế độ MingKey gửi
//!   tin nhắn này tới mọi cửa sổ cấp cao nhất (HWND_BROADCAST) với wParam = 1 (V) hoặc 0 (E).
//!   Khi MingKey thoát thì gửi wParam = 2.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const NAME: PCWSTR = w!("MingKey.Mode");

/// Cửa sổ ẩn mang trạng thái (lưu dạng isize vì HWND không Send).
static WINDOW: OnceLock<isize> = OnceLock::new();
/// Chế độ đã báo gần nhất (0 = E, 1 = V, 9 = chưa báo): chỉ broadcast khi thật sự đổi.
static LAST: AtomicU8 = AtomicU8::new(9);

fn message() -> u32 {
    unsafe { RegisterWindowMessageW(NAME) }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Tạo cửa sổ ẩn trên luồng riêng (có vòng nhận tin nhắn để không làm treo ai broadcast tới).
pub fn start(vietnamese: bool) {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            lpszClassName: NAME,
            ..Default::default()
        };
        RegisterClassW(&class);
        let title = if vietnamese { w!("V") } else { w!("E") };
        // Cửa sổ cấp cao nhất nhưng không hiện (cửa sổ message-only không nhận được FindWindow/broadcast ổn định).
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            NAME,
            title,
            WS_POPUP,
            0, 0, 0, 0,
            None, None, Some(instance.into()), None,
        );
        let _ = tx.send(hwnd.as_ref().map(|h| h.0 as isize).ok());
        if hwnd.is_err() {
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
    if let Ok(Some(h)) = rx.recv() {
        let _ = WINDOW.set(h);
    }
}

/// Cập nhật chữ trên cửa sổ và báo cho mọi cửa sổ biết chế độ mới.
pub fn publish(vietnamese: bool) {
    let Some(&h) = WINDOW.get() else { return };
    if LAST.swap(vietnamese as u8, Ordering::Relaxed) == vietnamese as u8 {
        return;
    }
    unsafe {
        let title = if vietnamese { w!("V") } else { w!("E") };
        let _ = SetWindowTextW(HWND(h as _), title);
        let _ = PostMessageW(Some(HWND_BROADCAST), message(), WPARAM(vietnamese as usize), LPARAM(0));
    }
}

/// Báo MingKey sắp thoát.
pub fn exit() {
    unsafe {
        let _ = PostMessageW(Some(HWND_BROADCAST), message(), WPARAM(2), LPARAM(0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Đọc trạng thái đúng như một ứng dụng bên ngoài sẽ làm.
    fn read() -> String {
        unsafe {
            let hwnd = FindWindowW(NAME, PCWSTR::null()).expect("không thấy cửa sổ MingKey.Mode");
            let mut buf = [0u16; 8];
            let n = GetWindowTextW(hwnd, &mut buf) as usize;
            String::from_utf16_lossy(&buf[..n])
        }
    }

    #[test]
    fn others_can_read_mode() {
        start(true);
        assert_eq!(read(), "V");
        publish(false);
        assert_eq!(read(), "E");
        publish(true);
        assert_eq!(read(), "V");
    }
}
