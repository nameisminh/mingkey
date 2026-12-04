//! mingkey-engine: bộ xử lý gõ tiếng Việt (Telex) thuần Rust.
//!
//! Lõi xử lý (`ukengine`) được dịch từ UniKey của Phạm Kim Long (LGPL).
//! Engine không biết gì về hệ điều hành: nhận từng phím, trả về việc cần làm —
//! để phím đi qua, hoặc xoá N ký tự rồi gõ chuỗi mới.
//!
//! ```
//! use mingkey_engine::{Engine, Config};
//! let mut e = Engine::new(Config::default());
//! for c in "vieetj".chars() { e.on_char(c); }
//! assert_eq!(e.current(), "việt");
//! ```

mod dict;
mod ukengine;

pub use dict::{Habits, warm_up};
use std::collections::HashMap;
use ukengine::{Options, UkEngine, WORD_BREAK};

#[derive(Clone, Debug)]
pub struct Config {
    /// Đặt dấu kiểu mới (hoà, thuỷ) thay vì kiểu cũ (hòa, thủy).
    pub new_tone_style: bool,
    /// Gõ `w` khi chưa có nguyên âm thì ra `ư`. Tắt nếu hay gõ chữ w.
    pub w_standalone: bool,
    /// Kiểm tra chính tả: từ không phải tiếng Việt thì thôi bỏ dấu.
    pub spell_check: bool,
    /// Khi kết thúc một từ sai chính tả, trả lại đúng các phím đã gõ
    /// (vd. gõ "windows" không bị thành "ưindows").
    pub auto_restore: bool,
    /// Tự viết hoa chữ đầu câu: sau `.` `!` `?` rồi dấu cách.
    pub cap_sentence: bool,
    /// Tự viết hoa chữ đầu dòng: sau khi xuống dòng (Enter).
    pub cap_newline: bool,
    /// Gõ tắt: gõ khoá (chỉ chữ cái) rồi dấu cách → thay bằng nội dung.
    /// Ví dụ `"vn" → "Việt Nam"`.
    pub macros: HashMap<String, String>,
    /// Gõ xong một từ sai thì sửa thành từ tiếng Việt gần nhất ("nhacjccc" → "nhạc", "biern" → "biển").
    pub auto_correct: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            new_tone_style: true,
            w_standalone: true,
            spell_check: true,
            auto_restore: true,
            cap_sentence: false,
            cap_newline: false,
            macros: HashMap::new(),
            auto_correct: true,
        }
    }
}

/// Gợi ý để hiện cho người dùng.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Suggestions {
    /// Các từ, đã viết hoa theo chữ đang gõ.
    pub words: Vec<String>,
    /// `true`: gợi ý cho từ đang gõ dở; `false`: đoán từ tiếp theo (chưa gõ gì).
    pub completing: bool,
}

impl Config {
    fn options(&self) -> Options {
        Options {
            free_marking: true,
            modern_style: self.new_tone_style,
            spell_check: self.spell_check,
            auto_restore: self.auto_restore,
            w_standalone: self.w_standalone,
        }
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
    uk: UkEngine,
    /// Vừa gõ dấu kết thúc câu (. ! ?).
    sentence_end: bool,
    /// Chữ cái gõ tiếp theo sẽ được viết hoa.
    pending_cap: bool,
    /// Vừa phục hồi từ: các chữ gõ tiếp của từ này giữ nguyên, không thêm dấu.
    skip_word: bool,
    /// Từ đang gõ khi tắt tiếng Việt (để gõ tắt vẫn chạy).
    plain: String,
    /// Từ vừa gõ xong (trong từ điển), để đoán từ tiếp theo.
    prev: Option<String>,
    /// Cặp (từ trước, từ vừa gõ xong) chờ ứng dụng lấy để học thói quen.
    typed: Option<(Option<String>, String)>,
}

impl Engine {
    pub fn new(config: Config) -> Self {
        let uk = UkEngine::new(config.options());
        Engine {
            config,
            uk,
            sentence_end: false,
            pending_cap: false,
            skip_word: false,
            plain: String::new(),
            prev: None,
            typed: None,
        }
    }

    /// Lấy từ vừa gõ xong (và từ đứng trước nó) để học thói quen.
    pub fn take_typed(&mut self) -> Option<(Option<String>, String)> {
        self.typed.take()
    }

