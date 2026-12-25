//! Từ điển âm tiết thông dụng: tự sửa từ gõ sai, gợi ý từ đang gõ và đoán từ tiếp theo.
//!
//! Danh sách từ (`words.txt`) xếp theo độ thông dụng, cặp từ hay đi liền nhau ở `phrases.txt`.
//! Thói quen gõ (`Habits`) chỉ ghi các từ có trong từ điển, nên không bao giờ lưu mật khẩu,
//! tên riêng hay chữ lạ.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::ukengine::{Options, UkEngine};

const WORDS: &str = include_str!("words.txt");
const PHRASES: &str = include_str!("phrases.txt");

/// Dấu phụ: không, mũ (â ê ô), trăng (ă), móc (ơ ư), gạch (đ).
const HAT: u8 = 1;
const BREVE: u8 = 2;
const HORN: u8 = 3;
const STROKE: u8 = 4;

/// Mỗi nhóm: các dạng theo thanh (không, sắc, huyền, hỏi, ngã, nặng), chữ gốc, dấu phụ.
const VOWELS: [(&str, u8, u8); 12] = [
    ("aáàảãạ", b'a', 0), ("ăắằẳẵặ", b'a', BREVE), ("âấầẩẫậ", b'a', HAT),
    ("eéèẻẽẹ", b'e', 0), ("êếềểễệ", b'e', HAT), ("iíìỉĩị", b'i', 0),
    ("oóòỏõọ", b'o', 0), ("ôốồổỗộ", b'o', HAT), ("ơớờởỡợ", b'o', HORN),
    ("uúùủũụ", b'u', 0), ("ưứừửữự", b'u', HORN), ("yýỳỷỹỵ", b'y', 0),
];
/// Phím Telex của từng thanh.
const TONE_KEYS: [&str; 6] = ["", "s", "f", "r", "x", "j"];

/// Một chữ cái: chữ gốc a–z, dấu phụ, thanh.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Letter {
    base: u8,
    mark: u8,
    tone: u8,
}

fn letter(c: char) -> Option<Letter> {
    let c = c.to_lowercase().next()?;
    if c.is_ascii_lowercase() {
        return Some(Letter { base: c as u8, mark: 0, tone: 0 });
    }
    if c == 'đ' {
        return Some(Letter { base: b'd', mark: STROKE, tone: 0 });
    }
    VOWELS.iter().find_map(|&(set, base, mark)| {
        set.chars().position(|x| x == c).map(|t| Letter { base, mark, tone: t as u8 })
    })
}

/// Tách từ thành chữ (bỏ thanh) và thanh của cả từ. Vị trí đặt thanh (hoà/hòa) không quan trọng.
fn split(word: &str) -> Option<(Vec<(u8, u8)>, u8)> {
    let mut tone = 0;
    let mut out = Vec::with_capacity(word.len());
    for c in word.chars() {
        let l = letter(c)?;
        if l.tone != 0 {
            tone = l.tone;
        }
        out.push((l.base, l.mark));
    }
    Some((out, tone))
}

/// Khoá so sánh: giống nhau dù đặt thanh kiểu cũ hay mới, viết hoa hay thường.
fn key(word: &str) -> Option<String> {
    let (letters, tone) = split(word)?;
    let mut k: String = letters.iter().flat_map(|&(b, m)| [b as char, (b'0' + m) as char]).collect();
    k.push((b'0' + tone) as char);
    Some(k)
}

/// Các phím Telex để gõ ra từ này ("người" → "nguwowif").
pub(crate) fn to_telex(word: &str) -> Option<String> {
    let (letters, tone) = split(word)?;
    let mut s = String::new();
    for (b, m) in letters {
        s.push(b as char);
        match m {
            HAT | STROKE => s.push(b as char),
            BREVE | HORN => s.push('w'),
            _ => {}
        }
    }
    s.push_str(TONE_KEYS[tone as usize]);
    Some(s)
}

