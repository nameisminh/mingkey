//! Lỗi gõ theo bàn phím: bấm nhầm phím bên cạnh (`n`↔`m`, `h`↔`j`), thừa một phím (`trongg`),
//! thiếu một phím (`koa` → khoa), đảo hai phím (`hnaan` → nhân).
//!
//! `Typos` ghi lại những lỗi chính người dùng hay mắc: lúc họ xoá rồi gõ lại cho đúng, và lúc họ
//! giữ nguyên một từ đã được tự sửa. Lỗi nào gặp nhiều thì lần sau được sửa mạnh tay hơn.

use std::collections::HashMap;

/// Ba hàng phím QWERTY và độ lệch của mỗi hàng (hàng dưới thụt vào so với hàng trên).
const ROWS: [(&str, f32); 3] = [("qwertyuiop", 0.0), ("asdfghjkl", 0.3), ("zxcvbnm", 0.8)];

/// Phím dấu thanh của Telex: đổi sang những phím này là đổi hẳn thanh của từ, nên tốn hơn.
/// `w` (ư, ơ, ă) không nằm đây: gõ `e` thay vì `w` ("huoengs" → hướng) là lỗi rất hay gặp.
const MARK_KEYS: &str = "sfrxj";

/// Từ lóng / viết tắt hay dùng khi chat: không bao giờ tự sửa.
const SLANG: &[&str] = &[
    "ko", "kh", "hok", "hong", "khum", "hum", "bik", "bit", "thik", "zui", "zay", "zậy", "dzay", "dc", "vs", "mk",
    "ok", "oke", "okie", "okela", "ui", "uh", "um", "uk", "hix", "huhu", "hihi", "hehe", "haha", "kaka", "keke",
    "vk", "ck", "ny", "ae", "mn", "ib", "rep", "bro", "sis", "lol", "omg", "btw", "imo", "noob", "afk", "irl",
    "tbh", "idk", "xd", "xdd", "ez", "gg", "ggwp", "wp", "kkk", "hmm", "brb", "lmao", "nope", "yep", "yeah", "elo", "mmr", "op", "ult", "gl", "hf",
];

/// Chi phí tối đa để tự sửa (không hỏi). Lỗi tốn hơn chỉ hiện trong hộp gợi ý.
pub(crate) const AUTO_COST: u32 = 3;
/// Chi phí tối đa để đưa vào hộp gợi ý.
pub(crate) const SUGGEST_COST: u32 = 4;

/// Một lỗi gõ: chữ đã gõ khác chữ định gõ đúng một chỗ.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edit {
    /// Gõ `0` thay vì `1`.
    Sub(char, char),
    /// Thừa phím này.
    Extra(char),
    /// Thiếu phím này.
    Missing(char),
    /// Gõ đảo hai phím liền nhau (theo thứ tự đã gõ).
    Swap(char, char),
}

impl Edit {
    fn to_field(self) -> String {
        match self {
            Edit::Sub(a, b) => format!("s {a} {b}"),
            Edit::Extra(a) => format!("e {a} -"),
            Edit::Missing(b) => format!("m - {b}"),
            Edit::Swap(a, b) => format!("w {a} {b}"),
        }
    }

    /// Mô tả ngắn cho người dùng: "n → m", "thừa g", "thiếu h", "hn → nh".
    pub fn describe(self) -> String {
        match self {
            Edit::Sub(a, b) => format!("{a} → {b}"),
            Edit::Extra(a) => format!("thừa {a}"),
            Edit::Missing(b) => format!("thiếu {b}"),
            Edit::Swap(a, b) => format!("{a}{b} → {b}{a}"),
        }
    }
}

fn pos(c: char) -> Option<(f32, f32)> {
    ROWS.iter().enumerate().find_map(|(r, (row, off))| row.find(c).map(|i| (i as f32 + off, r as f32)))
}

/// Hai phím nằm sát nhau trên bàn phím QWERTY.
pub(crate) fn neighbors(a: char, b: char) -> bool {
    let (Some((ax, ay)), Some((bx, by))) = (pos(a), pos(b)) else { return false };
    let (dx, dy) = ((ax - bx).abs(), (ay - by).abs());
    a != b && ((dy == 0.0 && dx <= 1.0) || (dy == 1.0 && dx <= 0.75))
}

fn neighbor_keys(c: char) -> impl Iterator<Item = char> {
    ('a'..='z').filter(move |&k| neighbors(c, k))
}

/// Những lỗi người dùng hay mắc, đếm số lần.
#[derive(Default, Clone, Debug)]
pub struct Typos {
    counts: HashMap<Edit, u32>,
    dirty: bool,
}

impl Typos {
    pub fn learn(&mut self, e: Edit) {
        let c = self.counts.entry(e).or_default();
        *c = c.saturating_add(1);
        self.dirty = true;
    }

