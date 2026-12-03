//! Nhận biết cửa sổ đang dùng: tên tiến trình và trạng thái toàn màn hình.

use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
use windows::core::PWSTR;

/// Tên file exe của cửa sổ, ví dụ "notepad.exe".
pub fn process_name(hwnd: HWND) -> Option<String> {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(handle);
        ok.ok()?;
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        full.rsplit('\\').next().map(str::to_owned)
    }
}

/// Windows báo có ứng dụng toàn màn hình: game Direct3D, hoặc chế độ "Busy"
/// (game/video toàn màn hình khác, trình chiếu...).
pub fn fullscreen_app_running() -> bool {
    match unsafe { SHQueryUserNotificationState() } {
        Ok(s) => s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_BUSY,
        Err(_) => false,
    }
}

/// Một ứng dụng đang có cửa sổ hiện trên màn hình.
#[derive(serde::Serialize, Clone, Debug)]
pub struct AppWindow {
    pub exe: String,
    pub title: String,
}

/// Các ứng dụng đang mở cửa sổ (mỗi exe một dòng), để chọn nhanh khi thêm game.
pub fn list_windows() -> Vec<AppWindow> {
    use windows::Win32::Foundation::LPARAM;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible,
    };
    use windows::core::BOOL;

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: lparam là con trỏ tới Vec do `list_windows` truyền vào.
        let out = unsafe { &mut *(lparam.0 as *mut Vec<AppWindow>) };
        unsafe {
            if IsWindowVisible(hwnd).as_bool() && GetWindowTextLengthW(hwnd) > 0 {
                let mut buf = [0u16; 256];
                let n = GetWindowTextW(hwnd, &mut buf) as usize;
                let title = String::from_utf16_lossy(&buf[..n]);
                if let Some(exe) = process_name(hwnd)
                    && !out.iter().any(|a| a.exe.eq_ignore_ascii_case(&exe))
                {
                    out.push(AppWindow { exe, title });
                }
            }
        }
        BOOL(1)
    }

    let mut out: Vec<AppWindow> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut out as *mut _ as isize));
    }
    out.retain(|a| !matches!(a.exe.to_ascii_lowercase().as_str(), "explorer.exe" | "textinputhost.exe" | "applicationframehost.exe" | "systemsettings.exe"));
    out.sort_by_key(|a| a.exe.to_ascii_lowercase());
    out
}
