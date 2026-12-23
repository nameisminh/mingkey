//! Hook bàn phím cấp thấp (WH_KEYBOARD_LL) và gửi chữ bằng SendInput.
//!
//! Hook chạy trên một luồng riêng có vòng lặp message. Trạng thái nằm trong một
//! `Mutex` dùng chung để giao diện đổi cấu hình, bật/tắt ngay lúc đang chạy.
//!
//! Nguyên tắc để không bao giờ lệch hay kẹt phím:
//! - Hook **chờ** khoá thay vì bỏ qua phím. Không ai được giữ khoá lâu: việc chậm
//!   (hỏi Windows về toàn màn hình, tên tiến trình) làm *ngoài* khoá.
//! - Một cờ chống gọi lồng nhau (`IN_HOOK`) để không bao giờ tự khoá chính mình.
//! - Tập phím đang giữ tự sửa: phím mà Windows báo đã nhả thì bỏ khỏi tập.
//!
//! Trong game: tiếng Việt tắt khi đang chơi, chỉ bật trong khung chat (Enter / phím chuyển).
//! Nếu bật `unhook_in_game`, hook được **gỡ hẳn** khi ở trong game: game và
//! anti-cheat (Vanguard, EAC...) không thấy hook nào, không có phím nào bị chặn hay gửi giả.
//! Rời game thì luồng theo dõi cửa sổ gắn hook lại.

use std::cell::Cell;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use mingkey_engine::{Action, Engine, Habits, Suggestions, Typos};
use serde::Serialize;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, SendInput, VIRTUAL_KEY, VK_BACK, VK_CAPITAL, VK_ESCAPE, VK_RETURN, VK_SPACE, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT,
    LLKHF_EXTENDED, LLKHF_INJECTED, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
    TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_APP, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_MBUTTONDOWN, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_XBUTTONDOWN,
};

use crate::config::{AppConfig, AppModes, Autocomplete, web_spreadsheet};
use crate::foreground;
use crate::hotkey::{self, Detector, Hit, Mods};
use crate::popup;

/// Mã phím ảo chưa được gán (0xE8). Gửi phím này khi chuyển bằng tổ hợp có Alt/Win,
/// để lúc nhả Alt không mở menu cửa sổ và lúc nhả Win không bật menu Start.
const VK_NOOP: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

/// Chu kỳ kiểm tra cửa sổ đang dùng / toàn màn hình, kể cả khi không gõ phím.
const POLL: Duration = Duration::from_millis(300);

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
    /// Hộp gợi ý từ đang bật (đổi được bằng phím bật/tắt gợi ý).
    pub suggest: bool,
}

struct State {
    cfg: AppConfig,
    engine: Engine,
    vietnamese: bool,
    toggle: Detector,
    /// Phím đang được giữ, để nhận ra auto-repeat và phím bổ trợ.
    held: HashSet<u32>,
    last_hwnd: isize,
    app: String,
    last_app: String,
    /// Kết quả kiểm tra toàn màn hình gần nhất (do luồng theo dõi cập nhật).
    fullscreen: bool,
    /// Cửa sổ đang dùng là cửa sổ của engine game (Unity, Unreal, SDL...), kể cả game chạy cửa sổ.
    game_window: bool,
    reason: &'static str,
    /// Trong game: đang mở khung chat, gõ tiếng Việt.
    game_chat: bool,
    last_chat_key: Instant,
    /// Phím phục hồi từ (nếu có đặt).
    restore: Option<Detector>,
    /// Phím bật/tắt gợi ý (nếu có đặt).
    suggest_key: Option<Detector>,
    /// Đã bấm phím phục hồi, chờ nhả hết Ctrl/Alt/Shift/Win rồi mới gửi
    /// (gửi Backspace khi Ctrl còn giữ sẽ thành Ctrl+Backspace, xoá cả từ).
    pending_restore: bool,
    /// Bàn phím của cửa sổ đang dùng không phải tiếng Anh (do luồng theo dõi cập nhật).
    layout_other: bool,
    /// Chế độ Anh/Việt đã dùng ở từng ứng dụng.
    modes: AppModes,
    published: Status,
    /// Gợi ý đang hiện trên màn hình.
    shown: Suggestions,
    /// Ô đang nhập là ô mật khẩu (luồng theo dõi hỏi UI Automation): không gợi ý, không học.
    password: bool,
    /// Lần gõ phím gần nhất, để chỉ hỏi ô mật khẩu khi đang gõ.
    last_key: Instant,
    /// Từ đang gõ bắt đầu ngay sau một chữ số (giờ, số đo: "1h30").
    after_digit: bool,
    /// Đang gõ địa chỉ có @ (email, tên người dùng): không gợi ý cho tới dấu cách.
    in_email: bool,
}

/// Số gợi ý hiện cùng lúc.
const SUGGEST_COUNT: usize = 5;

fn habits_path() -> std::path::PathBuf {
    AppConfig::path().with_file_name("habits.txt")
}

fn load_habits() -> (Habits, Typos) {
    let text = std::fs::read_to_string(habits_path()).unwrap_or_default();
    (Habits::from_text(&text), Typos::from_text(&text))
}