struct Entry {
    text: String,
    letters: Vec<(u8, u8)>,
    tone: u8,
}

struct Lexicon {
    entries: Vec<Entry>,
    /// Số từ thông dụng (`words.txt`, `phrases.txt`); sau đó là mọi âm tiết hợp lệ khác.
    common: usize,
    by_key: HashMap<String, usize>,
    /// Chữ gốc không dấu ("duoc") → các từ, thông dụng trước.
    by_fold: HashMap<String, Vec<usize>>,
    /// Từ → các từ hay theo sau (từ `phrases.txt`).
    next: HashMap<usize, Vec<usize>>,
}

impl Lexicon {
    fn build() -> Self {
        let mut lx = Lexicon { entries: Vec::new(), common: 0, by_key: HashMap::new(), by_fold: HashMap::new(), next: HashMap::new() };
        for w in WORDS.split_whitespace() {
            lx.add(w);
        }
        for line in PHRASES.lines() {
            let mut it = line.split_whitespace();
            if let (Some(a), Some(b), None) = (it.next(), it.next(), it.next())
                && let (Some(a), Some(b)) = (lx.add(a), lx.add(b))
            {
                let v = lx.next.entry(a).or_default();
                if !v.contains(&b) {
                    v.push(b);
                }
            }
        }
        lx.common = lx.entries.len();
        lx.generate();
        lx
    }

    /// Thêm mọi âm tiết tiếng Việt hợp lệ (phụ âm đầu + vần + thanh), kiểm tra bằng chính bộ gõ.
    /// Nhờ vậy từ nào gõ đúng chính tả cũng học được, kể cả từ không có trong danh sách thông dụng.
    fn generate(&mut self) {
        const ONSETS: [&str; 28] = [
            "", "b", "c", "ch", "d", "dd", "g", "gh", "gi", "h", "k", "kh", "l", "m", "n", "ng", "ngh", "nh",
            "p", "ph", "qu", "r", "s", "t", "th", "tr", "v", "x",
        ];
        // Vần viết bằng phím Telex.
        const NUCLEI: [&str; 46] = [
            "a", "aw", "aa", "e", "ee", "i", "o", "oo", "ow", "u", "uw", "y", "ai", "ao", "au", "ay", "aau", "aay",
            "eo", "eeu", "ia", "iee", "iu", "oa", "oaw", "oe", "oi", "ooi", "owi", "ua", "uee", "ui", "uoo", "uwow",
            "uwa", "uwi", "uwu", "uy", "yee", "ieeu", "yeeu", "oai", "oay", "uooi", "uwowi", "uyee",
        ];
        const FINALS: [&str; 9] = ["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];
        let opts =
            Options { free_marking: false, modern_style: false, spell_check: true, auto_restore: false, w_standalone: false };
        let mut uk = UkEngine::new(opts);
        let mut typed = |keys: &str| -> Option<String> {
            uk.reset();
            for c in keys.chars() {
                uk.process(c);
            }
            let out = uk.current_word();
            (!uk.word_invalid() && to_telex(&out).as_deref() == Some(keys)).then_some(out)
        };
        for on in ONSETS {
            for nu in NUCLEI {
                let front = matches!(nu.as_bytes()[0], b'e' | b'i' | b'y');
                let skip = match on {
                    "c" | "g" | "ng" => front,
                    "k" | "gh" | "ngh" => !front,
                    "gi" => nu.starts_with('i'),
                    "qu" => nu.starts_with('u') || nu.starts_with('o'),
                    _ => false,
                };
                if skip {
                    continue;
                }
                for fi in FINALS {
                    let base = format!("{on}{nu}{fi}");
                    if typed(&base).is_none() {
                        continue;
                    }
                    // Vần tắc (c, ch, p, t) chỉ đi với sắc hoặc nặng: "ap", "àt" không phải chữ tiếng Việt.
                    let stop = matches!(fi, "c" | "ch" | "p" | "t");
                    for tone in TONE_KEYS {
                        if stop && !matches!(tone, "s" | "j") {
                            continue;
                        }
                        if let Some(w) = typed(&format!("{base}{tone}")) {
                            self.add(&w);
                        }
                    }
                }
            }
        }
    }

    fn add(&mut self, word: &str) -> Option<usize> {
        let k = key(word)?;
        if let Some(&i) = self.by_key.get(&k) {
            return Some(i);
        }
        let (letters, tone) = split(word)?;
        let i = self.entries.len();
        let fold: String = letters.iter().map(|&(b, _)| b as char).collect();
        self.by_fold.entry(fold).or_default().push(i);
        self.by_key.insert(k, i);
        self.entries.push(Entry { text: word.to_lowercase(), letters, tone });
        Some(i)
    }

    fn find(&self, word: &str) -> Option<usize> {
        self.by_key.get(&key(word)?).copied()
    }

    fn follows(&self, prev: usize, word: usize) -> bool {
        self.next.get(&prev).is_some_and(|v| v.contains(&word))
    }
}

fn lexicon() -> &'static Lexicon {
    static LX: OnceLock<Lexicon> = OnceLock::new();
    LX.get_or_init(Lexicon::build)
}

