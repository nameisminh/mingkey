//! mingkey-engine: bộ xử lý gõ tiếng Việt thuần Rust.
//!
//! Engine không biết gì về hệ điều hành. Nó nhận từng phím chữ cái,
//! giữ lại chuỗi phím thô của từ đang gõ, dựng lại toàn bộ từ sau mỗi phím
//! và trả về hành động cần làm: để phím đi qua, hoặc xoá N ký tự rồi gõ chuỗi mới.
//!
//! ```
//! use mingkey_engine::{Engine, Config};
//! let mut e = Engine::new(Config::default());
//! for c in "vieetj".chars() { e.on_char(c); }
//! assert_eq!(e.current(), "việt");
//! ```

mod telex;
mod word;

use std::collections::HashMap;
use word::Word;

#[derive(Clone, Debug)]
pub struct Config {
    /// Đặt dấu kiểu mới (hoà, thuỷ) thay vì kiểu cũ (hòa, thủy).
    pub new_tone_style: bool,
    /// Gõ `w` khi chưa có nguyên âm thì ra `ư`. Tắt nếu hay gõ chữ w.
    pub w_standalone: bool,
    /// Gõ tắt: gõ khoá (chỉ chữ cái) rồi dấu cách → thay bằng nội dung.
    /// Ví dụ `"vn" → "Việt Nam"`.
    pub macros: HashMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Config { new_tone_style: true, w_standalone: true, macros: HashMap::new() }
    }
}

/// Việc mà ứng dụng cần làm sau một phím.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Không biến đổi: cứ để phím gốc đi tới ứng dụng.
    Pass,
    /// Chặn phím gốc, xoá `backspaces` ký tự rồi gõ `text`.
    Replace { backspaces: usize, text: String },
}

pub struct Engine {
    pub config: Config,
    raw: Vec<char>,
    shown: String,
}

impl Engine {
    pub fn new(config: Config) -> Self {
        Engine { config, raw: Vec::new(), shown: String::new() }
    }

    /// Chữ đang hiển thị của từ hiện tại.
    pub fn current(&self) -> &str {
        &self.shown
    }

    /// Bắt đầu từ mới (sau dấu cách, phím mũi tên, click chuột, đổi cửa sổ...).
    pub fn reset(&mut self) {
        self.raw.clear();
        self.shown.clear();
    }

    /// Backspace: hiện tại chỉ đơn giản bắt đầu lại từ.
    /// TODO: nhớ trạng thái để sửa dấu sau khi xoá.
    pub fn on_backspace(&mut self) {
        self.reset();
    }

    /// Xử lý một phím. Ký tự không phải chữ cái ASCII kết thúc từ hiện tại.
    /// Dấu cách sau một khoá gõ tắt sẽ thay khoá bằng nội dung gõ tắt.
    pub fn on_char(&mut self, c: char) -> Action {
        if !c.is_ascii_alphabetic() {
            let action = match (c, self.macro_for_current()) {
                (' ', Some(text)) => Action::Replace {
                    backspaces: self.shown.chars().count(),
                    text: format!("{text} "),
                },
                _ => Action::Pass,
            };
            self.reset();
            return action;
        }
        self.raw.push(c);
        let new = transform(&self.raw, &self.config);

        let mut expected = self.shown.clone();
        expected.push(c);
        let action = if new == expected { Action::Pass } else { diff(&self.shown, &new) };
        self.shown = new;
        action
    }

    /// Nội dung gõ tắt cho từ vừa gõ: khớp theo chữ hiện trên màn hình,
    /// rồi theo phím thô (để "vn" vẫn khớp dù Telex có biến đổi), không phân biệt hoa thường.
    fn macro_for_current(&self) -> Option<String> {
        if self.shown.is_empty() || self.config.macros.is_empty() {
            return None;
        }
        let raw: String = self.raw.iter().collect();
        let m = &self.config.macros;
        [self.shown.as_str(), raw.as_str()]
            .iter()
            .find_map(|k| m.get(*k).or_else(|| m.get(&k.to_lowercase())))
            .cloned()
    }
}

/// Dựng lại từ từ chuỗi phím thô.
pub fn transform(raw: &[char], cfg: &Config) -> String {
    let mut w = Word::default();
    for &k in raw {
        telex::apply(&mut w, k, cfg);
    }
    w.fix_uo();
    w.render(cfg.new_tone_style)
}

