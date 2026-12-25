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
mod en;
mod typo;
mod ukengine;

pub use dict::{Habits, warm_up};
pub use typo::{Edit, Typos};
use std::collections::{HashMap, HashSet};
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
    /// Từ luôn giữ nguyên phím đã gõ (viết thường), vd. "rust" không thành "rút".
    pub keep_words: HashSet<String>,
    /// Gợi ý từ tiếng Anh (cả từ gõ sai): khi tắt tiếng Việt, hoặc khi từ đang gõ không phải tiếng Việt.
    pub english: bool,
    /// Học lỗi gõ riêng của người dùng (xoá rồi gõ lại, giữ từ đã tự sửa) để sửa đúng hơn.
    pub learn_typos: bool,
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
            keep_words: HashSet::new(),
            english: true,
            learn_typos: true,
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
    /// Phím thô đang hiện sau khi bỏ một lần tự sửa (Backspace ngay sau khi sửa), để xoá lùi rồi gõ lại có dấu.
    raw: Option<String>,
    /// Từ đang gõ khi tắt tiếng Việt (để gõ tắt vẫn chạy).
    plain: String,
    /// Từ vừa gõ xong (trong từ điển), để đoán từ tiếp theo.
    prev: Option<String>,
    /// Cặp (từ trước, từ vừa gõ xong) chờ ứng dụng lấy để học thói quen.
    typed: Option<(Option<String>, String)>,
    /// Vừa tự sửa một từ: (số ký tự đang hiện sau khi sửa, chữ gốc). Backspace ngay sau đó trả lại chữ gốc.
    undo: Option<(usize, String, Option<Edit>)>,
    /// Thói quen gõ (từ hay dùng): xếp gợi ý, và khi tự sửa còn phân vân thì chọn từ hay gõ.
    pub habits: Habits,
    /// Lỗi gõ người dùng hay mắc (học dần), dùng để tự sửa và gợi ý.
    pub typos: Typos,
    /// Phím của từ đang gõ ngay trước lần Backspace đầu tiên: so với chữ gõ lại để học lỗi.
    before_fix: Option<String>,
    /// Từ tiếng Anh vừa gõ xong (trong từ điển), để đoán từ tiếp theo ("thank" → you).
    prev_en: Option<String>,
    /// Cặp (từ Anh trước, từ Anh vừa gõ xong) chờ ứng dụng lấy để học thói quen.
    typed_en: Option<(Option<String>, String)>,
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
            raw: None,
            plain: String::new(),
            prev: None,
            typed: None,
            undo: None,
            habits: Habits::default(),
            typos: Typos::default(),
            before_fix: None,
            prev_en: None,
            typed_en: None,
        }
    }

    /// Lấy từ vừa gõ xong (và từ đứng trước nó) để học thói quen.
    pub fn take_typed(&mut self) -> Option<(Option<String>, String)> {
        self.typed.take()
    }

    /// Lấy từ tiếng Anh vừa gõ xong (và từ Anh đứng trước nó) để học thói quen.
    pub fn take_typed_en(&mut self) -> Option<(Option<String>, String)> {
        self.typed_en.take()
    }

    /// Quên từ vừa gõ (không đoán nối tiếp nữa).
    fn forget_prev(&mut self) {
        self.prev = None;
        self.prev_en = None;
    }

    /// Từ vừa gõ xong có phải từ tiếng Anh không: không phải tiếng Việt hợp lệ,
    /// hoặc chưa có dấu và không có trong từ điển tiếng Việt mà có trong từ điển tiếng Anh.
    fn english_word(&self, valid: bool, shown: &str) -> Option<String> {
        let keys = self.uk.current_keys();
        let english = !valid || (shown == keys && !dict::known(shown));
        (english && en::find(&keys).is_some()).then_some(keys)
    }

    /// Gợi ý tiếng Anh cho các phím `keys`, viết hoa theo phím đã gõ.
    fn english(&self, keys: &str, habits: &Habits, n: usize) -> Suggestions {
        let words = self.english_words(keys, habits, n, true);
        Suggestions { completing: !words.is_empty(), words }
    }

    /// Đoán từ tiếng Anh tiếp theo sau `prev` ("thank" → you, "good" → morning).
    fn english_next(&self, prev: &str, habits: &Habits, n: usize) -> Suggestions {
        if !self.config.english {
            return Suggestions::default();
        }
        let Some(p) = en::find(prev) else { return Suggestions::default() };
        let like = if self.pending_cap { "A" } else { "a" };
        let words = en::predict(prev, |i| habits.en_pair(p, i), habits.en_followers(p), n)
            .into_iter()
            .map(|w| if w == "i" { "I".to_string() } else { dict::match_case(w, like) })
            .collect();
        Suggestions { words, completing: false }
    }

    fn english_words(&self, keys: &str, habits: &Habits, n: usize, fuzzy: bool) -> Vec<String> {
        if !self.config.english {
            return Vec::new();
        }
        en::suggest(keys, |i| habits.en_count(i), n, fuzzy).into_iter().map(|w| dict::match_case(w, keys)).collect()
    }

    /// Kết thúc một từ bằng ký tự `brk`. `word`: chữ tiếng Việt trên màn hình (nếu là từ tiếng Việt),
    /// `english`: phím đã gõ nếu đó là từ tiếng Anh.
    fn commit(&mut self, word: Option<String>, brk: Option<char>, english: Option<&str>) {
        // Qua dấu câu (trừ dấu phẩy) thì không đoán nối tiếp nữa.
        let continues = matches!(brk, Some(' ' | ','));
        let word = word.filter(|w| dict::known(w)).map(|w| w.to_lowercase());
        if let Some(w) = &word {
            self.typed = Some((self.prev.clone(), w.clone()));
        }
        self.prev = if continues { word } else { None };
        let before = self.prev_en.take();
        if let Some(e) = english.filter(|e| en::find(e).is_some()).map(str::to_ascii_lowercase) {
            self.typed_en = Some((before, e.clone()));
            self.prev_en = continues.then_some(e);
        }
    }

    /// Từ đang gõ nằm trong danh sách giữ nguyên mà trên màn hình đã bị biến đổi: trả về phím gốc.
    fn kept_word(&self, shown: &str) -> Option<String> {
        let keys = self.uk.current_keys();
        if keys == shown {
            return None;
        }
        let lower = keys.to_lowercase();
        // Từ tiếng Anh mà Telex làm hỏng thành chữ không phải tiếng Việt ("off" → "of" vì ff là bỏ dấu):
        // trả lại đúng phím đã gõ. Chữ tiếng Việt hợp lệ ("too" → "tô") thì giữ.
        let english = self.config.auto_restore && self.uk.word_invalid() && en::find(&lower).is_some();
        (english || en::keep(&lower) || self.config.keep_words.contains(&lower)).then_some(keys)
    }

    /// Chữ sẽ hiện nếu không tự sửa (phím gốc nếu bật tự khôi phục).
    fn uncorrected(&self, shown: &str) -> String {
        if self.config.auto_restore { self.uk.current_keys() } else { shown.to_string() }
    }

    /// Từ sửa cho từ sai đang gõ, đã viết hoa theo phím gõ, kèm lỗi gõ đã sửa (nếu là lỗi bàn phím).
    /// `before`: phím của từ trước khi người dùng xoá bớt (nếu có xoá trong từ này).
    fn correction(&self, before: Option<&str>) -> Option<(String, Option<Edit>)> {
        if !self.config.auto_correct || self.skip_word {
            return None;
        }
        // Vừa xoá bớt rồi gõ lại cùng các chữ mà thiếu / sai dấu ("buổi" ← ← "oi" → buoi): trả lại từ cũ.
        if let Some(word) = before.and_then(|b| self.erased_word(b))
            && let shown = self.current()
            && word != shown.to_lowercase()
            && dict::fold(&word) == dict::fold(&shown)
            && (self.uk.word_invalid() || dict::common_rank(&shown).is_none())
        {
            return Some((dict::match_case(&word, &shown), None));
        }
        if !self.uk.word_invalid() {
            return None;
        }
        let keys = self.uk.current_keys();
        // Từ tiếng Anh (yes, two, less...) không bao giờ bị sửa thành tiếng Việt.
        if en::find(&keys).is_some() || en::keep(&keys.to_ascii_lowercase()) {
            return None;
        }
        // Từ bạn đã nhiều lần giữ nguyên (bỏ tự sửa, hay hay gõ nguyên như vậy).
        if self.habits.kept(&keys) {
            return None;
        }
        // Từ đứng trước là tiếng Anh: đang gõ câu tiếng Anh, không đoán thành tiếng Việt.
        if self.prev_en.is_some() {
            return None;
        }
        self.fix_invalid(&keys)
    }

    /// Sửa một từ không phải tiếng Việt, không nằm trong danh sách tiếng Anh.
    /// Phím trông như một từ tiếng Anh thì không tự sửa (chỉ gợi ý), kể cả khi khớp lỗi bạn hay mắc:
    /// học đủ nhiều lỗi thì từ nào cũng khớp ("dont" → "dong", "atlas" → "ất").
    fn fix_invalid(&self, keys: &str) -> Option<(String, Option<Edit>)> {
        if looks_english(keys) {
            return None;
        }
        let keys = keys.to_string();
        // Nhiều từ cùng khớp phím (tieeng + thanh...): chọn từ hợp với từ đứng trước.
        let words = dict::correct_all(&keys);
        let fit = self.prev.as_deref().and_then(|p| words.iter().find(|w| self.habits.fits(p, w)));
        if let Some(word) = fit.or(words.first()) {
            return Some((dict::match_case(&self.render(word), &keys), None));
        }
        let (word, edit) = self.keyboard_fix(&keys)?;
        Some((dict::match_case(&word, &keys), Some(edit)))
    }

    /// Từ đúng chính tả đã có trên màn hình trước khi người dùng xoá bớt (`before`: phím lúc đó).
    fn erased_word(&self, before: &str) -> Option<String> {
        let word = transform(&before.chars().collect::<Vec<_>>(), &self.plain_config()).to_lowercase();
        dict::known(&word).then_some(word)
    }

    /// Từ vừa bị xoá bớt, nếu phần đang gõ lại vẫn khớp với nó (bỏ dấu, cho sai một chữ):
    /// "buổi" ← ← → "bu", "buo", "buoi", "bủi" đều gợi ý lại "buổi".
    fn erased_match(&self) -> Option<String> {
        let word = self.erased_word(self.before_fix.as_deref()?)?;
        let shown = self.current();
        if shown.is_empty() || word == shown.to_lowercase() {
            return None;
        }
        let (w, s) = (dict::fold(&word)?, dict::fold(&shown)?);
        let close = w.starts_with(&s) || typo::classify(&s, &w).is_some();
        close.then_some(word)
    }

    /// Có thể là lỗi bàn phím không: đủ dài, có nguyên âm, không phải từ tiếng Anh, từ lóng hay từ giữ nguyên.
    fn may_be_typo(&self, keys: &str) -> bool {
        let k = keys.to_ascii_lowercase();
        k.chars().count() >= 3
            && k.chars().all(|c| c.is_ascii_lowercase())
            && k.contains(['a', 'e', 'i', 'o', 'u', 'y'])
            && !typo::is_slang(&k)
            && !self.config.keep_words.contains(&k)
            && en::find(&k).is_none()
            && !self.habits.kept(&k)
            && !doubled_consonant_inside(&k)
    }

    /// Các từ thông dụng mà `keys` có thể là bản gõ sai một phím: (từ, lỗi, chi phí, thứ hạng),
    /// xếp theo chi phí rồi độ thông dụng.
    fn typo_candidates(&self, keys: &str, max: u32) -> Vec<(String, Edit, u32, usize)> {
        let k = keys.to_ascii_lowercase();
        let cfg = self.plain_config();
        let mut out: Vec<(String, Edit, u32, usize)> = Vec::new();
        for (variant, edit, cost) in self.typos.variants(&k, max) {
            let word = transform(&variant.chars().collect::<Vec<_>>(), &cfg);
            // Từ thông dụng, hoặc từ chính người dùng hay gõ (dù ít thông dụng, vd. "sung").
            let rank = match dict::common_rank(&word) {
                Some(r) => r,
                None if self.habits.count(&word) > 0 => usize::MAX / 8,
                None => continue,
            };
            match out.iter_mut().find(|c| c.0 == word) {
                Some(c) if (cost, rank) < (c.2, c.3) => *c = (word, edit, cost, rank),
                Some(_) => {}
                None => out.push((word, edit, cost, rank)),
            }
        }
        // Từ hợp với từ đứng trước được coi như rẻ hơn một bậc; cùng chi phí thì từ người dùng
        // hay gõ đứng trước, rồi tới từ thông dụng hơn.
        out.sort_by_key(|c| (c.2 - u32::from(self.fits_prev(&c.0)), std::cmp::Reverse(self.habits.count(&c.0)), c.3));
        out
    }

    /// `word` hay đi sau từ vừa gõ (cặp có sẵn hoặc người dùng từng gõ).
    fn fits_prev(&self, word: &str) -> bool {
        self.prev.as_deref().is_some_and(|p| self.habits.fits(p, word))
    }

    /// Sửa lỗi bàn phím cho từ sai: chỉ khi chắc chắn (một ứng viên rẻ nhất, hoặc hay dùng hơn hẳn)
    /// **và** có lý do: từ sửa hợp với từ đứng trước, hoặc là lỗi hiển nhiên (phím lặp, thiếu h)
    /// hay lỗi người dùng đã mắc nhiều lần. Không thì giữ nguyên chữ, chỉ hiện từ sửa trong hộp gợi ý để người dùng tự chọn.
    fn keyboard_fix(&self, keys: &str) -> Option<(String, Edit)> {
        // Đủ chữ, chỉ chưa bỏ dấu ("dien", "truong"): không thêm bớt chữ thành từ khác ("den", "trong").
        if !self.may_be_typo(keys) || dict::only_lacks_marks(&self.current()) {
            return None;
        }
        let c = self.typo_candidates(keys, typo::AUTO_COST);
        let best = c.first()?;
        // Lỗi hiển nhiên (bấm thừa phím lặp, thiếu h của kh/nh/th, lỗi đã học nhiều lần) hoặc chỉ có
        // một từ khớp thì sửa luôn.
        // Nhiều từ cùng có thể ("sunh": sinh hay sung?) thì để từ đứng trước hoặc thói quen quyết định.
        let obvious = best.2 <= 2 || c.len() == 1 || self.habits.count(&best.0) >= 2;
        if !obvious && !self.fits_prev(&best.0) {
            return None;
        }
        let sure = match c.get(1) {
            None => true,
            Some(next) => {
                let (mine, theirs) = (self.habits.count(&best.0), self.habits.count(&next.0));
                next.2 > best.2 || mine >= theirs * 2 + 2 || (theirs == 0 && best.3 * 5 < next.3)
            }
        };
        sure.then(|| (best.0.clone(), best.1))
    }

    /// Cấu hình chỉ để dựng chữ từ phím (không tự sửa, không khôi phục), theo kiểu đặt dấu đang dùng.
    fn plain_config(&self) -> Config {
        Config {
            new_tone_style: self.config.new_tone_style,
            w_standalone: true,
            spell_check: true,
            auto_restore: false,
            cap_sentence: false,
            cap_newline: false,
            macros: HashMap::new(),
            auto_correct: false,
            keep_words: HashSet::new(),
            english: false,
            learn_typos: false,
        }
    }

    /// Viết từ trong từ điển theo kiểu đặt dấu đang dùng (hoà / hòa).
    fn render(&self, word: &str) -> String {
        let Some(keys) = dict::to_telex(word) else { return word.to_string() };
        transform(&keys.chars().collect::<Vec<_>>(), &self.plain_config())
    }

    /// Ghi nhận một lỗi gõ của người dùng.
    fn learn_typo(&mut self, e: Option<Edit>) {
        // Đảo vị trí phím dấu (gõ "hofa" thay vì "hoaf") là cách gõ tự do của Telex, không phải lỗi.
        let mark_order = matches!(e, Some(Edit::Swap(a, b)) if "sfrxjwz".contains(a) || "sfrxjwz".contains(b));
        if let Some(e) = e
            && self.config.learn_typos
            && !mark_order
        {
            self.typos.learn(e);
        }
    }

    /// Từ vừa gõ xong đúng chính tả: nếu trước đó người dùng đã xoá rồi gõ lại, học lỗi vừa sửa
    /// ("tronh" ← ← "g" → trong: gõ h thay vì g).
    fn learn_retype(&mut self, before: Option<String>, shown: &str) {
        let Some(before) = before else { return };
        if dict::common_rank(shown).is_none() {
            return;
        }
        let (b, f) = (before.to_ascii_lowercase(), self.uk.current_keys().to_ascii_lowercase());
        let n = b.chars().count();
        // Lỗi thường nằm ở cuối phần đã gõ trước khi xoá: so với phần đầu tương ứng của từ gõ lại.
        let edit = [n, n + 1, n.saturating_sub(1)].into_iter().find_map(|len| {
            let prefix: String = f.chars().take(len).collect();
            (prefix.chars().count() == len).then(|| typo::classify(&b, &prefix)).flatten()
        });
        self.learn_typo(edit);
    }

    /// Gõ xong một từ lạ (không phải tiếng Việt, không có trong danh sách tiếng Anh) và để nguyên:
    /// gõ như vậy đủ nhiều lần thì không bao giờ tự sửa từ đó. Từ đã sửa giữa chừng (xoá lùi) thì không tính.
    fn learn_kept_word(&mut self, edited: bool) {
        let keys = self.uk.current_keys();
        if self.config.learn_typos && !edited && en::find(&keys).is_none() {
            self.habits.learn_keep(&keys, dict::KEEP_TYPED);
        }
    }

    /// Gợi ý: các từ hợp với phần đang gõ, hoặc (chưa gõ gì) các từ hay theo sau từ vừa gõ.
    /// Vừa xoá bớt một từ rồi gõ lại thì từ đó đứng đầu ("buổi" ← ← "o" → buổi, ...).
    pub fn suggestions(&self, habits: &Habits, n: usize) -> Suggestions {
        // Mới gõ một chữ ("t", "g"): chưa gợi ý, để "t1", "g2" gõ ra số chứ không chọn từ.
        if self.plain.chars().count() == 1 || self.current().chars().count() == 1 {
            return Suggestions::default();
        }
        let mut s = self.base_suggestions(habits, n);
        if n > 0
            && !self.skip_word
            && let Some(word) = self.erased_match()
        {
            let word = dict::match_case(&word, &self.current());
            s.words.retain(|w| *w != word);
            s.words.insert(0, word);
            s.words.truncate(n);
            s.completing = true;
        }
        s
    }

    /// Gợi ý: các từ hợp với phần đang gõ, hoặc (chưa gõ gì) các từ hay theo sau từ vừa gõ.
    fn base_suggestions(&self, habits: &Habits, n: usize) -> Suggestions {
        if !self.plain.is_empty() {
            // Đang tắt tiếng Việt: gợi ý tiếng Anh.
            return self.english(&self.plain, habits, n);
        }
        if self.uk.current_keys().is_empty()
            && let Some(prev) = &self.prev_en
        {
            // Vừa gõ xong một từ tiếng Anh (cả khi đang tắt tiếng Việt): đoán từ tiếp theo.
            return self.english_next(prev, habits, n);
        }
        if self.skip_word {
            return Suggestions::default();
        }
        let shown = self.current();
        if !shown.is_empty() && self.uk.word_invalid() {
            // Từ không phải tiếng Việt: có thể gõ nhầm phím ("koa" → khoa), hoặc là tiếng Anh ("enviro").
            let keys = self.uk.current_keys();
            let mut words: Vec<String> = if self.config.auto_correct && self.may_be_typo(&keys) {
                self.typo_candidates(&keys, typo::SUGGEST_COST)
                    .into_iter()
                    .take(3)
                    .map(|c| dict::match_case(&c.0, &keys))
                    .collect()
            } else {
                Vec::new()
            };
            for w in self.english_words(&keys, habits, n, true) {
                if words.len() < n && !words.contains(&w) {
                    words.push(w);
                }
            }
            return Suggestions { completing: !words.is_empty(), words };
        }
        if shown.is_empty() {
            let Some(prev) = &self.prev else { return Suggestions::default() };
            let like = if self.pending_cap { "A" } else { "a" };
            let words = habits.predict(prev, n).into_iter().map(|w| dict::match_case(&self.render(w), like)).collect();
            return Suggestions { words, completing: false };
        }
        let vi: Vec<String> = habits
            .complete(&shown, self.prev.as_deref(), n)
            .into_iter()
            .map(|w| dict::match_case(&self.render(w), &shown))
            .collect();
        // Chưa gõ dấu nào (chữ trên màn hình đúng bằng phím đã gõ): có thể là tiếng Anh ("hel" → hello),
        // nên xen từ tiếng Anh vào, từ tiếng Việt đứng trước.
        let en = if shown == self.uk.current_keys() { self.english_words(&shown, habits, n, false) } else { Vec::new() };
        let mut words = Vec::with_capacity(n);
        // Từ đúng chính tả nhưng có thể gõ nhầm phím ("mam" định gõ "nam"): từ gần đó hợp với
        // từ đứng trước mà từ đang gõ thì không, đưa lên đầu.
        if let Some(prev) = &self.prev
            && self.config.auto_correct
            && shown.chars().count() >= 2
            && dict::common_rank(&shown).is_some()
            && !habits.fits(prev, &shown.to_lowercase())
        {
            let keys = self.uk.current_keys();
            for c in self.typo_candidates(&keys, typo::AUTO_COST) {
                if words.len() < 2 && habits.fits(prev, &c.0) && c.0 != shown.to_lowercase() {
                    words.push(dict::match_case(&c.0, &shown));
                }
            }
        }
        let (mut a, mut b) = (vi.into_iter(), en.into_iter());
        while words.len() < n {
            let (x, y) = (a.next(), b.next());
            if x.is_none() && y.is_none() {
                break;
            }
            for w in [x, y].into_iter().flatten() {
                if words.len() < n && !words.contains(&w) {
                    words.push(w);
                }
            }
        }
        Suggestions { completing: !words.is_empty(), words }
    }

    /// Chọn một gợi ý: thay từ đang gõ (nếu có) bằng `word` và một dấu cách.
    pub fn accept(&mut self, word: &str) -> Action {
        let typing_keys =
            if self.plain.is_empty() { self.uk.current_keys() } else { self.plain.clone() }.to_ascii_lowercase();
        let typing = if self.plain.is_empty() { self.current() } else { std::mem::take(&mut self.plain) };
        let backspaces = typing.chars().count();
        self.uk.reset();
        self.undo = None;
        self.skip_word = false;
        self.pending_cap = false;
        self.sentence_end = false;
        self.before_fix = None;
        // Chọn từ gợi ý thay cho chữ gõ sai một phím: học lỗi đó (gõ dở rồi chọn từ thì không phải lỗi).
        if let Some(meant) = dict::to_telex(&word.to_lowercase())
            && !typing_keys.is_empty()
            && !meant.starts_with(&typing_keys)
        {
            let edit = typo::classify(&typing_keys, &meant);
            self.learn_typo(edit);
        }
        self.commit(Some(word.to_string()), Some(' '), Some(word));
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
        self.raw = None;
        self.plain.clear();
        self.forget_prev();
        self.undo = None;
        self.before_fix = None;
    }

    /// Xuống dòng (Enter): bắt đầu từ mới, chữ đầu dòng sẽ viết hoa nếu bật `cap_newline`.
    /// Từ tiếng Anh cần giữ nguyên ("here") thì trả về lệnh khôi phục phím; ứng dụng gửi lại Enter sau đó.
    pub fn on_newline(&mut self) -> Action {
        let shown = self.current();
        let kept = if self.skip_word { None } else { self.kept_word(&shown) };
        self.reset();
        self.pending_cap = self.config.cap_newline;
        kept.map_or(Action::Pass, |text| Action::Replace { backspaces: shown.chars().count(), text })
    }

    /// Backspace: engine nhớ trạng thái nên xoá rồi gõ tiếp vẫn bỏ dấu đúng.
    pub fn on_backspace(&mut self) -> Action {
        // Ngay sau khi tự sửa: trả lại chữ gốc, các chữ gõ tiếp của từ này giữ nguyên.
        if let Some((backspaces, original, _)) = self.undo.take() {
            if self.config.learn_typos {
                self.habits.learn_keep(&original, dict::KEEP_UNDO);
            }
            self.reset();
            self.skip_word = true;
            self.raw = original.is_ascii().then(|| original.clone());
            return Action::Replace { backspaces, text: original };
        }
        if let Some(action) = self.retelex() {
            return action;
        }
        self.sentence_end = false;
        self.pending_cap = false;
        let keys = self.uk.current_keys();
        if keys.is_empty() {
            self.forget_prev();
            self.before_fix = None;
        } else if self.before_fix.is_none() {
            self.before_fix = Some(keys);
        }
        to_action(self.uk.process_backspace(), None)
    }

    /// Xoá lùi trong một từ đang hiện phím thô (từ sai được giữ nguyên, hay vừa bỏ tự sửa): người dùng
    /// đang tự sửa lỗi, nên phần còn lại trở lại tiếng Việt và gõ tiếp vẫn có dấu
    /// ("chuwcd" ← → "chưc", gõ s → "chức"). Từ tiếng Anh thì giữ nguyên.
    fn retelex(&mut self) -> Option<Action> {
        let raw = if self.skip_word {
            self.raw.clone()?
        } else {
            let keys = self.uk.current_keys();
            (keys.chars().count() > 1 && keys == self.current() && self.uk.word_invalid()).then_some(keys)?
        };
        let mut rest = raw.clone();
        rest.pop()?;
        if rest.is_empty() || !rest.is_ascii() || en::find(&rest.to_ascii_lowercase()).is_some() {
            return None;
        }
        let mut uk = UkEngine::new(self.config.options());
        for c in rest.chars() {
            uk.process(c);
        }
        let text = uk.current_word();
        if text == rest || uk.word_invalid() {
            return None;
        }
        self.uk = uk;
        self.skip_word = false;
        self.raw = None;
        self.before_fix.get_or_insert(raw.clone());
        Some(Action::Replace { backspaces: raw.chars().count(), text })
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
        // Gõ tiếp sau khi tự sửa (không xoá): người dùng đồng ý, học lỗi vừa sửa.
        if let Some((_, _, e)) = self.undo.take() {
            self.learn_typo(e);
        }
        self.uk.opts = self.config.options();
        if c.is_ascii_alphabetic() {
            self.sentence_end = false;
            if self.skip_word {
                self.pending_cap = false;
                if let Some(raw) = &mut self.raw {
                    raw.push(c);
                }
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
            // Trong "task bar", r là chữ cái. Để phím đi thẳng ngay khi gõ.
            if c.eq_ignore_ascii_case(&'r')
                && self.prev_en.as_deref() == Some("task")
                && self.current().eq_ignore_ascii_case("ba")
                && self.uk.current_keys().eq_ignore_ascii_case("ba")
            {
                let mut raw = self.current();
                raw.push(c);
                self.reset();
                self.skip_word = true;
                self.raw = Some(raw);
                return Action::Pass;
            }
            // "test" hay gõ hơn "tét" nhiều: giữ nguyên ngay khi gõ xong. Muốn "tét" thì gõ "tets".
            if c.eq_ignore_ascii_case(&'t') && self.uk.current_keys().eq_ignore_ascii_case("tes") {
                let backspaces = self.current().chars().count();
                let mut raw = self.uk.current_keys();
                raw.push(c);
                self.reset();
                self.skip_word = true;
                self.raw = Some(raw.clone());
                return Action::Replace { backspaces, text: raw };
            }
            return to_action(self.uk.process(c), Some(c));
        }
        self.track_punct(Some(c));
        let before_fix = self.before_fix.take();
        if std::mem::take(&mut self.skip_word) {
            self.raw = None;
            self.uk.reset();
            self.forget_prev();
            return Action::Pass;
        }
        if c == ' '
            && let Some(text) = self.macro_for_current()
        {
            let backspaces = self.current().chars().count();
            self.uk.reset();
            self.forget_prev();
            return Action::Replace { backspaces, text: format!("{text} ") };
        }
        if !WORD_BREAK.contains(&c) {
            self.uk.reset();
            self.forget_prev();
            return Action::Pass;
        }
        let shown = self.current();
        if shown.is_empty() {
            if c != ' ' {
                self.forget_prev();
            }
            return to_action(self.uk.process(c), Some(c));
        }
        if let Some(keys) = self.kept_word(&shown) {
            self.uk.reset();
            self.forget_prev();
            if c == ' ' && keys.eq_ignore_ascii_case("task") {
                self.prev_en = Some(keys.to_ascii_lowercase());
            }
            return Action::Replace { backspaces: shown.chars().count(), text: format!("{keys}{c}") };
        }
        if let Some((fix, edit)) = self.correction(before_fix.as_deref()) {
            // Đã xoá bớt trong từ này: phím thô không còn khớp màn hình, trả lại đúng chữ đang hiện.
            let original = if before_fix.is_some() { shown.clone() } else { self.uncorrected(&shown) };
            self.uk.reset();
            let action = Action::Replace { backspaces: shown.chars().count(), text: format!("{fix}{c}") };
            self.undo = Some((fix.chars().count() + 1, original, edit));
            self.commit(Some(fix), Some(c), None);
            return action;
        }
        let valid = !self.uk.word_invalid();
        if valid {
            self.learn_retype(before_fix, &shown);
        } else {
            self.learn_kept_word(before_fix.is_some());
        }
        let english = self.english_word(valid, &shown);
        let action = to_action(self.uk.process(c), Some(c));
        self.commit(valid.then_some(shown), Some(c), english.as_deref());
        action
    }

    /// Kết thúc từ bằng một phím ngoài chữ cái (dấu câu, số...). `c`: ký tự nếu biết.
    /// Nếu từ vừa gõ sai chính tả thì trả về lệnh khôi phục phím;
    /// ứng dụng phải gửi lại phím gốc *sau* phần thay thế.
    pub fn on_word_break(&mut self, c: Option<char>) -> Action {
        if let Some((_, _, e)) = self.undo.take() {
            self.learn_typo(e);
        }
        let before_fix = self.before_fix.take();
        self.track_punct(c);
        if std::mem::take(&mut self.skip_word) {
            self.raw = None;
            self.uk.reset();
            self.forget_prev();
            return Action::Pass;
        }
        self.uk.opts = self.config.options();
        let shown = self.current();
        if let Some(keys) = self.kept_word(&shown) {
            self.uk.reset();
            self.forget_prev();
            return Action::Replace { backspaces: shown.chars().count(), text: keys };
        }
        if let Some((fix, edit)) = self.correction(before_fix.as_deref()) {
            // Đã xoá bớt trong từ này: phím thô không còn khớp màn hình, trả lại đúng chữ đang hiện.
            let original = if before_fix.is_some() { shown.clone() } else { self.uncorrected(&shown) };
            self.uk.reset();
            let action = Action::Replace { backspaces: shown.chars().count(), text: fix.clone() };
            // Ứng dụng gửi lại đúng một phím dấu câu sau chữ đã sửa.
            self.undo = Some((fix.chars().count() + 1, original, edit));
            self.commit(Some(fix), c, None);
            return action;
        }
        let valid = !self.uk.word_invalid();
        if valid {
            self.learn_retype(before_fix, &shown);
        } else {
            self.learn_kept_word(before_fix.is_some());
        }
        let english = if shown.is_empty() { None } else { self.english_word(valid, &shown) };
        self.commit((valid && !shown.is_empty()).then_some(shown), c, english.as_deref());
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
        if word.is_empty() {
            // Hai dấu cách liền: vẫn đoán theo từ trước.
            if c != ' ' {
                self.forget_prev();
            }
            return Action::Pass;
        }
        self.commit(None, Some(c), Some(&word));
        if c == ' ' {
            let m = &self.config.macros;
            if let Some(text) = m.get(&word).or_else(|| m.get(&word.to_lowercase())).cloned() {
                self.forget_prev();
                return Action::Replace { backspaces: word.chars().count(), text: format!("{text} ") };
            }
        }
        Action::Pass
    }

    /// Backspace khi đang tắt tiếng Việt.
    pub fn on_plain_backspace(&mut self) {
        if self.plain.pop().is_none() {
            self.forget_prev();
        }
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

/// Có hai phụ âm giống nhau liền nhau mà chưa phải cuối từ ("apps", "happy"): kiểu chữ tiếng Anh.
/// Tiếng Việt không có phụ âm đôi (dd là phím gõ đ nên không tính), nên bỏ một chữ ở đó rồi đọc phím sau là dấu thanh ("apps" → "áp") là đoán sai.
/// Lặp ở cuối từ ("trongg") vẫn là gõ thừa bình thường.
/// Phím gõ có hình dạng của từ tiếng Anh, không thể là một âm tiết tiếng Việt gõ sai:
/// phụ âm đầu không có trong tiếng Việt (gr, st, sh, f, j, w, z: green, fast), phụ âm cuối không có
/// (b, d, g, k, l: tab, mod, cool), hay hai cụm nguyên âm (name, color).
/// Có dấu Telex chắc chắn (aa, uw, dd, nặng ở cuối) thì vẫn là tiếng Việt gõ sai (hnaan → nhân, bnaj → bạn).
fn looks_english(keys: &str) -> bool {
    const ONSETS: [&str; 27] = [
        "", "b", "c", "ch", "d", "dd", "g", "gh", "h", "k", "kh", "l", "m", "n", "ng", "ngh", "nh", "p", "ph", "q", "r", "x",
        "s", "t", "th", "tr", "v",
    ];
    const FINALS: [&str; 9] = ["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];
    let k = keys.to_ascii_lowercase();
    if k.contains("aa") || k.contains("uw") || k.contains("dd") || k.ends_with('j') {
        return false;
    }
    // w chỉ đứng sau a, o, u (aw, ow, uw), và sau nó chỉ có thể là o, a, u (uwow, uwa): two, warm, owe.
    let b = k.as_bytes();
    let bad_w = b.iter().enumerate().any(|(i, &c)| {
        c == b'w' && (i == 0 || !b"aou".contains(&b[i - 1]) || b.get(i + 1).is_some_and(|n| b"eiy".contains(n)))
    });
    if bad_w {
        return true;
    }
    let vowel = |c: char| "aeiouyw".contains(c);
    let start = k.find(vowel).unwrap_or(k.len());
    let rest = &k[start..];
    let end = rest.find(|c| !vowel(c)).unwrap_or(rest.len());
    // Đuôi tiếng Anh: guest, task, loss.
    if ["st", "sk", "sp", "ft", "ss"].iter().any(|t| rest[end..].contains(t)) {
        return true;
    }
    // Phần sau cụm nguyên âm, bỏ phím dấu thanh và chữ gõ lặp (nhajccc → c).
    let mut tail = String::new();
    for c in rest[end..].chars().filter(|c| !"sfrxjz".contains(*c)) {
        if !tail.ends_with(c) {
            tail.push(c);
        }
    }
    !ONSETS.contains(&&k[..start]) || tail.contains(vowel) || !FINALS.contains(&tail.as_str())
}

fn doubled_consonant_inside(keys: &str) -> bool {
    let k = keys.as_bytes();
    k.windows(2).enumerate().any(|(i, w)| w[0] == w[1] && !b"aeiouyd".contains(&w[0]) && i + 2 < k.len())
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

    /// Từ tiếng Anh có phụ âm đôi không bị sửa thành tiếng Việt, kể cả khi đã học "áp".
    #[test]
    fn english_double_letters() {
        let mut e = Engine::new(Config::default());
        e.habits.learn(None, "áp");
        e.habits.learn(None, "áp");
        let mut s = String::new();
        for c in "app apps off happy too trongg ".chars() {
            let a = e.on_char(c);
            screen(&mut e, &mut s, a, Some(c));
        }
        assert_eq!(s, "app apps off happy tô trong ");
        // "ap" không thanh không phải chữ tiếng Việt.
        assert!(!dict::known("ap") && dict::known("áp") && dict::known("ạt"));
    }

    #[test]
    fn auto_correct() {
        for (raw, want) in [
            ("nhacjccc ", "nhạc "), ("biern ", "biển "), ("Thuongf ", "Thường "), ("nguoif,", "người,"),
            ("duocj ", "được "), ("vieejtt ", "việt "), ("tiengs nhacjc ", "tiếng nhạc "),
            ("windows ", "windows "), ("hello ", "hello "), ("bien ", "bien "), ("class ", "class "),
            // Từ tiếng Anh thông dụng không bị sửa thành tiếng Việt.
            ("yes ", "yes "), ("two ", "two "), ("warm ", "warm "), ("owl ", "owl "), ("taste ", "taste "), ("fees ", "fees "),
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

    #[test]
    fn keyboard_typos() {
        for (raw, want) in [
            ("koa ", "khoa "), ("trongg ", "trong "), ("hnaan ", "nhân "), ("tronh ", "trong "),
            ("khoong ", "không "), ("dduowcj ", "được "), ("nhaan ", "nhân "),
            // Gõ e thay vì w (ư, ơ): e và w nằm sát nhau.
            ("huoengs ", "hướng "), ("truoengf ", "trường "), ("phuoeng ", "phương "),
            // Để nguyên: từ lóng, tiếng Anh, từ đúng chính tả, quá ngắn.
            ("ko ", "ko "), ("hok ", "hok "), ("class ", "class "), ("nam ", "nam "), ("hello ", "hello "), ("zbc ", "zbc "), ("lol ", "lol "), ("elo ", "elo "),
        ] {
            assert_eq!(t(raw), want, "{raw}");
        }
        let cfg = Config { auto_correct: false, ..Config::default() };
        assert_eq!(transform(&"koa ".chars().collect::<Vec<_>>(), &cfg), "koa ");
    }

    /// Mọi chuỗi 3 phím rồi dấu cách (có cả tự sửa lỗi bàn phím) không bao giờ làm engine sập
    /// ("zbc" từng làm lõi UniKey đọc ra ngoài mảng). Đo luôn thời gian tìm lỗi gõ.
    #[test]
    fn never_panics_and_fast() {
        let abc: Vec<char> = ('a'..='z').collect();
        let start = std::time::Instant::now();
        let mut words = 0;
        for &a in &abc {
            for &b in &abc {
                for &c in ['a', 'o', 'z', 'g', 'h', 'n'].iter() {
                    t(&format!("{a}{b}{c} "));
                    words += 1;
                }
            }
        }
        let per_word = start.elapsed() / words;
        assert!(per_word < std::time::Duration::from_millis(20), "{per_word:?} mỗi từ");
    }

    #[test]
    fn learns_own_typos() {
        // Xoá rồi gõ lại: "tronh" ← "g" → học "h thay vì g".
        let mut e = Engine::new(Config::default());
        assert_eq!(type_keys(&mut e, "tronh<g "), "trong ");
        assert_eq!(e.typos.count(Edit::Sub('h', 'g')), 1);
        // Giữ nguyên từ đã tự sửa (gõ tiếp, không xoá): học lỗi đó.
        let mut e = Engine::new(Config::default());
        type_keys(&mut e, "koa nhaf ");
        assert_eq!(e.typos.count(Edit::Missing('h')), 1);
        // Xoá ngay để trả lại chữ gốc: không học.
        let mut e = Engine::new(Config::default());
        type_keys(&mut e, "koa <");
        assert_eq!(e.typos.count(Edit::Missing('h')), 0);
        // Tắt học: không ghi gì.
        let mut e = Engine::new(Config { learn_typos: false, ..Config::default() });
        type_keys(&mut e, "tronh<g ");
        assert!(e.typos.top(5).is_empty());
    }

    #[test]
    fn no_suggestions_after_one_letter() {
        let h = Habits::default();
        let mut e = Engine::new(Config::default());
        type_keys(&mut e, "t");
        assert_eq!(e.suggestions(&h, 5), Suggestions::default());
        type_keys(&mut e, "h");
        assert!(!e.suggestions(&h, 5).words.is_empty());
        let mut e = Engine::new(Config::default());
        e.on_plain_char('g');
        assert_eq!(e.suggestions(&h, 5), Suggestions::default());
    }

    #[test]
    fn retype_after_erasing() {
        let h = Habits::default();
        // Gõ "buổi", xoá "ổi" rồi gõ tiếp: hộp gợi ý đưa "buổi" lên đầu.
        for keys in ["buooir<<", "buooir<<o", "buooir<<oo", "buooir<<oi", "buooir<<ir"] {
            let mut e = Engine::new(Config::default());
            type_keys(&mut e, keys);
            assert_eq!(e.suggestions(&h, 5).words.first().map(String::as_str), Some("buổi"), "{keys}");
        }
        // Gõ lại thiếu / sai dấu rồi kết thúc từ: sửa thành "buổi".
        for keys in ["buooir<<oi ", "buooir<<oir ", "buooir<<ooi ", "Buooir<<oi "] {
            let mut e = Engine::new(Config::default());
            let want = if keys.starts_with('B') { "Buổi " } else { "buổi " };
            assert_eq!(type_keys(&mut e, keys), want, "{keys}");
        }
        // Gõ đúng lại, hay đổi sang từ khác hẳn, thì giữ nguyên.
        let mut e = Engine::new(Config::default());
        assert_eq!(type_keys(&mut e, "buooir<<ooir "), "buổi ");
        let mut e = Engine::new(Config::default());
        assert_eq!(type_keys(&mut e, "buooir<<oonf "), "buồn ");
        // Backspace ngay sau khi sửa: trả lại chữ đã gõ.
        let mut e = Engine::new(Config::default());
        assert_eq!(type_keys(&mut e, "buooir<<oi <"), "buoi");
    }

    /// Bỏ tự sửa 2 lần (Backspace ngay sau khi sửa), hay gõ nguyên một từ lạ 3 lần: không sửa từ đó nữa.
    #[test]
    fn remembers_words_you_keep() {
        let mut e = Engine::new(Config::default());
        assert_eq!(type_keys(&mut e, "sunh <"), "sunh");
        e.reset();
        assert_eq!(type_keys(&mut e, "sunh <"), "sunh");
        e.reset();
        assert_eq!(type_keys(&mut e, "sunh "), "sunh ");
        // Lưu rồi đọc lại vẫn nhớ.
        let h = Habits::from_text(&e.habits.to_text());
        assert!(h.kept("sunh") && !h.kept("tronh"));
        // Một lần chưa đủ.
        let mut e = Engine::new(Config::default());
        type_keys(&mut e, "sunh <");
        e.reset();
        assert_eq!(type_keys(&mut e, "sunh "), "sinh ");
        // Gõ nguyên từ lạ 3 lần.
        let mut e = Engine::new(Config::default());
        type_keys(&mut e, "pubg pubg ");
        assert!(!e.habits.kept("pubg"));
        type_keys(&mut e, "pubg ");
        assert!(e.habits.kept("pubg"));
        // Tắt học (hay đang ở ô mật khẩu): không ghi gì.
        let mut e = Engine::new(Config { learn_typos: false, ..Config::default() });
        type_keys(&mut e, "sunh <");
        e.reset();
        type_keys(&mut e, "sunh <");
        e.reset();
        assert_eq!(type_keys(&mut e, "sunh "), "sinh ");
    }

    /// Tự sửa chỉ sửa chính tả tiếng Việt: từ có dáng tiếng Anh (dù không có trong danh sách) giữ nguyên.
    #[test]
    fn english_shaped_words_not_corrected() {
        for w in ["green", "fast", "name", "color", "guest", "two", "warm", "cool", "throw", "crazy", "food", "first", "task"] {
            assert!(looks_english(w), "{w}");
        }
        for (k, want) in [("hnaan", "nhân"), ("bnaj", "bạn"), ("koa", "khoa"), ("tronh", "trong"), ("biern", "biển"), ("nhajccc", "nhạc")] {
            assert!(!looks_english(k), "{k}");
            assert_eq!(t(&format!("{k} ")), format!("{want} "));
        }
    }

    /// Từ tiếng Anh ngắn hay dùng khi chơi game / lập trình: giữ nguyên, không đoán thành tiếng Việt.
    #[test]
    fn short_tech_words() {
        for w in ["mod", "mods", "tab", "dev", "bot", "repo", "git", "lag", "buff", "ping"] {
            assert_eq!(t(&format!("caif {w} ")), format!("cài {w} "), "{w}");
            let mut e = Engine::new(Config::default());
            type_keys(&mut e, w);
            let sug = e.suggestions(&Habits::default(), 5).words;
            assert!(sug.iter().all(|s| s.is_ascii()), "{w}: {sug:?}");
        }
    }

    /// Từ sai được giữ nguyên (hay vừa bỏ tự sửa), xoá lùi chữ sai rồi gõ lại: phần còn lại có dấu trở lại.
    #[test]
    fn retype_inside_raw_word() {
        for (keys, want) in [
            ("tuwf chuwcd <<", "từ chưc"),
            ("tuwf chuwcd <<s ", "từ chức "),
            ("tuwf chuwcd <<<cs ", "từ chức "),
            ("tuwf chuwcx <<s ", "từ chức "),
            // Tiếng Anh, chữ không đổi khi gõ lại: giữ nguyên.
            ("hello <<", "hell"),
            ("goods <<", "good"),
        ] {
            let mut e = Engine::new(Config::default());
            assert_eq!(type_keys(&mut e, keys), want, "{keys}");
        }
    }

    /// Tự sửa đọc từ đứng trước: sau từ tiếng Anh thì không đoán thành tiếng Việt.
    #[test]
    fn correction_reads_context() {
        assert_eq!(t("tronh "), "trong ");
        assert_eq!(t("hello tronh "), "hello tronh ");
        assert_eq!(t("open app "), "open app ");
        assert_eq!(t("hello biern "), "hello biern ");
        // Gõ lại tiếng Việt thì sửa tiếp như thường.
        assert_eq!(t("hello. xin chaof tronh "), "hello. xin chào trong ");
    }

    #[test]
    fn prefers_words_you_type() {
        // "sunh": sinh (thông dụng hơn) hay sung (h thay vì g)? Người hay gõ "sung" thì ra sung.
        assert_eq!(t("sunh "), "sinh ");
        assert_eq!(t("hocj sunh "), "học sinh ");
        let mut e = Engine::new(Config::default());
        for _ in 0..3 {
            e.habits.learn(None, "sung");
        }
        assert_eq!(type_keys(&mut e, "sunh "), "sung ");
    }

    #[test]
    fn learned_typos_fix_harder_words() {
        // Lỗi lạ (thừa "e" không sát phím nào) chưa học thì không sửa; học rồi thì sửa.
        assert_eq!(t("noeis "), "noeis ");
        let mut e = Engine::new(Config::default());
        e.typos.learn(Edit::Extra('e'));
        e.typos.learn(Edit::Extra('e'));
        assert_eq!(type_keys(&mut e, "noeis "), "nói ");
    }

    /// Dù đã học nhiều lỗi gõ, từ tiếng Anh vẫn giữ nguyên ("atlas" không thành "ất", "dont" không thành "dong").
    #[test]
    fn learned_typos_keep_english_words() {
        for w in ["atlas", "Atlas", "cursor", "matrix", "tileset", "dont", "cant", "isnt", "strong", "dog", "words", "keys"] {
            let mut e = Engine::new(Config::default());
            for c in 'a'..='z' {
                e.typos.learn(Edit::Extra(c));
                e.typos.learn(Edit::Extra(c));
            }
            e.typos.learn(Edit::Sub('t', 'g'));
            e.typos.learn(Edit::Sub('t', 'g'));
            e.habits.learn(None, "ất");
            assert_eq!(type_keys(&mut e, &format!("raats {w} ")), format!("rất {w} "));
        }
    }

    /// Gõ tiếng Việt không dấu: dù đã học nhiều lỗi "thừa phím" vẫn giữ nguyên ("dien" không thành "den").
    #[test]
    fn learned_typos_keep_unmarked_words() {
        for w in ["dien", "Dien", "ddien", "truong", "chuong", "quyen", "thuong", "nguon", "khien"] {
            let mut e = Engine::new(Config::default());
            for c in 'a'..='z' {
                e.typos.learn(Edit::Extra(c));
                e.typos.learn(Edit::Extra(c));
            }
            for h in ["den", "đen", "trong", "chung", "quen"] {
                e.habits.learn(None, h);
            }
            let s = type_keys(&mut e, &format!("{w} "));
            assert!(s == format!("{w} ") || s == "đien ", "{w}: {s}");
        }
    }

    #[test]
    fn typo_suggestions() {
        let h = Habits::default();
        let mut e = Engine::new(Config::default());
        type_keys(&mut e, "koa");
        assert!(e.suggestions(&h, 5).words.contains(&"khoa".to_string()));
    }

    /// Gõ chuỗi phím (Backspace viết là '<') vào engine, trả về màn hình.
    fn type_keys(e: &mut Engine, keys: &str) -> String {
        let mut s = String::new();
        for c in keys.chars() {
            let (a, typed) = if c == '<' { (e.on_backspace(), None) } else { (e.on_char(c), Some(c)) };
            if c == '<' && a == Action::Pass {
                s.pop();
            }
            screen(e, &mut s, a, typed);
        }
        s
    }

    #[test]
    fn backspace_undoes_auto_correct() {
        let mut e = Engine::new(Config::default());
        assert_eq!(type_keys(&mut e, "biern <"), "biern");
        // Gõ tiếp trong từ này không thêm dấu, xong từ thì giữ nguyên.
        let mut e = Engine::new(Config::default());
        assert_eq!(type_keys(&mut e, "biern <s tieengs "), "bierns tiếng ");
        // Backspace sau một phím khác thì xoá bình thường.
        let mut e = Engine::new(Config::default());
        assert_eq!(type_keys(&mut e, "biern a<"), "biển ");
        // Qua dấu câu: chữ sửa + dấu câu do ứng dụng gửi lại.
        let mut e = Engine::new(Config::default());
        for c in "biern".chars() {
            e.on_char(c);
        }
        e.on_word_break(Some('.'));
        assert_eq!(e.on_backspace(), Action::Replace { backspaces: 5, text: "biern".into() });
    }

    #[test]
    fn english_suggestions() {
        let mut h = Habits::default();
        // Đang tắt tiếng Việt: theo dõi phím thô.
        let mut e = Engine::new(Config::default());
        let mut s = String::new();
        for c in "the Enviroment".chars() {
            let a = e.on_plain_char(c);
            screen(&mut e, &mut s, a, Some(c));
        }
        let sug = e.suggestions(&h, 5);
        assert!(sug.completing);
        assert_eq!(sug.words[0], "Environment");
        let a = e.accept(&sug.words[0]);
        screen(&mut e, &mut s, a, None);
        assert_eq!(s, "the Environment ");
        let (p, w) = e.take_typed_en().unwrap();
        h.learn_en(p.as_deref(), &w);
        assert!(Habits::from_text(&h.to_text()).en_count(en::find("environment").unwrap()) == 1);

        // Đang bật tiếng Việt, gõ từ không phải tiếng Việt: vẫn gợi ý tiếng Anh, thay đúng chữ trên màn hình.
        let mut e = Engine::new(Config::default());
        let mut s = String::new();
        for c in "nessesary".chars() {
            let a = e.on_char(c);
            screen(&mut e, &mut s, a, Some(c));
        }
        let sug = e.suggestions(&h, 5);
        assert_eq!(sug.words.first().map(String::as_str), Some("necessary"), "{s} {sug:?}");
        let a = e.accept("necessary");
        screen(&mut e, &mut s, a, None);
        assert_eq!(s, "necessary ");
        // Bật tiếng Việt, phần đầu cũng có thể là tiếng Việt: xen kẽ, tiếng Việt trước.
        let sug_vi = |keys: &str| {
            let mut e = Engine::new(Config::default());
            for c in keys.chars() {
                e.on_char(c);
            }
            e.suggestions(&h, 5).words
        };
        let tha = sug_vi("tha");
        assert!(tha.contains(&"thanks".to_string()) && tha.iter().any(|w| w.starts_with("thà") || w.starts_with("thá")), "{tha:?}");
        assert!(en::find(&tha[0]).is_none(), "tiếng Việt đứng trước: {tha:?}");
        assert!(sug_vi("hel").contains(&"hello".to_string()));
        assert!(sug_vi("Hap").contains(&"Happy".to_string()));
        // Đã gõ dấu thì là tiếng Việt: không xen tiếng Anh.
        assert!(sug_vi("thas").iter().all(|w| en::find(w).is_none()), "{:?}", sug_vi("thas"));
        // Tắt tiếng Anh thì không gợi ý.
        let mut e = Engine::new(Config { english: false, ..Config::default() });
        for c in "enviro".chars() {
            e.on_plain_char(c);
        }
        assert_eq!(e.suggestions(&h, 5), Suggestions::default());
    }

    #[test]
    fn english_chat() {
        let mut h = Habits::default();
        // Gõ tiếng Anh (tắt tiếng Việt): 2 chữ đã gợi ý, từ chat lên đầu.
        let plain = |h: &Habits, keys: &str| {
            let mut e = Engine::new(Config::default());
            for c in keys.chars() {
                e.on_plain_char(c);
            }
            e.suggestions(h, 5).words
        };
        assert!(plain(&h, "th").contains(&"thanks".to_string()), "{:?}", plain(&h, "th"));
        assert_eq!(plain(&h, "thank ")[0], "you");
        assert!(plain(&h, "good ").contains(&"morning".to_string()));
        assert_eq!(plain(&h, "how are ")[0], "you");
        assert_eq!(plain(&h, "I ")[..2], ["am", "think"]);
        // Dấu chấm: không đoán nối tiếp.
        let mut e = Engine::new(Config::default());
        for c in "thank".chars() {
            e.on_plain_char(c);
        }
        e.reset();
        assert_eq!(e.suggestions(&h, 5), Suggestions::default());
        // Đang bật tiếng Việt, gõ từ tiếng Anh rồi dấu cách: vẫn đoán từ Anh tiếp theo.
        let mut e = Engine::new(Config::default());
        for c in "thank ".chars() {
            e.on_char(c);
        }
        assert_eq!(e.suggestions(&h, 5).words[0], "you");
        // Học cặp từ người dùng hay gõ.
        for _ in 0..3 {
            h.learn_en(Some("see"), "later");
        }
        assert_eq!(plain(&h, "see ")[0], "later");
        // Từ tiếng Việt thì đoán tiếng Việt như cũ.
        let mut e = Engine::new(Config::default());
        for c in "vieetj ".chars() {
            e.on_char(c);
        }
        assert!(e.suggestions(&h, 5).words.contains(&"nam".to_string()));
    }

    #[test]
    fn test_is_not_tet() {
        assert_eq!(t("test"), "test");
        assert_eq!(t("Test TEST tests testing "), "Test TEST tests testing ");
        assert_eq!(t("tets bes tes"), "tét bé té");
        assert_eq!(t("test vieetj"), "test việt");
        let mut e = Engine::new(Config::default());
        assert_eq!(type_keys(&mut e, "test<t "), "test ");
        let mut e = Engine::new(Config { cap_sentence: true, ..Config::default() });
        assert_eq!(type_keys(&mut e, "a. test"), "a. Test");
    }

    /// Từ tiếng Anh trong `en_keep.txt` giữ nguyên, và không từ nào trùng cách gõ một từ tiếng Việt thông dụng.
    #[test]
    fn english_keep_list() {
        for w in include_str!("en_keep.txt").split_whitespace() {
            assert_eq!(t(&format!("{w} ")), format!("{w} "));
        }
        let clash: Vec<_> = dict::all_words()
            .filter(|w| dict::common_rank(w).is_some())
            .filter(|w| dict::to_telex(w).is_some_and(|k| en::keep(&k)))
            .collect();
        assert!(clash.is_empty(), "{clash:?}");
        // Gõ tiếp thành từ tiếng Việt thì vẫn có dấu.
        assert_eq!(t("nowi hown rowi duwowng "), "nơi hơn rơi dương ");
        // Enter cũng trả lại phím gốc; từ tiếng Việt thì không đụng tới.
        let mut e = Engine::new(Config::default());
        type_keys(&mut e, "Here");
        assert_eq!(e.on_newline(), Action::Replace { backspaces: 2, text: "Here".into() });
        type_keys(&mut e, "vieetj");
        assert_eq!(e.on_newline(), Action::Pass);
    }

    #[test]
    fn task_bar_keeps_r() {
        assert_eq!(t("task bar"), "task bar");
        assert_eq!(t("Task Bar "), "Task Bar ");
        assert_eq!(t("taskbar "), "taskbar ");
        assert_eq!(t("bar"), "bả");
        assert_eq!(t("task bar bar"), "task bar bả");
    }

    #[test]
    fn keep_words() {
        let cfg = Config { keep_words: ["rust", "data"].map(String::from).into(), ..Config::default() };
        let tc = |s: &str| transform(&s.chars().collect::<Vec<_>>(), &cfg);
        assert_eq!(tc("rust data Rust "), "rust data Rust ");
        assert_eq!(tc("rus "), "rú ");
        assert_eq!(t("rust "), "rút ");
        let mut e = Engine::new(cfg);
        for c in "data".chars() {
            e.on_char(c);
        }
        assert_eq!(e.on_word_break(Some(',')), Action::Replace { backspaces: 3, text: "data".into() });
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