/// Dựng từ điển trước để phím đầu tiên không phải chờ.
pub fn warm_up() {
    lexicon();
}

/// Từ có trong từ điển không.
pub fn known(word: &str) -> bool {
    lexicon().find(word).is_some()
}

/// Các chữ gốc của từ, bỏ hết dấu ("buổi" → "buoi", "đường" → "duong").
pub(crate) fn fold(word: &str) -> Option<String> {
    split(word).map(|(letters, _)| letters.iter().map(|&(b, _)| b as char).collect())
}

/// Bỏ hết dấu thì trùng một từ thông dụng ("dien" ~ điện, "truong" ~ trường): đủ chữ, chỉ thiếu dấu.
pub(crate) fn only_lacks_marks(word: &str) -> bool {
    let lx = lexicon();
    fold(word).and_then(|f| lx.by_fold.get(&f)).is_some_and(|v| v.iter().any(|&i| i < lx.common))
}

/// Thứ hạng của từ thông dụng (nhỏ = hay dùng hơn); `None` nếu không phải từ thông dụng.
pub(crate) fn common_rank(word: &str) -> Option<usize> {
    let lx = lexicon();
    lx.find(word).filter(|&i| i < lx.common)
}

/// Tất cả từ trong từ điển (để kiểm tra).
#[cfg(test)]
pub(crate) fn all_words() -> impl Iterator<Item = &'static str> {
    lexicon().entries.iter().map(|e| e.text.as_str())
}

/// Đoán từ người dùng định gõ từ các phím Telex của một từ sai chính tả.
/// Chỉ đoán khi phím cho thấy rõ là đang gõ tiếng Việt (có phím dấu thanh, `w`, `aa`/`ee`/`oo`, `dd`):
/// "nhacjccc" → "nhạc", "biern" → "biển", "thuongf" → "thường", "duocj" → "được".
#[cfg(test)]
pub(crate) fn correct(keys: &str) -> Option<&'static str> {
    correct_all(keys).into_iter().next()
}

/// Mọi từ thông dụng khớp các phím của một từ sai chính tả (thông dụng trước), xem `correct`.
pub(crate) fn correct_all(keys: &str) -> Vec<&'static str> {
    correct_inner(keys).unwrap_or_default()
}