    pub fn count(&self, e: Edit) -> u32 {
        self.counts.get(&e).copied().unwrap_or(0)
    }

    /// Các lỗi hay gặp nhất, nhiều trước.
    pub fn top(&self, n: usize) -> Vec<(Edit, u32)> {
        let mut v: Vec<(Edit, u32)> = self.counts.iter().map(|(&e, &c)| (e, c)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.describe().cmp(&b.0.describe())));
        v.truncate(n);
        v
    }

    /// Số lỗi của từng phím (nhiều trước), để vẽ bản đồ lỗi phím.
    /// Gõ nhầm và thiếu tính cho phím định gõ, thừa tính cho phím bị gõ thừa, đảo tính cho cả hai.
    pub fn by_key(&self) -> Vec<(char, u32)> {
        let mut keys: HashMap<char, u32> = HashMap::new();
        for (&e, &n) in &self.counts {
            let hit = match e {
                Edit::Sub(_, b) | Edit::Missing(b) => [Some(b), None],
                Edit::Extra(a) => [Some(a), None],
                Edit::Swap(a, b) => [Some(a), Some(b)],
            };
            for k in hit.into_iter().flatten().filter(char::is_ascii_lowercase) {
                *keys.entry(k).or_default() += n;
            }
        }
        let mut v: Vec<(char, u32)> = keys.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v
    }

    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn clear(&mut self) {
        *self = Typos { dirty: true, ..Typos::default() };
    }

    /// Dạng chữ để lưu chung file với thói quen gõ: `t <loại> <gõ> <định gõ> <số>`.
    pub fn to_text(&self) -> String {
        self.counts.iter().map(|(e, c)| format!("t {} {c}\n", e.to_field())).collect()
    }

    /// Đọc các dòng `t ...` (bỏ qua các dòng khác).
    pub fn from_text(s: &str) -> Self {
        let mut t = Typos::default();
        for line in s.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            let ["t", kind, a, b, n] = f.as_slice() else { continue };
            let (Some(a), Some(b), Ok(n)) = (a.chars().next(), b.chars().next(), n.parse::<u32>()) else { continue };
            let e = match *kind {
                "s" => Edit::Sub(a, b),
                "e" => Edit::Extra(a),
                "m" => Edit::Missing(b),
                "w" => Edit::Swap(a, b),
                _ => continue,
            };
            t.counts.insert(e, n);
        }
        t
    }

    /// Chi phí của một lỗi tại vị trí đó (thấp = càng dễ xảy ra). Lỗi đã gặp nhiều thì rẻ hơn.
    fn cost(&self, e: Edit, before: Option<char>, after: Option<char>) -> u32 {
        let base: u32 = match e {
            Edit::Sub(a, b) => {
                if !neighbors(a, b) {
                    6
                } else if MARK_KEYS.contains(b) && !MARK_KEYS.contains(a) {
                    5
                } else {
                    3
                }
            }
            Edit::Extra(a) => {
                let fat = |o: Option<char>| o.is_some_and(|o| o == a || neighbors(o, a));
                if fat(before) || fat(after) { 2 } else { 4 }
            }
            Edit::Missing(b) => {
                if b == 'h' && before.is_some_and(|p| "cgknpt".contains(p)) {
                    2
                } else if before == Some(b) || after == Some(b) {
                    3
                } else {
                    5
                }
            }
            Edit::Swap(..) => 3,
        };
        base.saturating_sub(self.count(e).min(2)).max(1)
    }

    /// Mọi cách sửa đúng một lỗi cho chuỗi phím `keys` (viết thường), kèm chi phí ≤ `max`.
    pub(crate) fn variants(&self, keys: &str, max: u32) -> Vec<(String, Edit, u32)> {
        let k: Vec<char> = keys.chars().collect();
        let mut out = Vec::new();
        let mut push = |s: Vec<char>, e: Edit, cost: u32| {
            if cost <= max {
                out.push((s.into_iter().collect::<String>(), e, cost));
            }
        };
        let at = |i: usize| k.get(i).copied();
        let before = |i: usize| i.checked_sub(1).and_then(|j| k.get(j).copied());
        for i in 0..k.len() {
            // Thừa phím i.
            let mut s = k.clone();
            let c = s.remove(i);
            push(s, Edit::Extra(c), self.cost(Edit::Extra(c), before(i), at(i + 1)));
            // Bấm nhầm sang phím bên cạnh (và các lỗi đã học dù không sát nhau).
            let learned = self.counts.keys().filter_map(|e| match *e {
                Edit::Sub(a, b) if a == k[i] => Some(b),
                _ => None,
            });
            let mut subs: Vec<char> = neighbor_keys(k[i]).chain(learned).collect();
            subs.sort_unstable();
            subs.dedup();
            for b in subs {
                let e = Edit::Sub(k[i], b);
                let mut s = k.clone();
                s[i] = b;
                push(s, e, self.cost(e, before(i), at(i + 1)));
            }
            // Đảo hai phím liền nhau.
            if i + 1 < k.len() && k[i] != k[i + 1] {
                let mut s = k.clone();
                s.swap(i, i + 1);
                push(s, Edit::Swap(k[i], k[i + 1]), self.cost(Edit::Swap(k[i], k[i + 1]), None, None));
            }
        }
        // Thiếu một phím: chỉ thử những phím có lý (h của nh/kh/ph/th, phím lặp, phím sát bên, phím hay thiếu).
        for i in 0..=k.len() {
            let mut cands: Vec<char> = vec!['h'];
            cands.extend(before(i).into_iter().chain(at(i)));
            cands.extend(before(i).into_iter().chain(at(i)).flat_map(neighbor_keys));
            cands.extend(self.counts.keys().filter_map(|e| match *e {
                Edit::Missing(b) => Some(b),
                _ => None,
            }));
            cands.sort_unstable();
            cands.dedup();
            for b in cands {
                let e = Edit::Missing(b);
                let cost = self.cost(e, before(i), at(i));
                let mut s = k.clone();
                s.insert(i, b);
                push(s, e, cost);
            }
        }
        out
    }
}

