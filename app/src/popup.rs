//! Hộp gợi ý từ hiện phía trên con trỏ soạn thảo.
//!
//! Cửa sổ riêng trên luồng riêng, không bao giờ lấy focus và chuột bấm xuyên qua được.
//! Luồng hook chỉ ghi nội dung rồi gửi một message, nên vẽ hay hỏi vị trí con trỏ
//! (có thể mất vài mili giây) không làm chậm phím.

use std::cell::RefCell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DeleteObject,
    EndPaint, FW_NORMAL, FW_SEMIBOLD, FillRect, FrameRect, GetDC, GetMonitorInfoW, GetTextExtentPoint32W, HFONT,
    InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
    ReleaseDC, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, TextOutW, ClientToScreen, HGDIOBJ,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DROPSHADOW, CreateWindowExW, DefWindowProcW, DispatchMessageW, GUITHREADINFO, GetCursorPos, GetForegroundWindow,
    GetGUIThreadInfo, GetMessageW, GetWindowThreadProcessId, HWND_TOPMOST, MA_NOACTIVATE, MSG, PostMessageW,
    RegisterClassExW, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WM_APP, WM_MOUSEACTIVATE,
    WM_PAINT, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::w;

/// Nội dung cần hiện.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Content {
    pub words: Vec<String>,
    /// Hiện số 1–5 trước mỗi từ (chọn được bằng phím số).
    pub numbered: bool,
    /// "system", "light" hoặc "dark".
    pub theme: String,
}

static CONTENT: Mutex<Option<Content>> = Mutex::new(None);
static HWND_POPUP: AtomicIsize = AtomicIsize::new(0);
/// Lần hiện gợi ý gần nhất tìm được con trỏ soạn thảo (do luồng popup ghi).
static CARET: AtomicBool = AtomicBool::new(false);
/// Hộp gợi ý đang thật sự hiện trên màn hình (do luồng popup ghi).
static VISIBLE: AtomicBool = AtomicBool::new(false);

/// Hộp gợi ý đang hiện. Chọn gợi ý (Tab, 1–5) chỉ khi người dùng thấy nó.
pub fn visible() -> bool {
    VISIBLE.load(Ordering::Relaxed)
}

thread_local! {
    /// UI Automation của luồng popup, tạo một lần.
    static UIA: Option<windows::Win32::UI::Accessibility::IUIAutomation> = crate::foreground::uia();
}

/// Ô đang gõ là ô mật khẩu: Win32 (ES_PASSWORD) hoặc UI Automation (trình duyệt, WPF...).
/// Hỏi ngay trước khi hiện, không đợi luồng theo dõi, để không bao giờ hiện gợi ý ở đó.
fn in_password() -> bool {
    crate::foreground::focus_is_win32_password(unsafe { GetForegroundWindow() })
        || UIA.with(|u| u.as_ref().is_some_and(crate::foreground::focus_is_password))
}
const WM_UPDATE: u32 = WM_APP + 10;

/// Hiện gợi ý (danh sách rỗng thì ẩn).
pub fn show(content: Content) {
    // Chưa biết con trỏ của nội dung mới: luồng popup sẽ hỏi rồi ghi lại.
    CARET.store(false, Ordering::Relaxed);
    *CONTENT.lock().unwrap_or_else(|e| e.into_inner()) = (!content.words.is_empty()).then_some(content);
    notify();
}

/// Hiện một dòng thông báo ngắn rồi tự ẩn (nếu chưa bị nội dung khác thay).
pub fn flash(text: &str, theme: String) {
    let content = Content { words: vec![text.to_string()], numbered: false, theme };
    show(content.clone());
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1200));
        let mut cur = CONTENT.lock().unwrap_or_else(|e| e.into_inner());
        if cur.as_ref() == Some(&content) {
            *cur = None;
            drop(cur);
            notify();
        }
    });
}

pub fn hide() {
    *CONTENT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    notify();
}

fn notify() {
    let h = HWND_POPUP.load(Ordering::Relaxed);
    if h != 0 {
        let _ = unsafe { PostMessageW(Some(HWND(h as _)), WM_UPDATE, WPARAM(0), LPARAM(0)) };
    }
}

struct Ui {
    font: HFONT,
    bold: HFONT,
    dpi: u32,
    dark: bool,
    /// Mỗi mục: vị trí số, vị trí chữ, số, chữ.
    items: Vec<(i32, i32, Vec<u16>, Vec<u16>)>,
    /// Vùng nền của mục đầu (đang chọn).
    first: RECT,
    text_y: i32,
}

thread_local! {
    static UI: RefCell<Ui> = RefCell::new(Ui {
        font: HFONT::default(), bold: HFONT::default(), dpi: 0, dark: false,
        items: Vec::new(), first: RECT::default(), text_y: 0,
    });
}