    /// Kết thúc từ `word` (đang hiện trên màn hình) bằng ký tự `brk`.
    fn commit(&mut self, word: Option<String>, brk: Option<char>) {
        let word = word.filter(|w| dict::known(w)).map(|w| w.to_lowercase());
        if let Some(w) = &word {
            self.typed = Some((self.prev.clone(), w.clone()));
        }
        // Qua dấu câu (trừ dấu phẩy) thì không đoán nối tiếp nữa.
        self.prev = if matches!(brk, Some(' ' | ',')) { word } else { None };
    }

    /// Từ sửa cho từ sai đang gõ, đã viết hoa theo phím gõ.
    fn correction(&self) -> Option<String> {
        if !self.config.auto_correct || self.skip_word || !self.uk.word_invalid() {
            return None;
        }
        let keys = self.uk.current_keys();
        let word = dict::correct(&keys)?;
        Some(dict::match_case(&self.render(word), &keys))
    }

    /// Viết từ trong từ điển theo kiểu đặt dấu đang dùng (hoà / hòa).
    fn render(&self, word: &str) -> String {
        let Some(keys) = dict::to_telex(word) else { return word.to_string() };
        let cfg = Config {
            new_tone_style: self.config.new_tone_style,
            w_standalone: true,
            spell_check: true,
            auto_restore: false,
            cap_sentence: false,
            cap_newline: false,
            macros: HashMap::new(),
            auto_correct: false,
        };
        transform(&keys.chars().collect::<Vec<_>>(), &cfg)
    }

    /// Gợi ý: các từ hợp với phần đang gõ, hoặc (chưa gõ gì) các từ hay theo sau từ vừa gõ.
    pub fn suggestions(&self, habits: &Habits, n: usize) -> Suggestions {
        if self.skip_word {
            return Suggestions::default();
        }
        let shown = self.current();
        if shown.is_empty() {
            let Some(prev) = &self.prev else { return Suggestions::default() };
            let like = if self.pending_cap { "A" } else { "a" };
            let words = habits.predict(prev, n).into_iter().map(|w| dict::match_case(&self.render(w), like)).collect();
            return Suggestions { words, completing: false };
        }
        let words = habits
            .complete(&shown, self.prev.as_deref(), n)
            .into_iter()
            .map(|w| dict::match_case(&self.render(w), &shown))
            .collect();
        Suggestions { words, completing: true }
    }

    /// Chọn một gợi ý: thay từ đang gõ (nếu có) bằng `word` và một dấu cách.
    pub fn accept(&mut self, word: &str) -> Action {
        let backspaces = self.current().chars().count();
        self.uk.reset();
        self.skip_word = false;
        self.pending_cap = false;
        self.sentence_end = false;
        self.commit(Some(word.to_string()), Some(' '));
        Action::Replace { backspaces, text: format!("{word} ") }
    }

    /// Chữ đang hiển thị của từ hiện tại.
    pub fn current(&self) -> String {
        self.uk.current_word()
    }

    /// Bắt đầu lại (phím mũi tên, click chuột, đổi cửa sổ...).
    pub fn reset(&mut self) {
        self.uk.reset();
        self.sentence_end = false;
        self.pending_cap = false;
        self.skip_word = false;
        self.plain.clear();
        self.prev = None;
    }

    /// Xuống dòng (Enter): bắt đầu từ mới, chữ đầu dòng sẽ viết hoa nếu bật `cap_newline`.
    pub fn on_newline(&mut self) {
        self.reset();
        self.pending_cap = self.config.cap_newline;
    }

    /// Backspace: engine nhớ trạng thái nên xoá rồi gõ tiếp vẫn bỏ dấu đúng.
    pub fn on_backspace(&mut self) -> Action {
        self.sentence_end = false;
        self.pending_cap = false;
        if self.current().is_empty() {
            self.prev = None;
        }
        to_action(self.uk.process_backspace(), None)
    }

    /// Ghi nhận dấu câu / dấu cách để biết chữ tiếp theo có phải đầu câu không.
    fn track_punct(&mut self, c: Option<char>) {
        match c {
            Some('.' | '!' | '?') => {
                self.sentence_end = true;
                self.pending_cap = false;
            }
            Some(' ') => {
                if self.sentence_end && self.config.cap_sentence {
                    self.pending_cap = true;
                }
                self.sentence_end = false;
            }
            _ => {
                self.sentence_end = false;
                self.pending_cap = false;
            }
        }
    }

