//! Mô hình một âm tiết đang gõ: danh sách chữ cái + một dấu thanh,
//! cùng quy tắc đặt dấu thanh và hàm dựng chuỗi Unicode (dựng sẵn, NFC).

/// Dấu phụ của một chữ cái.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    None,
    /// mũ: â ê ô
    Hat,
    /// trăng: ă
    Breve,
    /// móc: ơ ư
    Horn,
    /// gạch: đ
    Stroke,
}

/// Dấu thanh. Thứ tự khớp với cột trong bảng `TONED`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tone {
    #[default]
    None = 0,
    Sac = 1,
    Huyen = 2,
    Hoi = 3,
    Nga = 4,
    Nang = 5,
}

#[derive(Clone, Copy, Debug)]
pub struct Letter {
    /// Chữ cái ASCII viết thường: 'a'..='z'.
    pub base: char,
    pub upper: bool,
    pub mark: Mark,
}

impl Letter {
    pub fn new(key: char) -> Self {
        Letter {
            base: key.to_ascii_lowercase(),
            upper: key.is_ascii_uppercase(),
            mark: Mark::None,
        }
    }
}

pub fn is_vowel(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

#[derive(Clone, Debug, Default)]
pub struct Word {
    pub letters: Vec<Letter>,
    pub tone: Tone,
}

/// Vị trí cụm nguyên âm trong âm tiết.
#[derive(Clone, Copy, Debug)]
pub struct VowelGroup {
    pub start: usize,
    pub end: usize,
    /// Có phụ âm cuối sau cụm nguyên âm (vd. "toan" → có "n").
    pub has_final: bool,
}

impl Word {
    /// Tìm cụm nguyên âm chính. "qu" và "gi" (khi sau đó còn nguyên âm)
    /// được tính là phụ âm đầu: "quý" → cụm "y", "già" → cụm "a".
    pub fn vowel_group(&self) -> Option<VowelGroup> {
        let l = &self.letters;
        let n = l.len();
        let mut start = 0;
        while start < n && !is_vowel(l[start].base) {
            start += 1;
        }
        if start == n {
            return None;
        }
        let next_is_vowel = start + 1 < n && is_vowel(l[start + 1].base);
        if start > 0 && next_is_vowel {
            let prev = l[start - 1].base;
            let cur = l[start].base;
            if (prev == 'q' && cur == 'u') || (start == 1 && prev == 'g' && cur == 'i') {
                start += 1;
            }
        }
        let mut end = start;
        while end < n && is_vowel(l[end].base) {
            end += 1;
        }
        Some(VowelGroup { start, end, has_final: end < n })
    }

    /// Chữ cái nào mang dấu thanh.
    ///
    /// 1. Nguyên âm có dấu phụ (â ă ê ô ơ ư) được ưu tiên; với "ươ" chọn "ơ".
    /// 2. Cụm một nguyên âm: chính nó.
    /// 3. Có phụ âm cuối: nguyên âm cuối cụm ("toán", "hoàng").
    /// 4. Cụm ba nguyên âm: nguyên âm giữa ("ngoài", "khuỷu").
    /// 5. Cụm hai nguyên âm: "oa", "oe", "uy" theo kiểu mới đặt ở chữ sau
    ///    ("hoà", "thuỷ"), kiểu cũ đặt ở chữ trước ("hòa", "thủy");
    ///    các cụm khác đặt ở chữ trước ("mái", "mùa").
    pub fn tone_position(&self, new_style: bool) -> Option<usize> {
        let g = self.vowel_group()?;
        let l = &self.letters;
        if let Some(i) = (g.start..g.end).rev().find(|&i| l[i].mark != Mark::None) {
            return Some(i);
        }
        let len = g.end - g.start;
        if len == 1 {
            return Some(g.start);
        }
        if g.has_final {
            return Some(g.end - 1);
        }
        if len >= 3 {
            return Some(g.start + 1);
        }
        let pair = (l[g.start].base, l[g.start + 1].base);
        let second = matches!(pair, ('o', 'a') | ('o', 'e') | ('u', 'y'));
        Some(if new_style && second { g.start + 1 } else { g.start })
    }

    /// "ưo" không đứng được một mình khi đã có chữ theo sau: "tưong" → "tương",
    /// "ngừoi" → "người", "hưou" → "hươu". Người gõ chỉ cần `uw` một lần.
    /// Khi "ưo" ở cuối từ thì để nguyên, vì người gõ có thể còn gõ `w` tiếp.
    pub fn fix_uo(&mut self) {
        let l = &mut self.letters;
        for i in 0..l.len().saturating_sub(2) {
            if l[i].base == 'u' && l[i].mark == Mark::Horn && l[i + 1].base == 'o' && l[i + 1].mark == Mark::None {
                l[i + 1].mark = Mark::Horn;
            }
        }
    }

    pub fn render(&self, new_style: bool) -> String {
        let pos = if self.tone == Tone::None {
            None
        } else {
            self.tone_position(new_style)
        };
        self.letters
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let tone = if Some(i) == pos { self.tone } else { Tone::None };
                let c = compose(l.base, l.mark, tone);
                if l.upper {
                    c.to_uppercase().next().unwrap_or(c)
                } else {
                    c
                }
            })
            .collect()
    }
}

/// Bảng nguyên âm × 6 thanh (không, sắc, huyền, hỏi, ngã, nặng).
const TONED: [(char, [char; 6]); 12] = [
    ('a', ['a', 'á', 'à', 'ả', 'ã', 'ạ']),
    ('ă', ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ']),
    ('â', ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ']),
    ('e', ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ']),
    ('ê', ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ']),
    ('i', ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị']),
    ('o', ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ']),
    ('ô', ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ']),
    ('ơ', ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ']),
    ('u', ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ']),
    ('ư', ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự']),
    ('y', ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ']),
];

fn compose(base: char, mark: Mark, tone: Tone) -> char {
    let marked = match (base, mark) {
        ('a', Mark::Hat) => 'â',
        ('a', Mark::Breve) => 'ă',
        ('e', Mark::Hat) => 'ê',
        ('o', Mark::Hat) => 'ô',
        ('o', Mark::Horn) => 'ơ',
        ('u', Mark::Horn) => 'ư',
        ('d', Mark::Stroke) => 'đ',
        _ => base,
    };
    if tone == Tone::None {
        return marked;
    }
    TONED
        .iter()
        .find(|(v, _)| *v == marked)
        .map(|(_, row)| row[tone as usize])
        .unwrap_or(marked)
}
