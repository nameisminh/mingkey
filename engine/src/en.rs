//! Gợi ý từ tiếng Anh cho người Việt: ưu tiên từ dùng khi chat, giao tiếp hằng ngày (`en_chat.txt`),
//! đoán từ tiếp theo theo các cặp từ hay đi liền nhau (`en_phrases.txt`: thank → you, see → you),
//! và đoán cả từ khó gõ sai ("enviroment" → environment).
//!
//! So khớp phần đã gõ với *phần đầu* của từng từ bằng khoảng cách sửa (thêm, bớt, đổi, đảo chữ).
//! Những lỗi người Việt hay gặp được tính nhẹ hơn: thiếu / thừa chữ đôi (acomodate),
//! nhầm nguyên âm (seperate), đảo hai chữ (recieve).

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

const CHAT: &str = include_str!("en_chat.txt");
const WORDS: &str = include_str!("en_words.txt");
const PHRASES: &str = include_str!("en_phrases.txt");

/// Đơn vị chi phí: lỗi thường = 2, lỗi "dễ hiểu" = 1.
const COST: u32 = 2;
const CHEAP: u32 = 1;

pub(crate) struct EnLexicon {
    /// Xếp theo độ thông dụng (đứng trước = hay dùng hơn).
    pub words: Vec<&'static str>,
    pub index: HashMap<&'static str, usize>,
    /// Từ → các từ hay theo sau, ghi trước = tự nhiên hơn.
    pub next: HashMap<usize, Vec<usize>>,
}

impl EnLexicon {
    fn add(&mut self, w: &'static str) -> Option<usize> {
        if !w.bytes().all(|b| b.is_ascii_lowercase()) {
            return None;
        }
        Some(*self.index.entry(w).or_insert_with(|| {
            self.words.push(w);
            self.words.len() - 1
        }))
    }
}

pub(crate) fn lexicon() -> &'static EnLexicon {
    static LX: OnceLock<EnLexicon> = OnceLock::new();
    LX.get_or_init(|| {
        let mut lx = EnLexicon { words: Vec::new(), index: HashMap::new(), next: HashMap::new() };
        // Từ chat thông dụng đứng đầu, rồi đến từ thường gặp và từ khó.
        for w in CHAT.split_whitespace().chain(WORDS.split_whitespace()) {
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
        lx
    })
}

/// Đoán từ tiếp theo sau từ tiếng Anh `prev`.
/// `pair`: số lần người dùng đã gõ cặp (prev, từ thứ i); `learned`: các từ người dùng từng gõ sau prev.
pub(crate) fn predict(
    prev: &str,
    pair: impl Fn(usize) -> u32,
    learned: impl Iterator<Item = usize>,
    n: usize,
) -> Vec<&'static str> {
    let lx = lexicon();
    let Some(p) = find(prev) else { return Vec::new() };
    let builtin = lx.next.get(&p).cloned().unwrap_or_default();
    let mut cands: Vec<(f64, usize)> = builtin
        .iter()
        .enumerate()
        .map(|(pos, &w)| (4.0 + 6.0 / (pos as f64 + 1.0) + 8.0 * f64::from(pair(w)).ln_1p(), w))
        .collect();
    for w in learned {
        if !builtin.contains(&w) && !cands.iter().any(|c| c.1 == w) {
            cands.push((8.0 * f64::from(pair(w)).ln_1p(), w));
        }
    }
    cands.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    cands.into_iter().take(n).map(|(_, w)| lx.words[w]).collect()
}

/// Từ tiếng Anh mà Telex biến thành chữ có dấu gần như không ai dùng ("here" → "hể"): giữ nguyên phím.
/// Không thêm từ trùng cách gõ một từ tiếng Việt hay dùng ("moon" = môn, "songs" = sóng).
pub(crate) fn keep(word: &str) -> bool {
    static KEEP: OnceLock<HashSet<&'static str>> = OnceLock::new();
    KEEP.get_or_init(|| include_str!("en_keep.txt").split_whitespace().collect()).contains(word)
}

pub(crate) fn find(word: &str) -> Option<usize> {
    lexicon().index.get(word.to_ascii_lowercase().as_str()).copied()
}

fn vowel(c: u8) -> bool {
    matches!(c, b'a' | b'e' | b'i' | b'o' | b'u' | b'y')
}