/// Chữ đã gõ `typed` khác chữ định gõ `meant` đúng một lỗi nào (nếu có).
pub(crate) fn classify(typed: &str, meant: &str) -> Option<Edit> {
    let (t, m): (Vec<char>, Vec<char>) = (typed.chars().collect(), meant.chars().collect());
    let pre = t.iter().zip(&m).take_while(|(a, b)| a == b).count();
    let suf = |a: &[char], b: &[char]| a.iter().rev().zip(b.iter().rev()).take_while(|(x, y)| x == y).count();
    match t.len() as isize - m.len() as isize {
        0 if pre < t.len() => {
            if t[pre + 1..] == m[pre + 1..] {
                Some(Edit::Sub(t[pre], m[pre]))
            } else if pre + 1 < t.len() && t[pre] == m[pre + 1] && t[pre + 1] == m[pre] && t[pre + 2..] == m[pre + 2..] {
                Some(Edit::Swap(t[pre], t[pre + 1]))
            } else {
                None
            }
        }
        1 if pre + suf(&t[pre..], &m[pre..]) >= m.len() => Some(Edit::Extra(t[pre])),
        -1 if pre + suf(&t[pre..], &m[pre..]) >= t.len() => Some(Edit::Missing(m[pre])),
        _ => None,
    }
}

/// Từ lóng / viết tắt khi chat: để nguyên.
pub(crate) fn is_slang(keys: &str) -> bool {
    SLANG.contains(&keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_by_key() {
        let mut t = Typos::default();
        t.learn(Edit::Sub('o', 'i'));
        t.learn(Edit::Sub('o', 'i'));
        t.learn(Edit::Missing('h'));
        t.learn(Edit::Swap('h', 'n'));
        assert_eq!(t.by_key(), vec![('h', 2), ('i', 2), ('n', 1)]);
    }

    #[test]
    fn keyboard_neighbors() {
        for (a, b) in [('n', 'm'), ('h', 'j'), ('h', 'g'), ('h', 'n'), ('h', 'y'), ('h', 'u'), ('k', 'l'), ('o', 'p')] {
            assert!(neighbors(a, b), "{a}{b}");
        }
        for (a, b) in [('h', 't'), ('q', 'p'), ('n', 'k'), ('a', 'a')] {
            assert!(!neighbors(a, b), "{a}{b}");
        }
    }

    #[test]
    fn classify_edits() {
        assert_eq!(classify("tronh", "trong"), Some(Edit::Sub('h', 'g')));
        assert_eq!(classify("trongg", "trong"), Some(Edit::Extra('g')));
        assert_eq!(classify("koa", "khoa"), Some(Edit::Missing('h')));
        assert_eq!(classify("hnaan", "nhaan"), Some(Edit::Swap('h', 'n')));
        assert_eq!(classify("abc", "abc"), None);
        assert_eq!(classify("abcd", "axcy"), None);
    }

    #[test]
    fn learning_lowers_cost() {
        let mut t = Typos::default();
        let e = Edit::Missing('a');
        let before = t.cost(e, Some('x'), Some('y'));
        t.learn(e);
        t.learn(e);
        assert!(t.cost(e, Some('x'), Some('y')) < before);
        let t2 = Typos::from_text(&t.to_text());
        assert_eq!(t2.count(e), 2);
    }
}