fn correct_inner(keys: &str) -> Option<Vec<&'static str>> {
    if keys.is_empty() || !keys.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let k = keys.to_ascii_lowercase();
    let first_vowel = k.find(|c| "aeiouy".contains(c))?;
    let (mut tone, mut tones) = (0u8, 0);
    let (mut hat, mut horn, mut stroke) = (false, false, false);
    let mut skel = String::new();
    for (i, c) in k.chars().enumerate() {
        // Sau nguyên âm đầu tiên, s f r x j chỉ có thể là phím dấu thanh.
        if i > first_vowel
            && let Some(t) = TONE_KEYS.iter().position(|t| t.starts_with(c) && !t.is_empty())
        {
            tone = t as u8;
            tones += 1;
            continue;
        }
        match c {
            'w' => {
                horn = true;
                if !skel.ends_with(['a', 'o', 'u']) {
                    skel.push('u');
                }
            }
            // Gõ lặp chữ (aa, ee, oo, dd là dấu; còn lại là gõ thừa).
            _ if skel.ends_with(c) => match c {
                // Mũ gõ hai lần ("cheese") thì không rõ ý: không đoán.
                'a' | 'e' | 'o' if hat => return None,
                'a' | 'e' | 'o' => hat = true,
                'd' => stroke = true,
                _ => {}
            },
            _ => skel.push(c),
        }
    }
    if tones > 1 || (tones == 0 && !(hat || horn || stroke)) || skel.len() < 2 || skel.contains(['f', 'j', 'w', 'z']) {
        return None;
    }
    let lx = lexicon();
    lx.by_fold.get(&skel)?.iter().filter(|&&i| i < lx.common).map(|&i| &lx.entries[i]).filter(|e| {
        let has = |m: u8| e.letters.iter().any(|&(_, x)| x == m);
        e.tone == tone && (!hat || has(HAT)) && (!horn || has(HORN) || has(BREVE)) && (!stroke || has(STROKE))
    }).map(|e| e.text.as_str()).collect::<Vec<_>>().into()
}

/// Thói quen gõ: đếm từ và cặp từ người dùng hay gõ, để xếp gợi ý cho hợp.
#[derive(Default, Clone, Debug)]
pub struct Habits {
    words: HashMap<usize, u32>,
    pairs: HashMap<(usize, usize), u32>,
    /// Từ tiếng Anh hay gõ (chỉ số trong từ điển tiếng Anh).
    en: HashMap<usize, u32>,
    /// Cặp từ tiếng Anh hay gõ liền nhau.
    en_pairs: HashMap<(usize, usize), u32>,
    /// Từ (phím gõ, chữ thường) không muốn bị tự sửa: điểm cộng dồn mỗi lần bỏ tự sửa / gõ nguyên từ đó.
    keep: HashMap<String, u32>,
    dirty: bool,
}

/// Điểm để một từ không bao giờ bị tự sửa nữa: bỏ tự sửa 2 lần, hay gõ nguyên từ lạ đó 3 lần.
const KEEP: u32 = 6;
/// Điểm cộng khi xoá ngay sau khi tự sửa (lấy lại chữ gốc).
pub const KEEP_UNDO: u32 = 3;
/// Điểm cộng khi gõ xong một từ lạ (không phải tiếng Việt, không có trong danh sách) mà để nguyên.
pub const KEEP_TYPED: u32 = 2;

impl Habits {
    /// Ghi nhận vừa gõ xong `word` (sau `prev`). Từ ngoài từ điển bị bỏ qua.
    pub fn learn(&mut self, prev: Option<&str>, word: &str) {
        let lx = lexicon();
        let Some(w) = lx.find(word) else { return };
        let c = self.words.entry(w).or_default();
        *c = c.saturating_add(1);
        if let Some(p) = prev.and_then(|p| lx.find(p)) {
            let c = self.pairs.entry((p, w)).or_default();
            *c = c.saturating_add(1);
        }
        self.dirty = true;
    }

    /// Ghi nhận vừa gõ xong từ tiếng Anh `word`. Từ ngoài từ điển bị bỏ qua.
    pub fn learn_en(&mut self, prev: Option<&str>, word: &str) {
        let Some(i) = crate::en::find(word) else { return };
        let c = self.en.entry(i).or_default();
        *c = c.saturating_add(1);
        if let Some(p) = prev.and_then(crate::en::find) {
            let c = self.en_pairs.entry((p, i)).or_default();
            *c = c.saturating_add(1);
        }
        self.dirty = true;
    }