fn save_habits(text: String) {
    let _ = std::fs::write(habits_path(), text);
}

fn restore_detector(cfg: &AppConfig) -> Option<Detector> {
    cfg.restore_hotkey().and_then(Result::ok).map(Detector::new)
}

fn suggest_detector(cfg: &AppConfig) -> Option<Detector> {
    cfg.suggest_hotkey().and_then(Result::ok).map(Detector::new)
}

/// Bật chat trong game mà không gõ gì quá lâu thì tự tắt.
const CHAT_IDLE: Duration = Duration::from_secs(15);

static STATE: Mutex<Option<State>> = Mutex::new(None);
static EVENTS: OnceLock<Sender<Status>> = OnceLock::new();
static SELF_EXE: OnceLock<String> = OnceLock::new();

/// Có muốn gắn hook không (false khi đang ở trong game / toàn màn hình).
static WANT_HOOK: AtomicBool = AtomicBool::new(true);
/// Id luồng hook, để đánh thức nó gắn / gỡ hook.
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
/// Message đánh thức luồng hook: đọc `WANT_HOOK` rồi gắn hoặc gỡ.
const WM_SYNC_HOOK: u32 = WM_APP + 1;

thread_local! {
    /// Đang ở trong hook trên luồng này: lần gọi lồng nhau thì để phím đi qua.
    static IN_HOOK: Cell<bool> = const { Cell::new(false) };
    /// Hook đang gắn (chỉ dùng trên luồng hook).
    static HOOK: Cell<Option<HHOOK>> = const { Cell::new(None) };
    /// Hook chuột đang gắn (chỉ dùng trên luồng hook).
    static MOUSE_HOOK: Cell<Option<HHOOK>> = const { Cell::new(None) };
}

/// Vừa bấm chuột: con trỏ soạn thảo có thể đã chuyển chỗ, từ đang gõ không còn đúng.
/// Hook chuột chỉ bật cờ này (không khoá gì, không chặn gì); hook phím đọc và bắt đầu từ mới.
static CLICKED: AtomicBool = AtomicBool::new(false);