fn diff(old: &str, new: &str) -> Action {
    let common = old.chars().zip(new.chars()).take_while(|(a, b)| a == b).count();
    Action::Replace {
        backspaces: old.chars().count() - common,
        text: new.chars().skip(common).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(raw: &str) -> String {
        transform(&raw.chars().collect::<Vec<_>>(), &Config::default())
    }

    fn t_old(raw: &str) -> String {
        let cfg = Config { new_tone_style: false, ..Config::default() };
        transform(&raw.chars().collect::<Vec<_>>(), &cfg)
    }

    #[test]
    fn basic_words() {
        assert_eq!(t("vieetj"), "việt");
        assert_eq!(t("tieengs"), "tiếng");
        assert_eq!(t("nguyeenx"), "nguyễn");
        assert_eq!(t("dduwowngf"), "đường");
        assert_eq!(t("nguoiwf"), "người");
        assert_eq!(t("thuyeenf"), "thuyền");
        assert_eq!(t("toans"), "toán");
        assert_eq!(t("hoangf"), "hoàng");
        assert_eq!(t("ngoaif"), "ngoài");
    }

    #[test]
    fn horn_rules() {
        assert_eq!(t("muaw"), "mưa");
        assert_eq!(t("quawn"), "quăn");
        assert_eq!(t("xoawn"), "xoăn");
        assert_eq!(t("cuwus"), "cứu");
        assert_eq!(t("thuowng"), "thương");
    }

    #[test]
    fn uw_then_o_becomes_uo_horn() {
        assert_eq!(t("tuwong"), "tương");
        assert_eq!(t("nguwoif"), "người");
        assert_eq!(t("dduwocj"), "được");
        assert_eq!(t("huwou"), "hươu");
        assert_eq!(t("hwong"), "hương");
        assert_eq!(t("tuwongf"), "tường");
        // Gõ đủ "uwow" hay "uow" vẫn đúng như trước.
        assert_eq!(t("nguwowif"), "người");
        assert_eq!(t("thuowng"), "thương");
        // "ưo" ở cuối từ: chờ người gõ quyết định.
        assert_eq!(t("tuwo"), "tưo");
        // Các vần ư khác không bị ảnh hưởng.
        assert_eq!(t("huwu"), "hưu");
        assert_eq!(t("muwa"), "mưa");
        assert_eq!(t("luwux"), "lữu");
    }

    #[test]
    fn engine_actions_for_uw_word() {
        // Mô phỏng đúng những gì hook gửi đi khi gõ "tuwong".
        let mut e = Engine::new(Config::default());
        let mut screen = String::new();
        for c in "tuwong".chars() {
            match e.on_char(c) {
                Action::Pass => screen.push(c),
                Action::Replace { backspaces, text } => {
                    for _ in 0..backspaces {
                        screen.pop();
                    }
                    screen.push_str(&text);
                }
            }
        }
        assert_eq!(screen, "tương");
    }

    #[test]
    fn qu_gi() {
        assert_eq!(t("quys"), "quý");
        assert_eq!(t("gif"), "gì");
        assert_eq!(t("giaf"), "già");
        assert_eq!(t("gieengs"), "giếng");
    }

    #[test]
    fn tone_style() {
        assert_eq!(t("hoaf"), "hoà");
        assert_eq!(t_old("hoaf"), "hòa");
        assert_eq!(t("thuyr"), "thuỷ");
        assert_eq!(t_old("thuyr"), "thủy");
        assert_eq!(t("khoer"), "khoẻ");
        assert_eq!(t("maif"), "mài");
    }

    #[test]
    fn undo_by_repeating() {
        assert_eq!(t("ass"), "as");
        assert_eq!(t("aaa"), "aa");
        assert_eq!(t("ddd"), "dd");
        assert_eq!(t("aww"), "aw");
        assert_eq!(t("asz"), "a");
    }

    #[test]
    fn case() {
        assert_eq!(t("Vieetj"), "Việt");
        assert_eq!(t("DDaay"), "Đây");
        assert_eq!(t("VIEETJ"), "VIỆT");
    }

    #[test]
    fn standalone_w() {
        assert_eq!(t("w"), "ư");
        assert_eq!(t("wf"), "ừ");
        assert_eq!(t("tw"), "tư");
        let cfg = Config { w_standalone: false, ..Config::default() };
        assert_eq!(transform(&['w'], &cfg), "w");
    }

    #[test]
    fn no_vowel_keeps_keys() {
        assert_eq!(t("s"), "s");
        assert_eq!(t("str"), "str");
    }

    #[test]
    fn macros() {
        let mut cfg = Config::default();
        cfg.macros.insert("vn".into(), "Việt Nam".into());
        cfg.macros.insert("ko".into(), "không".into());
        let mut e = Engine::new(cfg);
        let mut typed = |s: &str| {
            let mut last = Action::Pass;
            for c in s.chars() {
                last = e.on_char(c);
            }
            last
        };
        assert_eq!(typed("vn "), Action::Replace { backspaces: 2, text: "Việt Nam ".into() });
        assert_eq!(typed("VN "), Action::Replace { backspaces: 2, text: "Việt Nam ".into() });

        assert_eq!(typed("ko "), Action::Replace { backspaces: 2, text: "không ".into() });
        assert_eq!(typed("abc "), Action::Pass);
        // Dấu câu không kích hoạt gõ tắt.
        assert_eq!(typed("vn."), Action::Pass);
    }

    #[test]
    fn engine_actions() {
        let mut e = Engine::new(Config::default());
        assert_eq!(e.on_char('a'), Action::Pass);
        assert_eq!(e.on_char('s'), Action::Replace { backspaces: 1, text: "á".into() });
        assert_eq!(e.on_char('n'), Action::Pass);
        assert_eq!(e.current(), "án");
        assert_eq!(e.on_char(' '), Action::Pass);
        assert_eq!(e.current(), "");
    }
}
