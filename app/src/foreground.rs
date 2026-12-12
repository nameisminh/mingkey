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

/// Bàn phím của cửa sổ đang là ngôn ngữ khác tiếng Anh (bộ gõ Nhật, Trung, Hàn,
/// bàn phím tiếng Việt của Microsoft...). Không biết thì coi như tiếng Anh.
pub fn non_english_layout(hwnd: HWND) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
    let tid = unsafe { GetWindowThreadProcessId(hwnd, None) };
    if tid == 0 {
        return false;
    }
    let lang = unsafe { GetKeyboardLayout(tid) }.0 as usize & 0xFFFF;
    const LANG_ENGLISH: usize = 0x09;
    lang != 0 && lang & 0x3FF != LANG_ENGLISH
}

/// Trong trình duyệt Chromium, bàn phím đang ở trong nội dung trang web (không phải thanh địa chỉ).
/// Nội dung trang nằm trong cửa sổ con `Chrome_RenderWidgetHostHWND`; thanh địa chỉ thì không.
pub fn focus_in_web_content(hwnd: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GUITHREADINFO, GetClassNameW, GetGUIThreadInfo};
    let tid = unsafe { GetWindowThreadProcessId(hwnd, None) };
    let mut info = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    if tid == 0 || unsafe { GetGUIThreadInfo(tid, &mut info) }.is_err() || info.hwndFocus.0.is_null() {
        return false;
    }
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(info.hwndFocus, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n]) == "Chrome_RenderWidgetHostHWND"
}

/// Ô đang nhập là ô mật khẩu kiểu Win32 (Edit có ES_PASSWORD). Nhanh, gọi được trong hook.
pub fn focus_is_win32_password(hwnd: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        GUITHREADINFO, GWL_STYLE, GetClassNameW, GetGUIThreadInfo, GetWindowLongW,
    };
    const ES_PASSWORD: u32 = 0x20;
    let tid = unsafe { GetWindowThreadProcessId(hwnd, None) };
    let mut info = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    if tid == 0 || unsafe { GetGUIThreadInfo(tid, &mut info) }.is_err() || info.hwndFocus.0.is_null() {
        return false;
    }
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(info.hwndFocus, &mut buf) } as usize;
    let class = String::from_utf16_lossy(&buf[..n]).to_ascii_lowercase();
    let style = unsafe { GetWindowLongW(info.hwndFocus, GWL_STYLE) } as u32;
    class.contains("edit") && style & ES_PASSWORD != 0
}

/// UI Automation cho luồng đang gọi (để hỏi ô mật khẩu trong trình duyệt, ứng dụng WPF/UWP...).
pub fn uia() -> Option<windows::Win32::UI::Accessibility::IUIAutomation> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    use windows::Win32::UI::Accessibility::CUIAutomation;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
    }
}

/// Ô đang nhập là ô mật khẩu (theo UI Automation). Có thể mất vài mili giây: không gọi trong hook.
pub fn focus_is_password(uia: &windows::Win32::UI::Accessibility::IUIAutomation) -> bool {
    unsafe { uia.GetFocusedElement().and_then(|e| e.CurrentIsPassword()).is_ok_and(|b| b.as_bool()) }
}

/// Tiêu đề cửa sổ (trình duyệt: tên tab đang mở).
pub fn window_title(hwnd: HWND) -> String {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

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

/// Cửa sổ phủ kín màn hình và không có thanh tiêu đề: kiểu "Borderless / Windowed fullscreen"
/// mà Valorant, Liên Minh và phần lớn game FPS dùng (Windows không báo đây là toàn màn hình).
/// Cửa sổ phóng to bình thường vẫn có thanh tiêu đề nên không bị tính.
pub fn borderless_fullscreen(hwnd: HWND) -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetClassNameW, GetShellWindow, GetWindowLongW, GetWindowRect, WS_CAPTION,
    };

    if hwnd.0.is_null() || hwnd == unsafe { GetShellWindow() } {
        return false;
    }
    // Màn hình nền và thanh tác vụ.
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    let class = String::from_utf16_lossy(&buf[..n]);
    if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
        return false;
    }
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    if style & WS_CAPTION.0 == WS_CAPTION.0 {
        return false;
    }
    let mut r = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut r) }.is_err() {
        return false;
    }
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let mon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    if !unsafe { GetMonitorInfoW(mon, &mut mi) }.as_bool() {
        return false;
    }
    let m = mi.rcMonitor;
    r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
}

/// Cửa sổ do một engine game vẽ (Unity, Unreal, Source, CryEngine, SDL, GLFW, LWJGL),
/// nhận ra qua tên lớp cửa sổ, kể cả khi game chạy cửa sổ hoặc không có trong danh sách game.
/// Những cửa sổ này không có ô nhập chữ của Windows: Tab, chữ cái là phím chơi game.
pub fn game_window(hwnd: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetClassNameW;
    if hwnd.0.is_null() {
        return false;
    }
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    game_class(&String::from_utf16_lossy(&buf[..n]))
}

/// Tên lớp cửa sổ của các engine game phổ biến.
pub fn game_class(class: &str) -> bool {
    matches!(
        class,
        "UnityWndClass" | "UnrealWindow" | "Valve001" | "SDL_app" | "GLFW30" | "LWJGL" | "CryENGINE" | "LaunchUnrealUWindowsClient" | "POEWindowClass"
    )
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

#[cfg(test)]
mod tests {
    use super::game_class;

    #[test]
    fn engine_windows_are_games() {
        for class in ["UnityWndClass", "UnrealWindow", "Valve001", "SDL_app", "GLFW30", "LWJGL", "CryENGINE", "POEWindowClass"] {
            assert!(game_class(class), "{class}");
        }
    }

    #[test]
    fn ordinary_windows_are_not_games() {
        for class in ["Chrome_WidgetWin_1", "Notepad", "MozillaWindowClass", "CASCADIA_HOSTING_WINDOW_CLASS", "XLMAIN", ""] {
            assert!(!game_class(class), "{class}");
        }
    }
}