    /// Ghi nhận người dùng muốn giữ nguyên từ `keys` (phím gõ).
    pub fn learn_keep(&mut self, keys: &str, points: u32) {
        let k = keys.to_ascii_lowercase();
        if k.len() < 2 || !k.bytes().all(|c| c.is_ascii_lowercase()) {
            return;
        }
        let c = self.keep.entry(k).or_default();
        *c = c.saturating_add(points);
        self.dirty = true;
    }

    /// Từ `keys` đã được giữ nguyên đủ nhiều lần: không tự sửa nữa.
    pub fn kept(&self, keys: &str) -> bool {
        self.keep.get(&keys.to_ascii_lowercase()).is_some_and(|&c| c >= KEEP)
    }

    /// Số lần đã gõ cặp từ tiếng Anh (p, i).
    pub(crate) fn en_pair(&self, p: usize, i: usize) -> u32 {
        self.en_pairs.get(&(p, i)).copied().unwrap_or(0)
    }

    /// Các từ tiếng Anh người dùng từng gõ sau từ thứ `p`.
    pub(crate) fn en_followers(&self, p: usize) -> impl Iterator<Item = usize> + '_ {
        self.en_pairs.keys().filter(move |k| k.0 == p).map(|k| k.1)
    }

    /// Số lần đã gõ từ tiếng Anh thứ `i`.
    pub(crate) fn en_count(&self, i: usize) -> u32 {
        self.en.get(&i).copied().unwrap_or(0)
    }

    /// Số lần người dùng đã gõ từ này.
    pub(crate) fn count(&self, word: &str) -> u32 {
        lexicon().find(word).and_then(|i| self.words.get(&i).copied()).unwrap_or(0)
    }

    /// `word` hợp với từ đứng trước `prev`: cặp có sẵn trong từ điển, hoặc người dùng từng gõ.
    pub(crate) fn fits(&self, prev: &str, word: &str) -> bool {
        let lx = lexicon();
        let (Some(p), Some(w)) = (lx.find(prev), lx.find(word)) else { return false };
        lx.follows(p, w) || self.pairs.contains_key(&(p, w))
    }

    /// Có thay đổi chưa lưu (và đánh dấu là đã lưu).
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn clear(&mut self) {
        *self = Habits { dirty: true, ..Habits::default() };
    }

    fn score(&self, i: usize, prev: Option<usize>) -> f64 {
        let lx = lexicon();
        let mut s = 100.0 / (i as f64 + 30.0);
        s += 3.0 * f64::from(self.words.get(&i).copied().unwrap_or(0)).ln_1p();
        if let Some(p) = prev {
            s += 6.0 * f64::from(self.pairs.get(&(p, i)).copied().unwrap_or(0)).ln_1p();
            // Cặp có sẵn: cặp ghi trước (tự nhiên hơn) được cộng nhiều hơn.
            if let Some(pos) = lx.next.get(&p).and_then(|v| v.iter().position(|&w| w == i)) {
                s += 4.0 + 6.0 / (pos as f64 + 1.0);
            }
        }
        s
    }

    fn top(&self, cands: impl Iterator<Item = usize>, prev: Option<usize>, n: usize) -> Vec<&'static str> {
        let lx = lexicon();
        let mut v: Vec<(f64, usize)> = cands.map(|i| (self.score(i, prev), i)).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        v.into_iter().take(n).map(|(_, i)| lx.entries[i].text.as_str()).collect()
    }

    /// Các từ bắt đầu bằng phần đang gõ ("tr" → trong, trên...; "tiéng" → tiếng).
    /// Chữ chưa có dấu phụ khớp mọi dấu phụ (a khớp â, ă), thanh đã gõ thì phải khớp.
    pub fn complete(&self, typed: &str, prev: Option<&str>, n: usize) -> Vec<&'static str> {
        let lx = lexicon();
        let Some((t, tone)) = split(typed) else { return Vec::new() };
        if t.is_empty() {
            return Vec::new();
        }
        let exact = lx.find(typed);
        let cands = (0..lx.entries.len()).filter(|&i| {
            let e = &lx.entries[i];
            Some(i) != exact
                && (i < lx.common || self.words.contains_key(&i))
                && e.letters.len() >= t.len()
                && (tone == 0 || e.tone == tone)
                && t.iter().zip(&e.letters).all(|(&(b, m), &(eb, em))| b == eb && (m == 0 || m == em))
        });
        self.top(cands, prev.and_then(|p| lx.find(p)), n)
    }

    /// Đoán từ tiếp theo sau `prev`.
    pub fn predict(&self, prev: &str, n: usize) -> Vec<&'static str> {
        let lx = lexicon();
        let Some(p) = lx.find(prev) else { return Vec::new() };
        let mut cands: Vec<usize> = lx.next.get(&p).cloned().unwrap_or_default();
        cands.extend(self.pairs.keys().filter(|k| k.0 == p).map(|k| k.1).filter(|w| !lx.follows(p, *w)));
        let mut out = self.top(cands.into_iter(), Some(p), n);
        // Chưa đủ thì thêm các từ hay dùng nhất.
        for e in &lx.entries[..lx.common] {
            if out.len() >= n {
                break;
            }
            if !out.contains(&e.text.as_str()) && e.text != lx.entries[p].text {
                out.push(e.text.as_str());
            }
        }
        out
    }

    /// Dạng chữ để lưu file: `w từ số` và `p từ từ số`.
    pub fn to_text(&self) -> String {
        let lx = lexicon();
        let mut s = String::new();
        for (&w, &c) in &self.words {
            s.push_str(&format!("w {} {c}\n", lx.entries[w].text));
        }
        for (&(a, b), &c) in &self.pairs {
            s.push_str(&format!("p {} {} {c}\n", lx.entries[a].text, lx.entries[b].text));
        }
        let en = crate::en::lexicon();
        for (&i, &c) in &self.en {
            s.push_str(&format!("e {} {c}\n", en.words[i]));
        }
        for (&(a, b), &c) in &self.en_pairs {
            s.push_str(&format!("f {} {} {c}\n", en.words[a], en.words[b]));
        }
        for (w, &c) in &self.keep {
            s.push_str(&format!("k {w} {c}\n"));
        }
        s
    }

    pub fn from_text(s: &str) -> Self {
        let lx = lexicon();
        let mut h = Habits::default();
        for line in s.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            match f.as_slice() {
                ["w", w, c] => {
                    if let (Some(w), Ok(c)) = (lx.find(w), c.parse()) {
                        h.words.insert(w, c);
                    }
                }
                ["p", a, b, c] => {
                    if let (Some(a), Some(b), Ok(c)) = (lx.find(a), lx.find(b), c.parse()) {
                        h.pairs.insert((a, b), c);
                    }
                }
                ["e", w, c] => {
                    if let (Some(i), Ok(c)) = (crate::en::find(w), c.parse()) {
                        h.en.insert(i, c);
                    }
                }
                ["k", w, c] => {
                    if let Ok(c) = c.parse() {
                        h.learn_keep(w, c);
                    }
                }
                ["f", a, b, c] => {
                    if let (Some(a), Some(b), Ok(c)) = (crate::en::find(a), crate::en::find(b), c.parse()) {
                        h.en_pairs.insert((a, b), c);
                    }
                }
                _ => {}
            }
        }
        h
    }
}

