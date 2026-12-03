//! Phím chuyển Anh/Việt do người dùng đặt trong config, ví dụ:
//! `"Alt+Z"`, `"Ctrl+Shift"`, `"Ctrl+Space"`, `"Win+Alt+V"`, `"F9"`, `"Ctrl+``"`.
//!
//! Hai kiểu:
//! - **Có phím chính** (`Alt+Z`): bấm phím chính khi đang giữ đúng các phím bổ trợ.
//!   Phím chính bị chặn, ứng dụng không nhận được.
//! - **Chỉ phím bổ trợ** (`Ctrl+Shift`, kiểu UniKey/EVKey): nhấn đủ các phím rồi nhả ra,
//!   giữa chừng không bấm phím nào khác (để `Ctrl+Shift+T` vẫn mở lại tab như thường).

use std::fmt;
use std::str::FromStr;

/// Mã phím ảo Windows (VK_*), viết cứng để phần này test được trên mọi hệ điều hành.
pub mod vk {
    pub const SHIFT: u32 = 0x10;
    pub const CONTROL: u32 = 0x11;
    pub const MENU: u32 = 0x12;
    pub const CAPITAL: u32 = 0x14;
    pub const SPACE: u32 = 0x20;
    pub const LWIN: u32 = 0x5B;
    pub const RWIN: u32 = 0x5C;
    pub const F1: u32 = 0x70;
    pub const LSHIFT: u32 = 0xA0;
    pub const RSHIFT: u32 = 0xA1;
    pub const LCONTROL: u32 = 0xA2;
    pub const RCONTROL: u32 = 0xA3;
    pub const LMENU: u32 = 0xA4;
    pub const RMENU: u32 = 0xA5;
    /// Phím ` ~ (bên trái số 1).
    pub const OEM_3: u32 = 0xC0;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

impl Mods {
    /// Tính từ tập phím đang giữ.
    pub fn from_held(held: impl Fn(u32) -> bool) -> Mods {
        Mods {
            ctrl: held(vk::LCONTROL) || held(vk::RCONTROL) || held(vk::CONTROL),
            alt: held(vk::LMENU) || held(vk::RMENU) || held(vk::MENU),
            shift: held(vk::LSHIFT) || held(vk::RSHIFT) || held(vk::SHIFT),
            win: held(vk::LWIN) || held(vk::RWIN),
        }
    }
}

pub fn is_modifier(code: u32) -> bool {
    matches!(
        code,
        vk::SHIFT | vk::LSHIFT | vk::RSHIFT | vk::CONTROL | vk::LCONTROL | vk::RCONTROL
            | vk::MENU | vk::LMENU | vk::RMENU | vk::LWIN | vk::RWIN
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hotkey {
    pub mods: Mods,
    /// `None` = chỉ phím bổ trợ (nhả ra thì chuyển).
    pub key: Option<u32>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ParseError(pub String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for Hotkey {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, ParseError> {
        let mut mods = Mods::default();
        let mut key = None;
        for part in s.split('+').map(str::trim) {
            let p = part.to_ascii_lowercase();
            match p.as_str() {
                "ctrl" | "control" => mods.ctrl = true,
                "alt" => mods.alt = true,
                "shift" => mods.shift = true,
                "win" | "super" | "meta" => mods.win = true,
                "" => return Err(ParseError(format!("\"{s}\": thiếu phím giữa hai dấu +"))),
                _ => {
                    if key.is_some() {
                        return Err(ParseError(format!("\"{s}\": chỉ được một phím chính")));
                    }
                    key = Some(key_code(&p).ok_or_else(|| ParseError(format!("\"{s}\": không hiểu phím \"{part}\"")))?);
                }
            }
        }
        if key.is_none() {
            let count = [mods.ctrl, mods.alt, mods.shift, mods.win].iter().filter(|b| **b).count();
            if count < 2 {
                return Err(ParseError(format!(
                    "\"{s}\": tổ hợp chỉ có phím bổ trợ cần ít nhất hai phím (vd. Ctrl+Shift)"
                )));
            }
        }
        Ok(Hotkey { mods, key })
    }
}

fn key_code(name: &str) -> Option<u32> {
    let bytes = name.as_bytes();
    if bytes.len() == 1 {
        let c = bytes[0];
        return match c {
            b'a'..=b'z' => Some(c.to_ascii_uppercase() as u32),
            b'0'..=b'9' => Some(c as u32),
            b'`' => Some(vk::OEM_3),
            _ => None,
        };
    }
    match name {
        "space" => Some(vk::SPACE),
        "capslock" | "caps" => Some(vk::CAPITAL),
        "backquote" | "grave" | "tilde" => Some(vk::OEM_3),
        _ => {
            let n: u32 = name.strip_prefix('f')?.parse().ok()?;
            (1..=24).contains(&n).then(|| vk::F1 + n - 1)
        }
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let mut parts: Vec<String> = Vec::new();
        let m = self.mods;
        for (on, name) in [(m.ctrl, "Ctrl"), (m.alt, "Alt"), (m.shift, "Shift"), (m.win, "Win")] {
            if on {
                parts.push(name.into());
            }
        }
        if let Some(k) = self.key {
            parts.push(match k {
                vk::SPACE => "Space".into(),
                vk::CAPITAL => "CapsLock".into(),
                vk::OEM_3 => "`".into(),
                k if (vk::F1..vk::F1 + 24).contains(&k) => format!("F{}", k - vk::F1 + 1),
                k => char::from(k as u8).to_string(),
            });
        }
        f.write_str(&parts.join("+"))
    }
}

/// Theo dõi phím để biết khi nào người dùng bấm phím chuyển.
#[derive(Debug)]
pub struct Detector {
    pub hotkey: Hotkey,
    /// Kiểu chỉ phím bổ trợ: đã nhấn đủ tổ hợp và chưa bấm phím nào khác.
    armed: bool,
}

/// Kết quả của một sự kiện phím.
#[derive(Debug, PartialEq, Eq)]
pub enum Hit {
    None,
    /// Chuyển Anh/Việt và chặn phím này.
    ToggleSwallow,
    /// Chuyển Anh/Việt, để phím đi tiếp (nhả phím bổ trợ).
    Toggle,
    /// Phím chính của tổ hợp đang được giữ: chặn, không chuyển lần nữa.
    Swallow,
}

impl Detector {
    pub fn new(hotkey: Hotkey) -> Self {
        Detector { hotkey, armed: false }
    }

    /// Đang giữ đủ tổ hợp chỉ-phím-bổ-trợ, chờ nhả ra.
    pub fn armed(&self) -> bool {
        self.armed
    }

    /// `mods`: phím bổ trợ đang giữ *sau* sự kiện này.
    pub fn on_event(&mut self, code: u32, down: bool, repeat: bool, mods: Mods) -> Hit {
        match self.hotkey.key {
            Some(key) => {
                if down && code == key && mods == self.hotkey.mods {
                    if repeat { Hit::Swallow } else { Hit::ToggleSwallow }
                } else {
                    Hit::None
                }
            }
            None => {
                if down {
                    // Phím không phải bổ trợ (hoặc thêm phím bổ trợ thừa) → huỷ.
                    self.armed = is_modifier(code) && mods == self.hotkey.mods;
                    Hit::None
                } else if is_modifier(code) && self.armed {
                    self.armed = false;
                    Hit::Toggle
                } else {
                    Hit::None
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hk(s: &str) -> Hotkey {
        s.parse().unwrap()
    }

    #[test]
    fn parse_and_display() {
        for s in ["Alt+Z", "Ctrl+Shift", "Ctrl+Space", "Ctrl+Alt+Win+V", "F9", "Ctrl+`", "Shift+CapsLock", "Alt+1"] {
            assert_eq!(hk(s).to_string(), s);
        }
        assert_eq!(hk(" ctrl + shift ").to_string(), "Ctrl+Shift");
        assert_eq!(hk("shift+ctrl"), hk("ctrl+shift"));
    }

    #[test]
    fn parse_errors() {
        assert!("".parse::<Hotkey>().is_err());
        assert!("Ctrl".parse::<Hotkey>().is_err());
        assert!("Ctrl+".parse::<Hotkey>().is_err());
        assert!("Ctrl+A+B".parse::<Hotkey>().is_err());
        assert!("Ctrl+Banana".parse::<Hotkey>().is_err());
        assert!("F25".parse::<Hotkey>().is_err());
    }

    const CTRL_SHIFT: Mods = Mods { ctrl: true, alt: false, shift: true, win: false };
    const CTRL: Mods = Mods { ctrl: true, alt: false, shift: false, win: false };
    const ALT: Mods = Mods { ctrl: false, alt: true, shift: false, win: false };

    #[test]
    fn key_combo() {
        let mut d = Detector::new(hk("Alt+Z"));
        assert_eq!(d.on_event(vk::LMENU, true, false, ALT), Hit::None);
        assert_eq!(d.on_event('Z' as u32, true, false, ALT), Hit::ToggleSwallow);
        assert_eq!(d.on_event('Z' as u32, true, true, ALT), Hit::Swallow);
        // Ctrl+Alt+Z không khớp.
        let ctrl_alt = Mods { ctrl: true, ..ALT };
        assert_eq!(d.on_event('Z' as u32, true, false, ctrl_alt), Hit::None);
        // Z không kèm Alt.
        assert_eq!(d.on_event('Z' as u32, true, false, Mods::default()), Hit::None);
    }

    #[test]
    fn modifier_only_toggles_on_release() {
        let mut d = Detector::new(hk("Ctrl+Shift"));
        assert_eq!(d.on_event(vk::LCONTROL, true, false, CTRL), Hit::None);
        assert_eq!(d.on_event(vk::LSHIFT, true, false, CTRL_SHIFT), Hit::None);
        assert_eq!(d.on_event(vk::LSHIFT, false, false, CTRL), Hit::Toggle);
        // Nhả nốt Ctrl không chuyển thêm lần nữa.
        assert_eq!(d.on_event(vk::LCONTROL, false, false, Mods::default()), Hit::None);
    }

    #[test]
    fn modifier_only_cancelled_by_other_key() {
        let mut d = Detector::new(hk("Ctrl+Shift"));
        d.on_event(vk::LCONTROL, true, false, CTRL);
        d.on_event(vk::LSHIFT, true, false, CTRL_SHIFT);
        // Ctrl+Shift+T → mở lại tab, không chuyển ngôn ngữ.
        assert_eq!(d.on_event('T' as u32, true, false, CTRL_SHIFT), Hit::None);
        assert_eq!(d.on_event(vk::LSHIFT, false, false, CTRL), Hit::None);
    }
}
