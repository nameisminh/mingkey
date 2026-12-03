//! Khởi động cùng Windows, hai cách:
//! - Quyền thường: giá trị "MingKey" trong HKCU\Software\Microsoft\Windows\CurrentVersion\Run.
//! - Quyền admin: tác vụ "MingKey" trong Task Scheduler, chạy với quyền cao nhất khi đăng nhập
//!   (không hiện hộp thoại UAC mỗi lần mở máy). Tạo / xoá tác vụ cần quyền admin một lần.

use std::os::windows::process::CommandExt;
use std::process::Command;

use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, REG_SZ,
};
use windows::core::w;

use crate::elevate;

const RUN_KEY: windows::core::PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const VALUE: windows::core::PCWSTR = w!("MingKey");
const TASK: &str = "MingKey";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn is_enabled() -> bool {
    run_value_exists() || task_exists()
}

/// Bật/tắt khởi động cùng Windows. `admin`: khởi động bằng quyền admin.
pub fn set_enabled(on: bool, admin: bool) -> Result<(), String> {
    if on && admin {
        create_task()?;
        delete_run_value()
    } else {
        if task_exists() {
            delete_task()?;
        }
        if on { set_run_value() } else { delete_run_value() }
    }
}

fn run_value_exists() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE, RRF_RT_REG_SZ, None, None, None) }.is_ok()
}

fn set_run_value() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Chạy ẩn xuống khay khi khởi động cùng Windows.
    let cmd: Vec<u16> = format!("\"{}\" --tray", exe.display()).encode_utf16().chain([0]).collect();
    unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE, REG_SZ.0, Some(cmd.as_ptr().cast()), (cmd.len() * 2) as u32)
            .ok()
            .map_err(|e| e.to_string())
    }
}

fn delete_run_value() -> Result<(), String> {
    if !run_value_exists() {
        return Ok(());
    }
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE) }.ok().map_err(|e| e.to_string())
}

fn task_exists() -> bool {
    Command::new("schtasks")
        .args(["/Query", "/TN", TASK])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Chạy schtasks; nếu chưa có quyền admin thì xin quyền (hiện UAC).
fn schtasks(args: &str) -> Result<(), String> {
    let code = if elevate::is_elevated() {
        Command::new("schtasks")
            .raw_arg(args)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| e.to_string())?
            .code()
            .unwrap_or(1) as u32
    } else {
        elevate::run_elevated("schtasks.exe", args, true, false)?
    };
    if code == 0 { Ok(()) } else { Err(format!("schtasks lỗi (mã {code})")) }
}

fn delete_task() -> Result<(), String> {
    schtasks(&format!("/Delete /TN {TASK} /F"))
}

fn create_task() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let user = format!(
        "{}\\{}",
        std::env::var("USERDOMAIN").unwrap_or_default(),
        std::env::var("USERNAME").unwrap_or_default()
    );
    let xml = task_xml(&exe.to_string_lossy(), &user);
    let path = std::env::temp_dir().join("mingkey-task.xml");
    // schtasks đọc XML dạng UTF-16 có BOM.
    let bytes: Vec<u8> = std::iter::once(0xFEFF_u16)
        .chain(xml.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    let result = schtasks(&format!("/Create /TN {TASK} /XML \"{}\" /F", path.display()));
    let _ = std::fs::remove_file(&path);
    result
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Tác vụ chạy khi đăng nhập, quyền cao nhất, không giới hạn thời gian, vẫn chạy khi dùng pin,
/// độ ưu tiên bình thường (mặc định của Task Scheduler là thấp, làm bộ gõ trễ phím).
fn task_xml(exe: &str, user: &str) -> String {
    let exe = xml_escape(exe);
    let user = xml_escape(user);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>MingKey - bộ gõ tiếng Việt</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals>
    <Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>--tray</Arguments></Exec></Actions>
</Task>
"#
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn task_xml_escapes_paths() {
        let x = super::task_xml(r"C:\A & B\mingkey.exe", r"PC\ming");
        assert!(x.contains(r"<Command>C:\A &amp; B\mingkey.exe</Command>"));
        assert!(x.contains("<RunLevel>HighestAvailable</RunLevel>"));
    }
}