/// Viết hoa theo chữ người dùng đã gõ: "Tr" → "Trong", "TR" → "TRONG".
pub(crate) fn match_case(word: &str, like: &str) -> String {
    let mut letters = like.chars().filter(|c| c.is_alphabetic());
    let first_upper = letters.next().is_some_and(char::is_uppercase);
    let rest: Vec<char> = letters.collect();
    if first_upper && !rest.is_empty() && rest.iter().all(|c| c.is_uppercase()) {
        return word.to_uppercase();
    }
    if first_upper {
        let mut cs = word.chars();
        return cs.next().map(|c| c.to_uppercase().chain(cs).collect()).unwrap_or_default();
    }
    word.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrects_typos() {
        for (keys, want) in [
            ("nhacjccc", Some("nhạc")), ("nhaccj", Some("nhạc")), ("biern", Some("biển")), ("bienr", Some("biển")),
            ("thuongf", Some("thường")), ("nguoif", Some("người")), ("duocj", Some("được")), ("tiengs", Some("tiếng")),
            ("vieejtt", Some("việt")), ("Nhacjccc", Some("nhạc")),
            ("windows", None), ("hello", None), ("class", None), ("boss", None), ("focus", None), ("trongg", None),
            ("cheese", None),
        ] {
            assert_eq!(correct(keys), want, "{keys}");
        }
    }

    #[test]
    fn completes_prefix() {
        let h = Habits::default();
        let tr = h.complete("tr", None, 5);
        assert_eq!(tr.len(), 5);
        assert!(tr.iter().all(|w| w.starts_with("tr")), "{tr:?}");
        // Thanh đã gõ phải khớp, chữ chưa có mũ khớp chữ có mũ.
        assert!(h.complete("tiéng", None, 5).contains(&"tiếng"));
        assert!(h.complete("trai", None, 5).contains(&"trại"));
        assert!(!h.complete("trai", None, 5).contains(&"trai"));
        assert!(h.complete("đ", None, 5).iter().all(|w| w.starts_with('đ')));
        assert!(h.complete("Ng", None, 3).iter().all(|w| w.starts_with("ng")));
    }

    #[test]
    fn learns_habits() {
        let mut h = Habits::default();
        assert_eq!(h.complete("trư", None, 1), ["trước"]);
        for _ in 0..5 {
            h.learn(Some("đi"), "trường");
        }
        assert_eq!(h.complete("trư", Some("đi"), 1), ["trường"]);
        assert_eq!(h.predict("đi", 1), ["trường"]);
        assert!(h.predict("việt", 3).contains(&"nam"));
        // Lưu rồi đọc lại.
        let h2 = Habits::from_text(&h.to_text());
        assert_eq!(h2.predict("đi", 1), ["trường"]);
        // Từ lạ không được ghi.
        let mut h3 = Habits::default();
        h3.learn(None, "matkhau123");
        assert!(h3.to_text().is_empty());
    }

    #[test]
    fn predicts_after_thoi() {
        let mut h = Habits::default();
        let p = h.predict("thôi", 5);
        assert!(p.contains(&"kệ") && p.contains(&"không"), "{p:?}");
        // Gõ "thôi khó" vài lần thì "khó" cũng lên.
        h.learn(Some("thôi"), "khó");
        h.learn(Some("thôi"), "khó");
        assert!(h.predict("thôi", 5).contains(&"khó"));
        // Từ hiếm (không có trong danh sách thông dụng) vẫn học được và gợi ý được.
        assert!(!h.complete("ngoă", None, 5).contains(&"ngoằn"));
        h.learn(None, "ngoằn");
        assert!(h.complete("ngoă", None, 5).contains(&"ngoằn"));
        assert!(lexicon().entries.len() > 5000, "{}", lexicon().entries.len());
    }

    #[test]
    fn case() {
        assert_eq!(match_case("trong", "tr"), "trong");
        assert_eq!(match_case("trong", "Tr"), "Trong");
        assert_eq!(match_case("trong", "TR"), "TRONG");
        assert_eq!(match_case("đường", "Đ"), "Đường");
    }
}