/// Gắn hoặc gỡ hook cho khớp với `WANT_HOOK`. Chỉ gọi trên luồng hook.
fn sync_hook() {
    let want = WANT_HOOK.load(Ordering::SeqCst);
    match (want, HOOK.get()) {
        (true, None) => unsafe {
            let Ok(module) = GetModuleHandleW(None) else { return };
            match SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), Some(module.into()), 0) {
                Ok(h) => HOOK.set(Some(h)),
                Err(e) => eprintln!("Không cài được hook bàn phím: {e}"),
            }
            match SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), Some(module.into()), 0) {
                Ok(h) => MOUSE_HOOK.set(Some(h)),
                Err(e) => eprintln!("Không cài được hook chuột: {e}"),
            }
        },
        (false, Some(h)) => {
            let _ = unsafe { UnhookWindowsHookEx(h) };
            HOOK.set(None);
            if let Some(m) = MOUSE_HOOK.take() {
                let _ = unsafe { UnhookWindowsHookEx(m) };
            }
        }
        _ => {}
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32
        && matches!(wparam.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN)
    {
        CLICKED.store(true, Ordering::Relaxed);
        popup::hide();
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Đặt trạng thái hook mong muốn. Trả về `true` nếu có thay đổi.
fn want_hook(want: bool) -> bool {
    if WANT_HOOK.swap(want, Ordering::SeqCst) == want {
        return false;
    }
    let tid = HOOK_THREAD.load(Ordering::SeqCst);
    if tid != 0 {
        let _ = unsafe { PostThreadMessageW(tid, WM_SYNC_HOOK, WPARAM(0), LPARAM(0)) };
    }
    true
}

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
    let (habits, typos) = load_habits();
    let mut engine = Engine::new(cfg.engine_config());
    engine.typos = typos;
    engine.habits = habits;
    *lock() = Some(State {
        engine,
        vietnamese: cfg.vietnamese,
        toggle: Detector::new(cfg.hotkey()),
        restore: restore_detector(&cfg),
        suggest_key: suggest_detector(&cfg),
        cfg,
        held: HashSet::new(),
        last_hwnd: 0,
        app: String::new(),
        last_app: String::new(),
        fullscreen: false,
        game_window: false,
        reason: "",
        game_chat: false,
        last_chat_key: Instant::now(),
        pending_restore: false,
        layout_other: false,
        modes: AppModes::load(),
        published: Status::default(),
        shown: Suggestions::default(),
        password: false,
        last_key: Instant::now(),
        after_digit: false,
        in_email: false,
    });
    popup::start();
    std::thread::spawn(mingkey_engine::warm_up);

    std::thread::Builder::new()
        .name("mingkey-hook".into())
        .spawn(|| unsafe {
            let mut msg = MSG::default();
            // Tạo hàng đợi message trước khi cho luồng khác gửi tới, để không lỡ lời gọi nào.
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
            HOOK_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
            sync_hook();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.hwnd.0.is_null() && msg.message == WM_SYNC_HOOK {
                    sync_hook();
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        })
        .expect("tạo luồng hook");

    std::thread::Builder::new()
        .name("mingkey-poll".into())
        .spawn(|| {
            let uia = foreground::uia();
            for tick in (0u32..).cycle() {
                // Hỏi Windows ngoài khoá (có thể mất vài mili giây), rồi chỉ khoá để ghi kết quả.
                let hwnd = unsafe { GetForegroundWindow() };
                let exe = foreground::process_name(hwnd).unwrap_or_default();
                let fullscreen = foreground::fullscreen_app_running() || foreground::borderless_fullscreen(hwnd);
                let layout_other = foreground::non_english_layout(hwnd);
                // Ô mật khẩu: chỉ hỏi khi vừa gõ phím và gợi ý / học đang bật (hỏi UI Automation tốn công cho ứng dụng kia).
                let check_pw = lock().as_ref().is_some_and(State::wants_password_check);
                let password = check_pw && uia.as_ref().is_some_and(foreground::focus_is_password);
                if let Some(st) = lock().as_mut() {
                    st.fullscreen = fullscreen;
                    st.layout_other = layout_other;
                    st.set_foreground(hwnd, exe);
                    if check_pw {
                        st.set_password(password);
                    }
                }
                // Lưu thói quen gõ khoảng nửa phút một lần nếu có thay đổi (ghi file ngoài khoá).
                if tick % 100 == 99 {
                    save_habits_now();
                }
                std::thread::sleep(POLL);
            }
        })
        .expect("tạo luồng theo dõi cửa sổ");
}

/// Áp cấu hình mới ngay lập tức (giữ nguyên trạng thái bật/tắt hiện tại).
pub fn apply_config(cfg: AppConfig) {
    if let Some(st) = lock().as_mut() {
        // Giữ thói quen và lỗi gõ đã học khi dựng lại engine theo cấu hình mới.
        let habits = std::mem::take(&mut st.engine.habits);
        let typos = std::mem::take(&mut st.engine.typos);
        st.engine = Engine::new(cfg.engine_config());
        st.engine.typos = typos;
        st.engine.habits = habits;
        st.toggle = Detector::new(cfg.hotkey());
        st.restore = restore_detector(&cfg);
        st.suggest_key = suggest_detector(&cfg);
        st.cfg = cfg;
        st.sync_english();
        st.shown = Suggestions::default();
        popup::hide();
        st.update_reason();
        st.publish();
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

/// Bật/tắt hộp gợi ý (menu khay). Trạng thái mới đi qua kênh `events` như mọi thay đổi khác.
pub fn toggle_suggest() {
    if let Some(st) = lock().as_mut() {
        st.toggle_suggest();
    }
}

pub fn status() -> Status {
    lock().as_ref().map(State::status).unwrap_or_default()
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && !IN_HOOK.get() {
        IN_HOOK.set(true);
        // SAFETY: với WH_KEYBOARD_LL, lparam luôn trỏ tới một KBDLLHOOKSTRUCT hợp lệ.
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let msg = wparam.0 as u32;
        let swallow = lock().as_mut().is_some_and(|st| {
            let swallow = st.handle(kb, msg);
            if (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN) && !kb.flags.contains(LLKHF_INJECTED) {
                st.refresh_suggestions();
            }
            swallow
        });
        IN_HOOK.set(false);
        if swallow {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn caps_lock_on() -> bool {
    (unsafe { GetKeyState(VK_CAPITAL.0 as i32) }) & 1 != 0
}

/// Sau phím `vk`, từ đang gõ có nằm liền sau một chữ số không ("1h30": sau 1, h vẫn là sau số).
fn after_digit_next(after_digit: bool, vk: u32, shift: bool) -> bool {
    match vk {
        0x30..=0x39 => !shift,
        0x60..=0x69 => true,
        0x41..=0x5A => after_digit,
        _ => false,
    }
}

/// Sau phím `vk`, có đang gõ dở một địa chỉ có @ không ("ten@gmail.com", "@ming").
/// @ bật; chữ, số, ".", "-", "_" và Backspace giữ nguyên; dấu cách, Enter, phím khác tắt.
fn in_email_next(in_email: bool, vk: u32, shift: bool) -> bool {
    match vk {
        0x32 if shift => true,
        0x08 | 0x41..=0x5A | 0x60..=0x69 | 0xBD | 0xBE => in_email,
        0x30..=0x39 => in_email && !shift,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{after_digit_next, in_email_next};

    #[test]
    fn no_suggestions_inside_an_email() {
        // m i n h @ g m a i l . c o m <cách> t
        let keys = [(0x4D, false), (0x49, false), (0x4E, false), (0x48, false), (0x32, true), (0x47, false), (0x4D, false),
            (0x41, false), (0x49, false), (0x4C, false), (0xBE, false), (0x43, false), (0x4F, false), (0x4D, false), (0x20, false), (0x54, false)];
        let mut s = false;
        let after: Vec<bool> = keys.iter().map(|&(k, sh)| { s = in_email_next(s, k, sh); s }).collect();
        assert_eq!(after, [false, false, false, false, true, true, true, true, true, true, true, true, true, true, false, false]);
        // Chỉ số 2 (không Shift) không phải @.
        assert!(!in_email_next(false, 0x32, false));
    }

    /// Gõ lần lượt các phím, trả về trạng thái "sau chữ số" ngay trước mỗi phím.
    fn before_each(keys: &[u32]) -> Vec<bool> {
        let mut s = false;
        keys.iter().map(|&k| { let before = s; s = after_digit_next(s, k, false); before }).collect()
    }

    #[test]
    fn digits_after_a_number_are_typed() {
        // 1 h 3 0: phím 3 đến khi từ "h" nằm sau số 1 → không chọn gợi ý.
        assert_eq!(before_each(&[0x31, 0x48, 0x33, 0x30]), [false, true, true, true]);
        // t r 1: từ "tr" không sau số → phím 1 vẫn chọn gợi ý.
        assert_eq!(before_each(&[0x54, 0x52, 0x31]), [false, false, false]);
        // 1 h <cách> t r 2: dấu cách bắt đầu từ mới.
        assert_eq!(before_each(&[0x31, 0x48, 0x20, 0x54, 0x52, 0x32]), [false, true, true, false, false, false]);
        // Shift+1 là "!", không phải số.
        assert!(!after_digit_next(false, 0x31, true));
    }
}

/// Windows (trạng thái bất đồng bộ) có đang coi phím này là đang nhấn không.
fn async_down(vk: u32) -> bool {
    (unsafe { GetAsyncKeyState(vk as i32) }) < 0
}

impl State {
    /// Đang thực sự gõ tiếng Việt (bật, và không bị tạm tắt; trong game thì đang mở chat).
    fn typing_vietnamese(&self) -> bool {
        match self.reason {
            "" => self.vietnamese,
            "layout" => false,
            _ => self.game_chat,
        }
    }

    fn status(&self) -> Status {
        Status {
            vietnamese: self.vietnamese,
            active: self.typing_vietnamese(),
            reason: self.reason.into(),
            app: self.app.clone(),
            last_app: self.last_app.clone(),
            hotkey: self.toggle.hotkey.to_string(),
            suggest: self.cfg.suggest,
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

    /// Ghi nhận cửa sổ đang dùng. Đổi cửa sổ thì bắt đầu từ mới.
    fn set_foreground(&mut self, hwnd: HWND, exe: String) {
        if hwnd.0 as isize != self.last_hwnd {
            self.last_hwnd = hwnd.0 as isize;
            self.password = false;
            self.engine.reset();
            if !self.shown.words.is_empty() {
                self.shown = Suggestions::default();
                popup::hide();
            }
        }
        let is_self = SELF_EXE.get().is_some_and(|s| s.eq_ignore_ascii_case(&exe));
        if !exe.is_empty() && !is_self && !exe.eq_ignore_ascii_case("explorer.exe") {
            self.last_app = exe.clone();
        }
        // Sang ứng dụng khác: về chế độ Anh/Việt đã dùng ở ứng dụng đó.
        if self.cfg.remember_per_app
            && !is_self
            && !exe.eq_ignore_ascii_case(&self.app)
            && let Some(vi) = self.modes.get(&exe)
            && vi != self.vietnamese
        {
            self.vietnamese = vi;
            self.engine.reset();
        }
        self.game_window = foreground::game_window(hwnd);
        self.app = exe;
        self.sync_english();
        self.update_reason();
        self.publish();
    }

    fn update_reason(&mut self) {
        let is_self = SELF_EXE.get().is_some_and(|s| s.eq_ignore_ascii_case(&self.app));
        let reason = if self.cfg.is_game(&self.app) || (self.game_window && !is_self) {
            "game"
        } else if self.cfg.auto_off_fullscreen && !is_self && self.fullscreen {
            "fullscreen"
        } else if self.cfg.off_non_us_layout && self.layout_other {
            "layout"
        } else {
            ""
        };
        if reason != self.reason {
            self.reason = reason;
            self.game_chat = false;
            self.engine.reset();
            if !self.shown.words.is_empty() {
                self.shown = Suggestions::default();
                popup::hide();
            }
        }
        // Tuỳ chọn: trong game gỡ hook hẳn. Rời game: gắn lại, quên các phím đã giữ trước đó.
        if want_hook(!self.in_game() || !self.cfg.unhook_in_game) {
            self.engine.reset();
            self.held.clear();
        }
    }

    /// Đang trong game hoặc ứng dụng toàn màn hình (chỉ gõ tiếng Việt trong khung chat).
    fn in_game(&self) -> bool {
        matches!(self.reason, "game" | "fullscreen")
    }

    /// Bật/tắt gõ tiếng Việt trong khung chat của game.
    fn set_chat(&mut self, on: bool) {
        if self.game_chat != on {
            self.game_chat = on;
            self.engine.reset();
            self.last_chat_key = Instant::now();
            self.publish();
        }
    }

    /// Chỗ đang gõ có ô gợi ý tự động cần sửa lỗi xoá chữ (gõ ký tự đệm trước khi xoá).
    /// Trình duyệt: chỉ ở thanh địa chỉ và trang bảng tính. Trang web bình thường (typing test,
    /// ô chat) coi ký tự đệm là dấu cách, nên ở đó không dùng.
    fn fix_autocomplete(&self) -> bool {
        if !self.cfg.fix_autocomplete {
            return false;
        }
        match self.cfg.autocomplete(&self.app) {
            Autocomplete::No => false,
            Autocomplete::Always => true,
            Autocomplete::Browser => {
                let hwnd = unsafe { GetForegroundWindow() };
                !foreground::focus_in_web_content(hwnd) || web_spreadsheet(&foreground::window_title(hwnd))
            }
        }
    }

    /// Đang gõ trong bảng tính (Excel, Calc, Google Sheets...), nơi Tab dùng để sang ô khác.
    fn in_spreadsheet(&self) -> bool {
        let exe = self.app.to_ascii_lowercase();
        if matches!(exe.as_str(), "excel.exe" | "et.exe" | "scalc.exe") {
            return true;
        }
        let browser = self.cfg.autocomplete(&self.app) == Autocomplete::Browser;
        if !browser && exe != "soffice.bin" {
            return false;
        }
        let title = foreground::window_title(unsafe { GetForegroundWindow() });
        if browser { web_spreadsheet(&title) } else { title.contains("LibreOffice Calc") }
    }

    /// Thực hiện việc engine yêu cầu. Chỉ hỏi Windows về ô gợi ý khi thật sự phải xoá chữ.
    fn apply(&self, action: Action, resend: Option<&KBDLLHOOKSTRUCT>) -> bool {
        let fix = matches!(&action, Action::Replace { backspaces, .. } if *backspaces > 0) && self.fix_autocomplete();
        apply(action, resend, fix)
    }

    /// Phím chuyển: trong game thì bật/tắt cho khung chat, ngoài game thì đổi Anh/Việt.
    fn hotkey_toggle(&mut self) {
        if !self.in_game() {
            self.flip();
            if self.cfg.mode_hint {
                let text = if self.vietnamese { "V · Tiếng Việt" } else { "E · English" };
                popup::flash(text, self.cfg.theme.clone());
            }
        } else {
            self.set_chat(!self.game_chat);
        }
    }

    /// Bỏ khỏi `held` những phím Windows báo đã nhả (khi lỡ mất sự kiện nhả phím).
    fn heal_held(&mut self, current: u32) {
        self.held.retain(|&k| k == current || async_down(k));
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
            self.last_key = Instant::now();
            self.heal_held(vk);
            !self.held.insert(vk)
        } else {
            self.held.remove(&vk);
            false
        };
        let mods = Mods::from_held(|k| self.held.contains(&k));

        // Phím chuyển Anh/Việt (toggle_key trong config).
        let was_armed = self.toggle.armed();
        match self.toggle.on_event(vk, down, repeat, mods) {
            Hit::ToggleSwallow => {
                self.hotkey_toggle();
                if mods.alt || mods.win {
                    send_noop();
                }
                return true;
            }
            Hit::Swallow => return true,
            Hit::Toggle => {
                self.hotkey_toggle();
                return false;
            }
            Hit::None => {
                // Vừa nhấn đủ tổ hợp có Alt/Win: chèn phím trống trước khi nhả.
                if !was_armed && self.toggle.armed() && (mods.alt || mods.win) {
                    send_noop();
                }
            }
        }
        // Phím bật/tắt gợi ý: dùng được cả khi đang gõ tiếng Anh.
        if let Some(det) = self.suggest_key.as_mut() {
            let was_armed = det.armed();
            match det.on_event(vk, down, repeat, mods) {
                Hit::ToggleSwallow => {
                    self.toggle_suggest();
                    if mods.alt || mods.win {
                        send_noop();
                    }
                    return true;
                }
                Hit::Swallow => return true,
                Hit::Toggle => self.toggle_suggest(),
                Hit::None => {
                    if !was_armed && det.armed() && (mods.alt || mods.win) {
                        send_noop();
                    }
                }
            }
        }
        // Phím phục hồi từ: ghi nhận, đợi nhả hết phím bổ trợ rồi mới gửi.
        if let Some(det) = self.restore.as_mut() {
            let hit = det.on_event(vk, down, repeat, mods);
            let can = self.typing_vietnamese() && !self.engine.current().is_empty();
            match hit {
                Hit::ToggleSwallow if can => {
                    self.pending_restore = true;
                    return true;
                }
                Hit::Swallow if self.pending_restore => return true,
                Hit::Toggle if can => self.pending_restore = true,
                _ => {}
            }
        }
        if !down {
            let any_mod = mods.ctrl || mods.alt || mods.shift || mods.win;
            if self.pending_restore && !any_mod {
                self.pending_restore = false;
                let action = self.engine.restore_word();
                self.apply(action, None);
            }
            return false;
        }
        if !hotkey::is_modifier(vk) {
            self.pending_restore = false;
        }
        if CLICKED.swap(false, Ordering::Relaxed) {
            self.engine.reset();
        }

        // Đổi cửa sổ giữa hai lần kiểm tra định kỳ: cập nhật ngay (nhanh, không hỏi toàn màn hình).
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.0 as isize != self.last_hwnd {
            let exe = foreground::process_name(hwnd).unwrap_or_default();
            self.layout_other = foreground::non_english_layout(hwnd);
            self.set_foreground(hwnd, exe);
        }
        if self.reason == "layout" {
            // Đang dùng bàn phím / bộ gõ của ngôn ngữ khác: không đụng vào.
            self.engine.reset();
            return false;
        }
        if self.in_game() {
            // Trong game: chỉ gõ tiếng Việt khi đang mở khung chat.
            let plain = !(mods.ctrl || mods.alt || mods.win);
            let was_chat = self.game_chat;
            if was_chat && self.last_chat_key.elapsed() > CHAT_IDLE {
                self.set_chat(false); // quên tắt: tự tắt để không nuốt phím kỹ năng
            }
            if vk == VK_RETURN.0 as u32 && plain {
                // Enter mở chat → bật; Enter gửi → tắt (kể cả khi vừa tự tắt vì để lâu).
                let on = !was_chat && self.cfg.game_chat_enter && self.vietnamese;
                self.set_chat(on);
                return false;
            }
            if vk == VK_ESCAPE.0 as u32 {
                self.set_chat(false);
                return false;
            }
            if !self.game_chat {
                self.engine.reset();
                return false;
            }
            self.last_chat_key = Instant::now();
        } else if !self.vietnamese {
            return self.handle_english(vk, mods);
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
        if let Some(swallow) = self.try_pick(vk, mods) {
            return swallow;
        }
        // Học lỗi gõ chỉ khi bật học và không ở ô mật khẩu (chỉ hỏi ô mật khẩu lúc kết thúc từ).
        if !matches!(vk, 0x41..=0x5A) {
            self.engine.config.learn_typos = self.cfg.suggest_learn && !self.in_password();
        }
        if vk == VK_BACK.0 as u32 {
            let action = self.engine.on_backspace();
            return self.apply(action, None);
        }
        let c = match vk {
            0x41..=0x5A => {
                let c = char::from(vk as u8);
                if mods.shift ^ caps_lock_on() { c } else { c.to_ascii_lowercase() }
            }
            // Dấu cách: kết thúc từ, có thể kích hoạt gõ tắt.
            v if v == VK_SPACE.0 as u32 => ' ',
            // Số và dấu câu: kết thúc từ, có thể khôi phục từ sai chính tả.
            // Gửi lại phím gốc sau phần thay thế để giữ đúng thứ tự.
            0x30..=0x39 | 0x60..=0x6F | 0xBA..=0xC0 | 0xDB..=0xDF | 0xE2 => {
                // Dấu kết thúc câu (bàn phím US), để viết hoa chữ đầu câu tiếp theo.
                let punct = match (vk, mods.shift) {
                    (0xBE, false) | (0x6E, _) => Some('.'),
                    (0x31, true) => Some('!'),
                    (0xBF, true) => Some('?'),
                    _ => None,
                };
                let action = self.engine.on_word_break(punct);
                return self.apply(action, Some(kb));
            }
            // Xuống dòng: chữ đầu dòng có thể được viết hoa.
            v if v == VK_RETURN.0 as u32 => {
                let action = self.engine.on_newline();
                return self.apply(action, Some(kb));
            }
            // Mũi tên, Tab... → bắt đầu từ mới.
            _ => {
                self.engine.reset();
                return false;
            }
        };
        let action = self.engine.on_char(c);
        self.apply(action, None)
    }

    /// Từ gợi ý thứ `i` đang hiện, nếu nó vẫn đúng với trạng thái hiện tại
    /// (vừa bấm chuột hay đổi cửa sổ thì gợi ý cũ không còn giá trị).
    fn current_pick(&self, i: usize) -> Option<String> {
        let word = self.shown.words.get(i)?;
        (self.suggestions() == self.shown).then(|| word.clone())
    }

    /// Có cần hỏi ô mật khẩu không: gõ trong 3 giây qua, đang gõ tiếng Việt, gợi ý hoặc học đang bật.
    fn wants_password_check(&self) -> bool {
        self.last_key.elapsed() < Duration::from_secs(3)
            && (self.typing_vietnamese() || self.english_suggest())
            && !self.in_game()
            && (self.cfg.suggest || self.cfg.suggest_learn)
    }

    fn set_password(&mut self, on: bool) {
        self.password = on;
        if on && !self.shown.words.is_empty() {
            self.shown = Suggestions::default();
            popup::hide();
        }
    }

    /// Đang ở ô mật khẩu (Win32 hỏi ngay được; trình duyệt / WPF do luồng theo dõi hỏi).
    fn in_password(&self) -> bool {
        self.password || foreground::focus_is_win32_password(unsafe { GetForegroundWindow() })
    }

    /// Chọn gợi ý: Tab lấy từ đầu, phím số 1–5 lấy theo số (chỉ khi đang gõ dở một từ).
    /// Trong bảng tính Tab là sang ô bên cạnh, trong game là phím chơi: không lấy gợi ý.
    /// Tab chỉ lấy gợi ý khi cửa sổ có con trỏ soạn thảo, để game chưa có trong danh sách
    /// (tự vẽ chữ, không có ô nhập của Windows) không bị sửa chữ khi bấm Tab.
    /// `Some(chặn phím)` nếu đã chọn một gợi ý.
    fn try_pick(&mut self, vk: u32, mods: Mods) -> Option<bool> {
        // Từ đang gõ nằm liền sau một chữ số ("1h30", "2k5"): phím số là gõ số, không chọn gợi ý.
        let after_digit = self.after_digit;
        self.after_digit = after_digit_next(after_digit, vk, mods.shift);
        self.in_email = in_email_next(self.in_email, vk, mods.shift);
        let i = match vk {
            // Trong game Tab là bảng điểm / phím chơi: không bao giờ lấy gợi ý (không sửa chữ).
            v if v == VK_TAB.0 as u32
                && self.cfg.suggest_tab
                && !mods.shift
                && !self.shown.words.is_empty()
                && !self.in_game()
                && !self.in_spreadsheet()
                && popup::has_caret() =>
            {
                0
            }
            0x31..=0x35 | 0x61..=0x65 if !mods.shift && !after_digit && self.cfg.suggest_digits && self.shown.completing => {
                (vk as usize - 1) & 0xF
            }
            _ => return None,
        };
        // Hộp gợi ý bị giấu (ô mật khẩu) thì phím đi thẳng, không chọn từ người dùng không thấy.
        if !popup::visible() {
            return None;
        }
        let word = self.current_pick(i)?;
        self.after_digit = false;
        let action = self.engine.accept(&word);
        Some(self.apply(action, None))
    }

    /// Bật / tắt gợi ý tiếng Anh theo cấu hình và ứng dụng đang dùng
    /// (trình soạn code, terminal có gợi ý riêng và cần Tab).
    fn sync_english(&mut self) {
        self.engine.config.english = self.cfg.suggest_en && !crate::config::code_app(&self.app);
    }

    /// Đang tắt tiếng Việt và có gợi ý tiếng Anh (không trong game, ô mật khẩu, trình soạn code / terminal).
    fn english_suggest(&self) -> bool {
        !self.vietnamese
            && self.reason.is_empty()
            && self.cfg.suggest
            && self.engine.config.english
    }

    fn suggestions(&self) -> Suggestions {
        if self.in_email {
            return Suggestions::default();
        }
        if self.english_suggest() && !self.in_password() {
            return self.engine.suggestions(&self.engine.habits, SUGGEST_COUNT);
        }
        if self.cfg.suggest && self.typing_vietnamese() && !self.in_game() && !self.in_password() {
            self.engine.suggestions(&self.engine.habits, SUGGEST_COUNT)
        } else {
            Suggestions::default()
        }
    }

    /// Sau mỗi phím: học từ vừa gõ xong, cập nhật hộp gợi ý nếu có thay đổi.
    fn refresh_suggestions(&mut self) {
        if let Some((prev, word)) = self.engine.take_typed_en()
            && self.cfg.suggest_learn
            && !self.in_password()
        {
            self.engine.habits.learn_en(prev.as_deref(), &word);
        }
        if let Some((prev, word)) = self.engine.take_typed()
            && self.cfg.suggest_learn
            && !self.in_password()
        {
            self.engine.habits.learn(prev.as_deref(), &word);
        }
        let sug = self.suggestions();
        if sug != self.shown {
            popup::show(popup::Content {
                words: sug.words.clone(),
                numbered: sug.completing && self.cfg.suggest_digits,
                theme: self.cfg.theme.clone(),
            });
            self.shown = sug;
        }
    }

    /// Đang tắt tiếng Việt: chữ đi thẳng; chỉ theo dõi từ đang gõ nếu bật gõ tắt khi tắt tiếng Việt.
    fn handle_english(&mut self, vk: u32, mods: Mods) -> bool {
        let macros = self.cfg.macro_when_off && !self.cfg.macros.is_empty();
        if !macros && !self.english_suggest() {
            self.engine.reset();
            return false;
        }
        if hotkey::is_modifier(vk) || vk == VK_CAPITAL.0 as u32 {
            return false;
        }
        if mods.ctrl || mods.alt || mods.win {
            self.engine.reset();
            return false;
        }
        if let Some(swallow) = self.try_pick(vk, mods) {
            return swallow;
        }
        match vk {
            v if v == VK_BACK.0 as u32 => {
                self.engine.on_plain_backspace();
                false
            }
            0x41..=0x5A => {
                let c = char::from(vk as u8);
                let c = if mods.shift ^ caps_lock_on() { c } else { c.to_ascii_lowercase() };
                let action = self.engine.on_plain_char(c);
                self.apply(action, None)
            }
            v if v == VK_SPACE.0 as u32 => {
                let action = self.engine.on_plain_char(' ');
                self.apply(action, None)
            }
            _ => {
                self.engine.reset();
                false
            }
        }
    }

    fn flip(&mut self) {
        self.vietnamese = !self.vietnamese;
        self.engine.reset();
        // Chuyển sang tiếng Anh (bằng khay hay phím chuyển nhả ra mới tính) thì ẩn gợi ý ngay.
        self.shown = Suggestions::default();
        popup::hide();
        if self.cfg.sound {
            beep(self.vietnamese);
        }
        self.remember_mode();
        self.publish();
    }

    /// Phím bật/tắt gợi ý: đổi `suggest`, báo nhanh cạnh chỗ gõ, lưu cấu hình (ngoài hook).
    fn toggle_suggest(&mut self) {
        self.cfg.suggest = !self.cfg.suggest;
        self.shown = Suggestions::default();
        let text = if self.cfg.suggest { "Gợi ý từ: Bật" } else { "Gợi ý từ: Tắt" };
        popup::flash(text, self.cfg.theme.clone());
        let cfg = self.cfg.clone();
        std::thread::spawn(move || {
            let _ = cfg.save();
        });
        self.publish();
    }

    /// Nhớ chế độ vừa chọn cho ứng dụng đang dùng.
    fn remember_mode(&mut self) {
        let is_self = SELF_EXE.get().is_some_and(|s| s.eq_ignore_ascii_case(&self.app));
        if self.cfg.remember_per_app && !self.app.is_empty() && !is_self && self.modes.set(&self.app, self.vietnamese) {
            let modes = self.modes.clone();
            std::thread::spawn(move || modes.save());
        }
    }
}

/// Quên chế độ Anh/Việt đã nhớ của mọi ứng dụng.
pub fn clear_app_modes() {
    if let Some(st) = lock().as_mut() {
        st.modes = AppModes::default();
        st.modes.save();
    }
}

/// Lưu ngay thói quen gõ chưa lưu (trước khi thoát / cập nhật).
pub fn save_habits_now() {
    // Thói quen gõ và lỗi gõ đã học lưu chung một file.
    let text = lock().as_mut().and_then(|st| {
        let dirty = st.engine.habits.take_dirty() | st.engine.typos.take_dirty();
        dirty.then(|| st.engine.habits.to_text() + &st.engine.typos.to_text())
    });
    if let Some(text) = text {
        save_habits(text);
    }
}

/// Xoá thói quen gõ đã học.
pub fn clear_habits() {
    if let Some(st) = lock().as_mut() {
        st.engine.habits.clear();
        st.engine.habits.take_dirty();
        st.engine.typos.clear();
        st.engine.typos.take_dirty();
    }
    save_habits(String::new());
}

/// Tiếng báo khi chuyển: cao = tiếng Việt, thấp = tiếng Anh. Chạy trên luồng riêng để không chặn phím.
fn beep(vietnamese: bool) {
    std::thread::spawn(move || unsafe {
        let _ = windows::Win32::System::Diagnostics::Debug::Beep(if vietnamese { 880 } else { 440 }, 70);
    });
}

fn key_input(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

/// Ký tự "rỗng" dùng để xoá phần gợi ý đang bôi đen (U+202F, khoảng trắng hẹp).
const PLACEHOLDER: u16 = 0x202F;

/// Thực hiện việc engine yêu cầu. Trả về `true` nếu phím gốc phải bị chặn.
/// `resend`: phím gốc cần gửi lại sau phần thay thế (dấu câu sau từ được khôi phục).
/// `fix_autocomplete`: ứng dụng có ô gợi ý tự động (Excel, thanh địa chỉ...).
fn apply(action: Action, resend: Option<&KBDLLHOOKSTRUCT>, fix_autocomplete: bool) -> bool {
    let Action::Replace { backspaces, text } = action else { return false };
    send_replace(backspaces, &text, fix_autocomplete);
    if let Some(kb) = resend {
        let flags = if kb.flags.contains(LLKHF_EXTENDED) { KEYEVENTF_EXTENDEDKEY } else { Default::default() };
        let input = [key_input(VIRTUAL_KEY(kb.vkCode as u16), kb.scanCode as u16, flags)];
        unsafe { SendInput(&input, std::mem::size_of::<INPUT>() as i32) };
    }
    true
}

/// Xoá `backspaces` ký tự rồi gõ `text` (Unicode, không phụ thuộc bảng mã).
///
/// Ứng dụng có gợi ý tự động (Excel, trình duyệt, Outlook...) điền sẵn phần gợi ý và bôi đen nó;
/// Backspace đầu tiên khi đó chỉ xoá phần gợi ý chứ không xoá chữ, làm sai cả từ. Với các ứng dụng
/// này, gõ trước một ký tự rỗng (thay chỗ phần đang bôi đen) rồi xoá thêm đúng ký tự đó.
fn send_replace(backspaces: usize, text: &str, fix_autocomplete: bool) {
    let mut inputs = Vec::with_capacity(backspaces * 2 + text.len() * 2 + 4);
    let mut backspaces = backspaces;
    if fix_autocomplete && backspaces > 0 {
        inputs.push(key_input(VIRTUAL_KEY(0), PLACEHOLDER, KEYEVENTF_UNICODE));
        inputs.push(key_input(VIRTUAL_KEY(0), PLACEHOLDER, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        backspaces += 1;
    }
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

/// Các lỗi gõ MingKey đã học từ cách bạn gõ, hay gặp trước: ("n → m", số lần).
pub fn typo_profile() -> Vec<(String, u32)> {
    lock().as_ref().map(|st| st.engine.typos.top(8).into_iter().map(|(e, n)| (e.describe(), n)).collect()).unwrap_or_default()
}

/// Số lỗi gõ đã học theo từng phím, để vẽ bản đồ lỗi phím.
pub fn typo_keys() -> Vec<(char, u32)> {
    lock().as_ref().map(|st| st.engine.typos.by_key()).unwrap_or_default()
}