    /// Xử lý một phím: chữ cái, dấu cách hoặc dấu câu.
    /// Ký tự khác (số, ký hiệu lạ) kết thúc từ hiện tại.
    /// Dấu cách sau một khoá gõ tắt sẽ thay khoá bằng nội dung gõ tắt.
    pub fn on_char(&mut self, c: char) -> Action {
        self.uk.opts = self.config.options();
        if c.is_ascii_alphabetic() {
            self.sentence_end = false;
            if self.skip_word {
                self.pending_cap = false;
                return Action::Pass;
            }
            if std::mem::take(&mut self.pending_cap) && c.is_ascii_lowercase() {
                // Chữ đầu câu / đầu dòng: xử lý như đã gõ chữ hoa, rồi thay chữ thường trên màn hình.
                let upper = c.to_ascii_uppercase();
                return match self.uk.process(upper) {
                    None => Action::Replace { backspaces: 0, text: upper.to_string() },
                    r => to_action(r, Some(c)),
                };
            }
            return to_action(self.uk.process(c), Some(c));
        }
        self.track_punct(Some(c));
        if std::mem::take(&mut self.skip_word) {
            self.uk.reset();
            self.prev = None;
            return Action::Pass;
        }
        if c == ' '
            && let Some(text) = self.macro_for_current()
        {
            let backspaces = self.current().chars().count();
            self.uk.reset();
            self.prev = None;
            return Action::Replace { backspaces, text: format!("{text} ") };
        }
        if !WORD_BREAK.contains(&c) {
            self.uk.reset();
            self.prev = None;
            return Action::Pass;
        }
        let shown = self.current();
        if shown.is_empty() {
            if c != ' ' {
                self.prev = None;
            }
            return to_action(self.uk.process(c), Some(c));
        }
        if let Some(fix) = self.correction() {
            self.uk.reset();
            let action = Action::Replace { backspaces: shown.chars().count(), text: format!("{fix}{c}") };
            self.commit(Some(fix), Some(c));
            return action;
        }
        let valid = !self.uk.word_invalid();
        let action = to_action(self.uk.process(c), Some(c));
        self.commit(valid.then_some(shown), Some(c));
        action
    }

    /// Kết thúc từ bằng một phím ngoài chữ cái (dấu câu, số...). `c`: ký tự nếu biết.
    /// Nếu từ vừa gõ sai chính tả thì trả về lệnh khôi phục phím;
    /// ứng dụng phải gửi lại phím gốc *sau* phần thay thế.
    pub fn on_word_break(&mut self, c: Option<char>) -> Action {
        self.track_punct(c);
        if std::mem::take(&mut self.skip_word) {
            self.uk.reset();
            self.prev = None;
            return Action::Pass;
        }
        self.uk.opts = self.config.options();
        let shown = self.current();
        if let Some(fix) = self.correction() {
            self.uk.reset();
            let action = Action::Replace { backspaces: shown.chars().count(), text: fix.clone() };
            self.commit(Some(fix), c);
            return action;
        }
        let valid = !self.uk.word_invalid();
        self.commit((valid && !shown.is_empty()).then_some(shown), c);
        let action = match self.uk.process(' ') {
            Some((backspaces, mut text)) if text.ends_with(' ') => {
                text.pop();
                Action::Replace { backspaces, text }
            }
            _ => Action::Pass,
        };
        self.uk.reset();
        action
    }

    /// Phục hồi từ đang gõ về đúng các phím đã bấm ("vieetj" → "việt" → "vieetj").
    /// Các chữ gõ tiếp của từ này giữ nguyên, tới khi hết từ.
    pub fn restore_word(&mut self) -> Action {
        let shown = self.current();
        let keys = self.uk.current_keys();
        if shown.is_empty() || shown == keys {
            return Action::Pass;
        }
        self.reset();
        self.skip_word = true;
        Action::Replace { backspaces: shown.chars().count(), text: keys }
    }

    /// Một phím khi đang *tắt* tiếng Việt: chữ đi thẳng, chỉ theo dõi để gõ tắt vẫn chạy.
    pub fn on_plain_char(&mut self, c: char) -> Action {
        if c.is_ascii_alphabetic() {
            self.plain.push(c);
            return Action::Pass;
        }
        let word = std::mem::take(&mut self.plain);
        if c == ' ' && !word.is_empty() {
            let m = &self.config.macros;
            if let Some(text) = m.get(&word).or_else(|| m.get(&word.to_lowercase())) {
                return Action::Replace { backspaces: word.chars().count(), text: format!("{text} ") };
            }
        }
        Action::Pass
    }