/// Khoảng cách nhỏ nhất giữa `typed` và một phần đầu của `word` (độ dài lệch nhiều nhất `slack`).
/// Trả về (khoảng cách, phần đầu khớp hết cả từ hay chưa).
fn prefix_distance(typed: &[u8], word: &[u8], slack: usize) -> (u32, bool) {
    let (n, m) = (typed.len(), word.len());
    // d[i][j]: chi phí biến typed[..i] thành word[..j].
    let mut d = vec![vec![0u32; m + 1]; n + 1];
    for i in 1..=n {
        d[i][0] = d[i - 1][0] + if i >= 2 && typed[i - 1] == typed[i - 2] { CHEAP } else { COST };
    }
    for j in 1..=m {
        d[0][j] = d[0][j - 1] + if j >= 2 && word[j - 1] == word[j - 2] { CHEAP } else { COST };
    }
    for i in 1..=n {
        for j in 1..=m {
            let (a, b) = (typed[i - 1], word[j - 1]);
            let sub = if a == b {
                0
            } else if vowel(a) && vowel(b) {
                CHEAP
            } else {
                COST
            };
            // Gõ thừa chữ đôi (accross) / thiếu chữ đôi (acomodate) là lỗi nhẹ.
            let del = if i >= 2 && typed[i - 2] == a { CHEAP } else { COST };
            let ins = if j >= 2 && word[j - 2] == b { CHEAP } else { COST };
            let mut v = (d[i - 1][j - 1] + sub).min(d[i - 1][j] + del).min(d[i][j - 1] + ins);
            if i >= 2 && j >= 2 && a == word[j - 2] && typed[i - 2] == b {
                v = v.min(d[i - 2][j - 2] + CHEAP); // đảo hai chữ: recieve
            }
            d[i][j] = v;
        }
    }
    let lo = n.saturating_sub(slack).max(1);
    let hi = (n + slack).min(m);
    (lo..=hi).map(|j| (d[n][j], j == m)).min().unwrap_or((u32::MAX, false))
}

/// Lỗi tối đa cho phép theo độ dài phần đã gõ.
fn budget(len: usize) -> u32 {
    match len {
        0..=3 => 0,
        4..=5 => CHEAP,
        6..=7 => COST,
        _ => 2 * COST,
    }
}

/// Các từ tiếng Anh hợp với phần đã gõ (viết thường), tốt nhất trước.
/// `count`: số lần người dùng đã gõ từ thứ i (thói quen).
/// `fuzzy`: false thì chỉ lấy từ bắt đầu đúng bằng phần đã gõ (khi phần đó cũng có thể là tiếng Việt).
pub(crate) fn suggest(typed: &str, count: impl Fn(usize) -> u32, n: usize, fuzzy: bool) -> Vec<&'static str> {
    let t = typed.to_ascii_lowercase();
    let tb = t.as_bytes();
    if tb.len() < 2 || !tb.iter().all(u8::is_ascii_lowercase) {
        return Vec::new();
    }
    let max = if fuzzy { budget(tb.len()) } else { 0 };
    let lx = lexicon();
    let mut found: Vec<(f64, usize)> = Vec::new();
    for (i, w) in lx.words.iter().enumerate() {
        let wb = w.as_bytes();
        // Chữ đầu hầu như luôn gõ đúng; từ đã gõ đúng hết thì không cần gợi ý.
        // Chỉ dài hơn phần đã gõ một chữ ("th" → the) thì gợi ý cũng chẳng đỡ được gì.
        let too_short = if fuzzy { wb.len() + 1 < tb.len() || (wb.starts_with(tb) && wb.len() < tb.len() + 2) } else { wb.len() < tb.len() + 2 };
        if wb[0] != tb[0] || *w == t || too_short {
            continue;
        }
        let (dist, whole) = prefix_distance(tb, wb, (max / CHEAP) as usize);
        if dist > max {
            continue;
        }
        let mut score = 100.0 / (i as f64 + 50.0) + 3.0 * f64::from(count(i)).ln_1p();
        score -= 4.0 * f64::from(dist);
        // Gõ gần hết từ mà sai: đúng là từ cần sửa.
        if whole && dist > 0 {
            score += 1.0;
        }
        // Từ dài, khó gõ đáng gợi ý hơn từ ngắn.
        score += (wb.len().saturating_sub(tb.len()) as f64).min(6.0) * 0.02;
        found.push((score, i));
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    found.into_iter().take(n).map(|(_, i)| lx.words[i]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn top(t: &str) -> Vec<&'static str> {
        suggest(t, |_| 0, 5, true)
    }

    #[test]
    fn corrects_hard_words() {
        for (typed, want) in [
            ("enviroment", "environment"), ("nessesary", "necessary"), ("recieve", "receive"),
            ("acomodate", "accommodate"), ("seperate", "separate"), ("definately", "definitely"),
            ("goverment", "government"), ("beleive", "believe"), ("occured", "occurred"),
            ("tommorow", "tomorrow"), ("restaurent", "restaurant"), ("embarass", "embarrass"),
        ] {
            assert_eq!(top(typed).first(), Some(&want), "{typed}: {:?}", top(typed));
        }
    }

    #[test]
    fn completes_prefix() {
        assert!(top("envi").contains(&"environment"));
        assert!(top("nece").contains(&"necessary"));
        assert!(top("pronun").contains(&"pronunciation"));
        // Quá ngắn, hoặc đã gõ đúng cả từ: không gợi ý.
        assert!(top("e").is_empty());
        assert!(top("th").contains(&"thanks"));
        assert!(!top("receive").contains(&"receive"));
    }

    #[test]
    fn habits_rank_first() {
        let i = find("documentation").unwrap();
        let s = suggest("docu", |k| if k == i { 9 } else { 0 }, 3, true);
        assert_eq!(s[0], "documentation");
    }
}
