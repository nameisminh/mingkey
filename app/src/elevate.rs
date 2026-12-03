//! Quyền admin: kiểm tra, chạy lại MingKey bằng quyền admin, chạy lệnh cần quyền admin.
//!
//! Vì sao cần: Windows không cho hook của tiến trình thường nhận phím khi cửa sổ đang dùng
//! chạy bằng quyền admin (game chạy admin, Task Manager...). Chạy MingKey bằng quyền admin
//! thì gõ được ở mọi nơi.

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcessToken, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
use windows::core::{HSTRING, PCWSTR, w};

/// Tham số đánh dấu MingKey vừa được chạy lại: chờ bản cũ thoát thay vì báo "đang chạy rồi".
pub const RESTART_FLAG: &str = "--restarted";

pub fn is_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut info = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut info as *mut _ as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && info.TokenIsElevated != 0
    }
}

/// Chạy `file args` bằng quyền admin (hiện hộp thoại UAC).
/// `wait`: chờ chạy xong và trả về mã thoát. Lỗi nếu người dùng bấm "Không".
pub fn run_elevated(file: &str, args: &str, wait: bool, show: bool) -> Result<u32, String> {
    let file = HSTRING::from(file);
    let args = HSTRING::from(args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        nShow: if show { SW_SHOWNORMAL.0 } else { SW_HIDE.0 },
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut info).map_err(|_| "Chưa được cấp quyền admin".to_string())?;
        let mut code = 0u32;
        if !info.hProcess.is_invalid() {
            if wait {
                WaitForSingleObject(info.hProcess, INFINITE);
                let _ = GetExitCodeProcess(info.hProcess, &mut code);
            }
            let _ = CloseHandle(info.hProcess);
        }
        Ok(code)
    }
}

/// Mở lại MingKey bằng quyền admin. Thành công thì tiến trình hiện tại phải thoát ngay.
pub fn relaunch_as_admin(tray: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let args = if tray { format!("{RESTART_FLAG} --tray") } else { RESTART_FLAG.to_string() };
    run_elevated(&exe.to_string_lossy(), &args, false, true).map(|_| ())
}