    /// Backspace khi đang tắt tiếng Việt.
    pub fn on_plain_backspace(&mut self) {
        self.plain.pop();
    }

    /// Nội dung gõ tắt cho từ vừa gõ: khớp theo chữ hiện trên màn hình,
    /// rồi theo phím thô (để "vn" vẫn khớp dù Telex có biến đổi), không phân biệt hoa thường.
    fn macro_for_current(&self) -> Option<String> {
        if self.config.macros.is_empty() {
            return None;
        }
        let shown = self.current();
        if shown.is_empty() {
            return None;
        }
        let raw = self.uk.current_keys();
        let m = &self.config.macros;
        [shown.as_str(), raw.as_str()]
            .iter()
            .find_map(|k| m.get(*k).or_else(|| m.get(&k.to_lowercase())))
            .cloned()
    }
}

fn to_action(r: Option<(usize, String)>, typed: Option<char>) -> Action {
    match r {
        None => Action::Pass,
        // Kết quả đúng bằng phím vừa gõ: để phím đi qua cho nhẹ.
        Some((0, text)) if typed.is_some_and(|c| text.chars().eq([c])) => Action::Pass,
        Some((backspaces, text)) => Action::Replace { backspaces, text },
    }
}

/// Gõ một chuỗi phím và trả về chữ trên màn hình (dùng để thử).
pub fn transform(raw: &[char], cfg: &Config) -> String {
    let mut e = Engine::new(cfg.clone());
    let mut screen: Vec<char> = Vec::new();
    for &c in raw {
        match e.on_char(c) {
            Action::Pass => screen.push(c),
            Action::Replace { backspaces, text } => {
                screen.truncate(screen.len().saturating_sub(backspaces));
                screen.extend(text.chars());
            }
        }
    }
    screen.into_iter().collect()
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

    fn screen(e: &mut Engine, screen: &mut String, a: Action, typed: Option<char>) {
        match a {
            Action::Pass => screen.extend(typed),
            Action::Replace { backspaces, text } => {
                for _ in 0..backspaces {
                    screen.pop();
                }
                screen.push_str(&text);
            }
        }
        let _ = e;
    }

    #[test]
    fn restore_word() {
        let mut e = Engine::new(Config::default());
        let mut s = String::new();
        for c in "vieetj".chars() {
            let a = e.on_char(c);
            screen(&mut e, &mut s, a, Some(c));
        }
        assert_eq!(s, "việt");
        let a = e.restore_word();
        screen(&mut e, &mut s, a, None);
        assert_eq!(s, "vieetj");
        // Gõ tiếp trong từ này: giữ nguyên, không thêm dấu.
        for c in "s ".chars() {
            let a = e.on_char(c);
            screen(&mut e, &mut s, a, Some(c));
        }
        // Từ sau lại gõ tiếng Việt bình thường.
        for c in "vieetj".chars() {
            let a = e.on_char(c);
            screen(&mut e, &mut s, a, Some(c));
        }
        assert_eq!(s, "vieetjs việt");
        // Không có gì để phục hồi.
        let mut e = Engine::new(Config::default());
        assert_eq!(e.restore_word(), Action::Pass);
        e.on_char('a');
        assert_eq!(e.restore_word(), Action::Pass);
    }

    #[test]
    fn macros_when_vietnamese_off() {
        let mut cfg = Config::default();
        cfg.macros.insert("vn".into(), "Việt Nam".into());
        let mut e = Engine::new(cfg);
        let mut s = String::new();
        for c in "vnx vn ".chars() {
            let a = e.on_plain_char(c);
            screen(&mut e, &mut s, a, Some(c));
        }
        assert_eq!(s, "vnx Việt Nam ");
        // Xoá bớt rồi gõ lại vẫn khớp.
        let mut s = String::new();
        for c in "vnn".chars() {
            let a = e.on_plain_char(c);
            screen(&mut e, &mut s, a, Some(c));
        }
        e.on_plain_backspace();
        s.pop();
        let a = e.on_plain_char(' ');
        screen(&mut e, &mut s, a, Some(' '));
        assert_eq!(s, "Việt Nam ");
    }

    /// Gõ tự do: dấu thanh, mũ, móc, đ gõ ở đâu trong từ cũng được.
    #[test]
    fn free_order() {
        for (raw, want) in [
            ("cuoojc", "cuộc"), ("cuojoc", "cuộc"), ("cuocoj", "cuộc"), ("cuocjo", "cuộc"),
            ("nguoiwf", "người"), ("nguoifw", "người"), ("truongwf", "trường"),
            ("tiengse", "tiếng"), ("vietje", "việt"), ("motjo", "một"), ("docjd", "đọc"),
            ("dauafd", "đầu"), ("nuocsw", "nước"), ("ruowuj", "rượu"), ("nhungxw", "những"),
            ("chuyeren", "chuyển"), ("giuaxw", "giữa"), ("khongro", "khổng"), ("nguyenxe", "nguyễn"),
        ] {
            assert_eq!(t(raw), want, "{raw}");
        }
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
        assert_eq!(t("uw"), "ư");
        assert_eq!(t("Uw"), "Ư");
        assert_eq!(t("muaw"), "mưa");
        assert_eq!(t("quawn"), "quăn");
        assert_eq!(t("xoawn"), "xoăn");
        assert_eq!(t("cuwus"), "cứu");
        assert_eq!(t("thuowng"), "thương");
        assert_eq!(t("ow"), "ơ");
        assert_eq!(t("aw"), "ă");
    }

    #[test]
    fn uw_then_o_becomes_uo_horn() {
        assert_eq!(t("tuwong"), "tương");
        assert_eq!(t("nguwoif"), "người");
        assert_eq!(t("dduwocj"), "được");
        assert_eq!(t("huwou"), "hươu");
        assert_eq!(t("hwong"), "hương");
        assert_eq!(t("tuwongf"), "tường");
        assert_eq!(t("nguwowif"), "người");
        assert_eq!(t("thuowng"), "thương");
        // "ưo" ở cuối từ: chờ người gõ quyết định.
        assert_eq!(t("tuwo"), "tưo");
        assert_eq!(t("huwu"), "hưu");
        assert_eq!(t("muwa"), "mưa");
        assert_eq!(t("luwux"), "lữu");
    }

    #[test]
    fn engine_actions_for_uw_word() {
        let mut e = Engine::new(Config::default());
        assert_eq!(e.on_char('u'), Action::Pass);
        assert_eq!(e.on_char('w'), Action::Replace { backspaces: 1, text: "ư".into() });
        assert_eq!(e.current(), "ư");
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
    fn tone_moves_while_typing() {
        assert_eq!(t("hoafn"), "hoàn");
        assert_eq!(t("muaf"), "mùa");
        assert_eq!(t("tieesng"), "tiếng");
    }

    #[test]
    fn undo_by_repeating() {
        assert_eq!(t("ass"), "as");
        assert_eq!(t("aaa"), "aa");
        assert_eq!(t("ddd"), "dd");
        assert_eq!(t("aww"), "aw");
        assert_eq!(t("asz"), "a");
        assert_eq!(t("ww"), "w");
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
        assert_eq!(transform(&"uw".chars().collect::<Vec<_>>(), &cfg), "ư");
    }

    #[test]
    fn no_vowel_keeps_keys() {
        assert_eq!(t("s"), "s");
        assert_eq!(t("str"), "str");
    }

    #[test]
    fn spell_check_and_restore() {
        // Từ tiếng Anh: gõ xong dấu cách thì trả lại đúng phím đã gõ.
        assert_eq!(t("windows "), "windows ");
        assert_eq!(t("class "), "class ");
        assert_eq!(t("tieengs "), "tiếng ");
        let cfg = Config { auto_restore: false, ..Config::default() };
        assert_eq!(transform(&"windows ".chars().collect::<Vec<_>>(), &cfg), "ưindows ");
    }

    #[test]
    fn backspace_keeps_state() {
        let mut e = Engine::new(Config::default());
        for c in "toans".chars() {
            e.on_char(c);
        }
        assert_eq!(e.current(), "toán");
        // Xoá "n": dấu chuyển từ a về o (toá → tóa kiểu cũ, kiểu mới vẫn toá).
        assert_eq!(e.on_backspace(), Action::Pass);
        assert_eq!(e.current(), "toá");
        e.on_char('n');
        assert_eq!(e.current(), "toán");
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
    fn auto_capitalize() {
        let cfg = Config { cap_sentence: true, cap_newline: true, ..Config::default() };
        let tc = |s: &str| transform(&s.chars().collect::<Vec<_>>(), &cfg);
        assert_eq!(tc("xin chaof. tooi laf minh"), "xin chào. Tôi là minh");
        assert_eq!(tc("thees aj? dduwowcj! ok"), "thế ạ? Được! Ok");
        // Không có dấu cách sau dấu chấm (vd. tên miền) thì không viết hoa.
        assert_eq!(tc("google.com"), "google.com");
        // Tắt thì giữ nguyên.
        assert_eq!(t("xin chaof. tooi"), "xin chào. tôi");

        let mut e = Engine::new(cfg);
        e.on_newline();
        assert_eq!(e.on_char('v'), Action::Replace { backspaces: 0, text: "V".into() });
        for c in "ieetj".chars() {
            e.on_char(c);
        }
        assert_eq!(e.current(), "Việt");
        // Dấu chấm qua on_word_break (hook không biết ký tự thì không viết hoa).
        e.on_word_break(Some('.'));
        e.on_char(' ');
        assert_eq!(e.on_char('a'), Action::Replace { backspaces: 0, text: "A".into() });
    }

    #[test]
    fn auto_correct() {
        for (raw, want) in [
            ("nhacjccc ", "nhạc "), ("biern ", "biển "), ("Thuongf ", "Thường "), ("nguoif,", "người,"),
            ("duocj ", "được "), ("vieejtt ", "việt "), ("tiengs nhacjc ", "tiếng nhạc "),
            ("windows ", "windows "), ("hello ", "hello "), ("bien ", "bien "), ("class ", "class "),
        ] {
            assert_eq!(t(raw), want, "{raw}");
        }
        let cfg = Config { auto_correct: false, ..Config::default() };
        assert_eq!(transform(&"biern ".chars().collect::<Vec<_>>(), &cfg), "biern ");
        // Dấu câu qua on_word_break: thay từ, ứng dụng tự gửi lại phím dấu câu.
        let mut e = Engine::new(Config::default());
        for c in "biern".chars() {
            e.on_char(c);
        }
        assert_eq!(e.on_word_break(Some('.')), Action::Replace { backspaces: 4, text: "biển".into() });
    }

    /// Mọi từ trong từ điển phải gõ ra được bằng Telex (bắt lỗi chính tả trong danh sách từ).
    #[test]
    fn dictionary_words_are_typeable() {
        let e = Engine::new(Config { new_tone_style: false, ..Config::default() });
        let bad: Vec<String> = dict::all_words()
            .filter(|w| dict::to_telex(&e.render(w)) != dict::to_telex(w))
            .map(|w| format!("{w} → {}", e.render(w)))
            .collect();
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn suggest_and_accept() {
        let h = Habits::default();
        let mut e = Engine::new(Config::default());
        let mut s = String::new();
        for c in "Trw".chars() {
            let a = e.on_char(c);
            screen(&mut e, &mut s, a, Some(c));
        }
        assert_eq!(s, "Trư");
        let sug = e.suggestions(&h, 5);
        assert!(sug.completing);
        assert_eq!(sug.words[0], "Trước");
        let a = e.accept(&sug.words[0]);
        screen(&mut e, &mut s, a, None);
        assert_eq!(s, "Trước ");
        assert_eq!(e.take_typed(), Some((None, "trước".into())));
        // Chưa gõ gì: đoán từ tiếp theo.
        for c in "vieetj ".chars() {
            let a = e.on_char(c);
            screen(&mut e, &mut s, a, Some(c));
        }
        let sug = e.suggestions(&h, 3);
        assert!(!sug.completing);
        assert!(sug.words.contains(&"nam".to_string()), "{sug:?}");
        let a = e.accept("nam");
        screen(&mut e, &mut s, a, None);
        assert_eq!(s, "Trước việt nam ");
        // Kiểu đặt dấu mới.
        let mut e = Engine::new(Config::default());
        for c in "hoa".chars() {
            e.on_char(c);
        }
        let sug = e.suggestions(&h, 10);
        assert!(sug.words.contains(&"hoà".to_string()), "{sug:?}");
        // Sau dấu chấm không đoán tiếp.
        for c in "f. ".chars() {
            e.on_char(c);
        }
        assert_eq!(e.suggestions(&h, 3), Suggestions::default());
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
