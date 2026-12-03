//! Hook bàn phím cấp thấp (WH_KEYBOARD_LL) và gửi chữ bằng SendInput.
//!
//! Hook chạy trên một luồng riêng có vòng lặp message. Trạng thái nằm trong một
//! `Mutex` dùng chung để giao diện đổi cấu hình, bật/tắt ngay lúc đang chạy.
//! Hook chỉ `try_lock`: nếu khoá đang bận thì để phím đi qua, không bao giờ treo bàn phím.

use std::collections::HashSet;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use mingkey_engine::{Action, Engine};
use serde::Serialize;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, SendInput, VIRTUAL_KEY, VK_BACK, VK_CAPITAL, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT,
    LLKHF_INJECTED, MSG, SetWindowsHookExW, TranslateMessage, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_SYSKEYDOWN,
};

use crate::config::AppConfig;
use crate::foreground;
use crate::hotkey::{self, Detector, Hit, Mods};

/// Mã phím ảo chưa được gán (0xE8). Gửi phím này khi chuyển bằng tổ hợp có Alt/Win,
/// để lúc nhả Alt không mở menu cửa sổ và lúc nhả Win không bật menu Start.
const VK_NOOP: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

/// Kiểm tra lại cửa sổ đang dùng / toàn màn hình định kỳ, kể cả khi không gõ phím.
const POLL: Duration = Duration::from_millis(700);

/// Trạng thái gửi cho giao diện và icon khay.
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Status {
    /// Người dùng đang bật tiếng Việt.
    pub vietnamese: bool,
    /// Đang thực sự gõ tiếng Việt (bật và cửa sổ hiện tại không phải game).
    pub active: bool,
    /// Lý do tạm tắt: "", "game" hoặc "fullscreen".
    pub reason: String,
    /// Tên exe của cửa sổ đang dùng.
    pub app: String,
    /// Ứng dụng khác MingKey dùng gần nhất (để thêm nhanh vào danh sách game).
    pub last_app: String,
    pub hotkey: String,
}

struct State {
    cfg: AppConfig,
    engine: Engine,
    vietnamese: bool,
    toggle: Detector,
    /// Phím đang được giữ, để nhận ra auto-repeat và phím bổ trợ.
    held: HashSet<u32>,
    last_hwnd: isize,
    last_check: Instant,
    app: String,
    last_app: String,
    reason: &'static str,
    published: Status,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static EVENTS: OnceLock<Sender<Status>> = OnceLock::new();
static SELF_EXE: OnceLock<String> = OnceLock::new();

fn lock() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Cài hook trên luồng riêng. Mỗi khi trạng thái đổi, một `Status` được gửi vào `events`.
pub fn start(cfg: AppConfig, events: Sender<Status>) {
    let _ = EVENTS.set(events);
    let _ = SELF_EXE.set(
        std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default(),
    );
    *lock() = Some(State {
        engine: Engine::new(cfg.engine_config()),
        vietnamese: cfg.vietnamese,
        toggle: Detector::new(cfg.hotkey()),
        cfg,
        held: HashSet::new(),
        last_hwnd: 0,
        last_check: Instant::now() - POLL,
        app: String::new(),
        last_app: String::new(),
        reason: "",
        published: Status::default(),
    });

    std::thread::Builder::new()
        .name("mingkey-hook".into())
        .spawn(|| unsafe {
            let Ok(module) = GetModuleHandleW(None) else { return };
            if let Err(e) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), Some(module.into()), 0) {
                eprintln!("Không cài được hook bàn phím: {e}");
                return;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        })
        .expect("tạo luồng hook");

    std::thread::Builder::new()
        .name("mingkey-poll".into())
        .spawn(|| loop {
            if let Some(st) = lock().as_mut() {
                st.refresh_foreground(true);
            }
            std::thread::sleep(POLL);
        })
        .expect("tạo luồng theo dõi cửa sổ");
}

/// Áp cấu hình mới ngay lập tức (giữ nguyên trạng thái bật/tắt hiện tại).
pub fn apply_config(cfg: AppConfig) {
    if let Some(st) = lock().as_mut() {
        st.engine = Engine::new(cfg.engine_config());
        st.toggle = Detector::new(cfg.hotkey());
        st.cfg = cfg;
        st.refresh_foreground(true);
    }
}

pub fn set_vietnamese(on: bool) -> Status {
    let mut g = lock();
    let Some(st) = g.as_mut() else { return Status::default() };
    if st.vietnamese != on {
        st.flip();
    }
    st.status()
}

pub fn toggle() -> Status {
    let mut g = lock();
    let Some(st) = g.as_mut() else { return Status::default() };
    st.flip();
    st.status()
}