pub fn start() {
    std::thread::Builder::new()
        .name("mingkey-popup".into())
        .spawn(|| unsafe {
            use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let Ok(module) = GetModuleHandleW(None) else { return };
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_DROPSHADOW,
                lpfnWndProc: Some(wndproc),
                hInstance: module.into(),
                lpszClassName: w!("MingKeySuggest"),
                ..Default::default()
            };
            RegisterClassExW(&class);
            let Ok(hwnd) = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
                w!("MingKeySuggest"),
                w!(""),
                WS_POPUP,
                0, 0, 0, 0,
                None, None, Some(module.into()), None,
            ) else {
                return;
            };
            round_corners(hwnd);
            HWND_POPUP.store(hwnd.0 as isize, Ordering::Relaxed);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
        })
        .expect("tạo luồng hộp gợi ý");
}

/// Bo góc kiểu Windows 11 (Windows 10 bỏ qua).
fn round_corners(hwnd: HWND) {
    use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUNDSMALL, DwmSetWindowAttribute};
    let pref = DWMWCP_ROUNDSMALL;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const _ as *const _,
            std::mem::size_of_val(&pref) as u32,
        );
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_UPDATE => {
            let content = CONTENT.lock().unwrap_or_else(|e| e.into_inner()).clone();
            match content {
                Some(c) if !in_password() => {
                    update(hwnd, &c);
                    VISIBLE.store(true, Ordering::Relaxed);
                }
                _ => unsafe {
                    VISIBLE.store(false, Ordering::Relaxed);
                    let _ = ShowWindow(hwnd, SW_HIDE);
                },
            }
            LRESULT(0)
        }
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn make_font(px: i32, weight: u32) -> HFONT {
    unsafe {
        CreateFontW(
            -px, 0, 0, 0, weight as i32, 0, 0, 0,
            DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0,
            w!("Segoe UI"),
        )
    }
}

/// Gợi ý đang hiện nằm ở một ô nhập chữ thật (tìm được con trỏ soạn thảo). Game tự vẽ
/// khung chat nên không có: ở đó Tab là phím chơi, không lấy gợi ý.
/// Chỉ đọc kết quả luồng popup đã hỏi, nên gọi từ hook không tốn thời gian.
pub fn has_caret() -> bool {
    CARET.load(Ordering::Relaxed)
}

/// Vị trí con trỏ soạn thảo trên màn hình (caret của Windows, hoặc qua Accessibility).
fn find_caret() -> Option<RECT> {
    unsafe {
        let fg = GetForegroundWindow();
        let tid = GetWindowThreadProcessId(fg, None);
        let mut info = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        if tid == 0 || GetGUIThreadInfo(tid, &mut info).is_err() {
            return None;
        }
        let r = info.rcCaret;
        if !info.hwndCaret.0.is_null() && (r.bottom > r.top || r.right > r.left) {
            let mut a = POINT { x: r.left, y: r.top };
            let mut b = POINT { x: r.right, y: r.bottom };
            let _ = ClientToScreen(info.hwndCaret, &mut a);
            let _ = ClientToScreen(info.hwndCaret, &mut b);
            return Some(RECT { left: a.x, top: a.y, right: b.x, bottom: b.y });
        }
        let target = if info.hwndFocus.0.is_null() { fg } else { info.hwndFocus };
        msaa_caret(target)
    }
}

/// Vị trí con trỏ soạn thảo trên màn hình, ghi lại có tìm được không.
/// Không biết thì lấy vị trí chuột.
fn caret_rect() -> RECT {
    let found = find_caret();
    CARET.store(found.is_some(), Ordering::Relaxed);
    if let Some(r) = found {
        return r;
    }
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        RECT { left: p.x, top: p.y - 4, right: p.x, bottom: p.y + 20 }
    }
}

/// Hỏi con trỏ qua Accessibility (Chrome, Edge, Firefox, Word... không dùng caret của Windows).
fn msaa_caret(hwnd: HWND) -> Option<RECT> {
    use windows::Win32::UI::Accessibility::{AccessibleObjectFromWindow, IAccessible};
    use windows::Win32::UI::WindowsAndMessaging::OBJID_CARET;
    use windows::Win32::System::Variant::{VARIANT, VT_I4};
    use windows::core::Interface;
    unsafe {
        let mut ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        AccessibleObjectFromWindow(hwnd, OBJID_CARET.0 as u32, &IAccessible::IID, &mut ptr).ok()?;
        if ptr.is_null() {
            return None;
        }
        let acc = IAccessible::from_raw(ptr);
        let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
        // CHILDID_SELF: VARIANT kiểu VT_I4 giá trị 0.
        let mut child = VARIANT::default();
        (*child.Anonymous.Anonymous).vt = VT_I4;
        acc.accLocation(&mut x, &mut y, &mut w, &mut h, &child).ok()?;
        (w > 0 || h > 0).then_some(RECT { left: x, top: y, right: x + w, bottom: y + h })
    }
}

fn dark_theme(theme: &str) -> bool {
    match theme {
        "dark" => true,
        "light" => false,
        _ => unsafe {
            use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
            let mut v = 1u32;
            let mut n = 4u32;
            let ok = RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                w!("AppsUseLightTheme"),
                RRF_RT_REG_DWORD,
                None,
                Some(&mut v as *mut u32 as *mut _),
                Some(&mut n),
            );
            ok.is_ok() && v == 0
        },
    }
}

fn update(hwnd: HWND, c: &Content) {
    let caret = caret_rect();
    let dpi = {
        let d = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(GetForegroundWindow()) };
        if d == 0 { 96 } else { d }
    };
    let s = |v: i32| v * dpi as i32 / 96;
    UI.with_borrow_mut(|ui| {
        if ui.dpi != dpi {
            unsafe {
                if !ui.font.is_invalid() {
                    let _ = DeleteObject(HGDIOBJ(ui.font.0));
                    let _ = DeleteObject(HGDIOBJ(ui.bold.0));
                }
            }
            ui.font = make_font(s(15), FW_NORMAL.0);
            ui.bold = make_font(s(15), FW_SEMIBOLD.0);
            ui.dpi = dpi;
        }
        ui.dark = dark_theme(&c.theme);
        // Đo chữ để xếp các mục thành một hàng.
        let (pad, gap) = (s(8), s(14));
        let hdc = unsafe { GetDC(Some(hwnd)) };
        let old = unsafe { SelectObject(hdc, HGDIOBJ(ui.bold.0)) };
        let measure = |t: &[u16]| {
            let mut sz = SIZE::default();
            unsafe {
                let _ = GetTextExtentPoint32W(hdc, t, &mut sz);
            }
            sz
        };
        ui.items.clear();
        let mut x = pad;
        let mut height = 0;
        for (i, word) in c.words.iter().enumerate() {
            let num = if c.numbered { wide(&format!("{}", i + 1)) } else { Vec::new() };
            let text = wide(word);
            let nw = if num.is_empty() { 0 } else { measure(&num).cx + s(5) };
            let tsz = measure(&text);
            height = height.max(tsz.cy);
            if i == 0 {
                ui.first = RECT { left: x - s(5), top: s(4), right: x + nw + tsz.cx + s(5), bottom: 0 };
            }
            ui.items.push((x, x + nw, num, text));
            x += nw + tsz.cx + gap;
        }
        unsafe {
            SelectObject(hdc, old);
            ReleaseDC(Some(hwnd), hdc);
        }
        let w = x - gap + pad;
        let h = height + s(12);
        ui.first.bottom = h - s(4);
        ui.text_y = (h - height) / 2;

        // Phía trên con trỏ; sát mép trên màn hình thì xuống dưới.
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe {
            let mon = MonitorFromPoint(POINT { x: caret.left, y: caret.top }, MONITOR_DEFAULTTONEAREST);
            let _ = GetMonitorInfoW(mon, &mut mi);
        }
        let work = mi.rcWork;
        let mut y = caret.top - h - s(6);
        if y < work.top {
            y = caret.bottom + s(6);
        }
        let x = caret.left.min(work.right - w).max(work.left);
        unsafe {
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
    });
}

fn rgb(c: u32) -> COLORREF {
    COLORREF(((c & 0xFF) << 16) | (c & 0xFF00) | ((c >> 16) & 0xFF))
}

fn paint(hwnd: HWND) {
    UI.with_borrow(|ui| unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let (bg, border, text, num, hi_bg, hi_text) = if ui.dark {
            (0x2B2B2B, 0x4A4A4A, 0xF0F0F0, 0x9A9A9A, 0x1F3A5F, 0x8AB4F8)
        } else {
            (0xFFFFFF, 0xCFCFCF, 0x202020, 0x8A8A8A, 0xE3EDFD, 0x0B57D0)
        };
        let mut rc = RECT::default();
        let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rc);
        let fill = |r: &RECT, c: u32| {
            let b = CreateSolidBrush(rgb(c));
            FillRect(hdc, r, b);
            let _ = DeleteObject(HGDIOBJ(b.0));
        };
        fill(&rc, bg);
        let b = CreateSolidBrush(rgb(border));
        FrameRect(hdc, &rc, b);
        let _ = DeleteObject(HGDIOBJ(b.0));
        if !ui.items.is_empty() {
            fill(&ui.first, hi_bg);
        }
        SetBkMode(hdc, TRANSPARENT);
        for (i, (nx, tx, n, t)) in ui.items.iter().enumerate() {
            if !n.is_empty() {
                SelectObject(hdc, HGDIOBJ(ui.font.0));
                SetTextColor(hdc, rgb(num));
                let _ = TextOutW(hdc, *nx, ui.text_y, n);
            }
            SelectObject(hdc, HGDIOBJ(if i == 0 { ui.bold.0 } else { ui.font.0 }));
            SetTextColor(hdc, rgb(if i == 0 { hi_text } else { text }));
            let _ = TextOutW(hdc, *tx, ui.text_y, t);
        }
        let _ = EndPaint(hwnd, &ps);
    });
}