pub fn status() -> Status {
    lock().as_ref().map(State::status).unwrap_or_default()
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: với WH_KEYBOARD_LL, lparam luôn trỏ tới một KBDLLHOOKSTRUCT hợp lệ.
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let swallow = match STATE.try_lock() {
            Ok(mut g) => g.as_mut().is_some_and(|st| st.handle(kb, wparam.0 as u32)),
            Err(_) => false,
        };
        if swallow {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn caps_lock_on() -> bool {
    (unsafe { GetKeyState(VK_CAPITAL.0 as i32) }) & 1 != 0
}

impl State {
    fn status(&self) -> Status {
        Status {
            vietnamese: self.vietnamese,
            active: self.vietnamese && self.reason.is_empty(),
            reason: self.reason.into(),
            app: self.app.clone(),
            last_app: self.last_app.clone(),
            hotkey: self.toggle.hotkey.to_string(),
        }
    }

    /// Gửi trạng thái cho giao diện nếu có thay đổi.
    fn publish(&mut self) {
        let s = self.status();
        if s != self.published {
            if let Some(tx) = EVENTS.get() {
                let _ = tx.send(s.clone());
            }
            self.published = s;
        }
    }

    /// Trả về `true` nếu phím gốc phải bị chặn.
    fn handle(&mut self, kb: &KBDLLHOOKSTRUCT, msg: u32) -> bool {
        // Phím do chính chúng ta (hoặc chương trình khác) gửi bằng SendInput.
        if kb.flags.contains(LLKHF_INJECTED) {
            return false;
        }
        let vk = kb.vkCode;
        let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let repeat = if down {
            !self.held.insert(vk)
        } else {
            self.held.remove(&vk);
            false
        };
        // Tự theo dõi phím bổ trợ từ chính các sự kiện hook (GetKeyState trong hook
        // cấp thấp có thể chậm một nhịp).
        let mods = Mods::from_held(|k| self.held.contains(&k));

        // Phím chuyển Anh/Việt (toggle_key trong config).
        let was_armed = self.toggle.armed();
        match self.toggle.on_event(vk, down, repeat, mods) {
            Hit::ToggleSwallow => {
                self.flip();
                if mods.alt || mods.win {
                    send_noop();
                }
                return true;
            }
            Hit::Swallow => return true,
            Hit::Toggle => {
                self.flip();
                return false;
            }
            Hit::None => {
                // Vừa nhấn đủ tổ hợp có Alt/Win: chèn phím trống trước khi nhả.
                if !was_armed && self.toggle.armed() && (mods.alt || mods.win) {
                    send_noop();
                }
            }
        }
        if !down {
            return false;
        }

        self.refresh_foreground(false);
        if !self.vietnamese || !self.reason.is_empty() {
            self.engine.reset();
            return false;
        }
        if hotkey::is_modifier(vk) || vk == VK_CAPITAL.0 as u32 {
            return false;
        }
        // Đang giữ phím (WASD trong game) → để đi thẳng, không thêm dấu.
        if repeat && self.cfg.pass_held_keys {
            self.engine.reset();
            return false;
        }
        // Phím tắt (Ctrl+C, Alt+Tab, Win+...) không phải là gõ chữ.
        if mods.ctrl || mods.alt || mods.win {
            self.engine.reset();
            return false;
        }
        if vk == VK_BACK.0 as u32 {
            self.engine.on_backspace();
            return false;
        }
        let c = match vk {
            0x41..=0x5A => {
                let c = char::from(vk as u8);
                if mods.shift ^ caps_lock_on() { c } else { c.to_ascii_lowercase() }
            }
            // Dấu cách: kết thúc từ, có thể kích hoạt gõ tắt.
            v if v == VK_SPACE.0 as u32 => ' ',
            // Số, dấu câu, mũi tên, Enter... → kết thúc từ.
            _ => {
                self.engine.reset();
                return false;
            }
        };
        match self.engine.on_char(c) {
            Action::Pass => false,
            Action::Replace { backspaces, text } => {
                send_replace(backspaces, &text);
                true
            }
        }
    }

    fn flip(&mut self) {
        self.vietnamese = !self.vietnamese;
        self.engine.reset();
        self.publish();
    }

    /// Xem lại cửa sổ đang dùng: có phải game, có đang toàn màn hình không.
    /// `force = false` chỉ kiểm tra khi đổi cửa sổ hoặc đã quá `POLL`.
    fn refresh_foreground(&mut self, force: bool) {
        let hwnd = unsafe { GetForegroundWindow() };
        let changed = hwnd.0 as isize != self.last_hwnd;
        if !(force || changed || self.last_check.elapsed() >= POLL) {
            return;
        }
        if changed {
            self.engine.reset();
            self.last_hwnd = hwnd.0 as isize;
        }
        self.last_check = Instant::now();
        let exe = foreground::process_name(hwnd).unwrap_or_default();
        let is_self = SELF_EXE.get().is_some_and(|s| s.eq_ignore_ascii_case(&exe));
        if !exe.is_empty() && !is_self && !exe.eq_ignore_ascii_case("explorer.exe") {
            self.last_app = exe.clone();
        }
        self.reason = if self.cfg.is_game(&exe) {
            "game"
        } else if self.cfg.auto_off_fullscreen && !is_self && foreground::fullscreen_app_running() {
            "fullscreen"
        } else {
            ""
        };
        self.app = exe;
        self.publish();
    }
}

fn key_input(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

/// Xoá `backspaces` ký tự rồi gõ `text` (Unicode, không phụ thuộc bảng mã).
fn send_replace(backspaces: usize, text: &str) {
    let mut inputs = Vec::with_capacity(backspaces * 2 + text.len() * 2);
    for _ in 0..backspaces {
        inputs.push(key_input(VK_BACK, 0, Default::default()));
        inputs.push(key_input(VK_BACK, 0, KEYEVENTF_KEYUP));
    }
    for unit in text.encode_utf16() {
        inputs.push(key_input(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE));
        inputs.push(key_input(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
    }
    unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
}

/// Gửi một phím trống để Windows không coi lần nhả Alt/Win là "nhấn Alt/Win một mình".
fn send_noop() {
    let inputs = [key_input(VK_NOOP, 0, Default::default()), key_input(VK_NOOP, 0, KEYEVENTF_KEYUP)];
    unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
}
