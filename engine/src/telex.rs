//! Luật gõ Telex: áp từng phím vào `Word`.
//!
//! Gõ tự do: phím dấu có thể gõ cuối từ ("tieengs" → "tiếng").
//! Gõ lặp phím để huỷ: "ass" → "as", "aaa" → "aa", "ddd" → "dd".

use crate::Config;
use crate::word::{Letter, Mark, Tone, Word};

pub fn apply(word: &mut Word, key: char, cfg: &Config) {
    let k = key.to_ascii_lowercase();
    let handled = match k {
        's' => tone(word, Tone::Sac),
        'f' => tone(word, Tone::Huyen),
        'r' => tone(word, Tone::Hoi),
        'x' => tone(word, Tone::Nga),
        'j' => tone(word, Tone::Nang),
        'z' => clear_tone(word),
        'a' | 'e' | 'o' => hat(word, k),
        'd' => stroke(word),
        'w' => horn(word, key, cfg),
        _ => false,
    };
    if !handled {
        word.letters.push(Letter::new(key));
    }
}

/// Trả về `true` nếu phím đã được dùng làm dấu (không cần thêm chữ).
fn tone(word: &mut Word, t: Tone) -> bool {
    if word.vowel_group().is_none() {
        return false;
    }
    if word.tone == t {
        // Gõ lặp → huỷ dấu và in phím ra như chữ thường.
        word.tone = Tone::None;
        return false;
    }
    word.tone = t;
    true
}

fn clear_tone(word: &mut Word) -> bool {
    if word.tone == Tone::None {
        return false;
    }
    word.tone = Tone::None;
    true
}

/// aa → â, ee → ê, oo → ô (tìm trong cụm nguyên âm, không cần liền kề).
fn hat(word: &mut Word, k: char) -> bool {
    let Some(g) = word.vowel_group() else { return false };
    let Some(i) = (g.start..g.end).rev().find(|&i| word.letters[i].base == k) else {
        return false;
    };
    let l = &mut word.letters[i];
    if l.mark == Mark::Hat {
        l.mark = Mark::None;
        return false;
    }
    l.mark = Mark::Hat;
    true
}

/// dd → đ, chỉ áp cho chữ d đầu từ.
fn stroke(word: &mut Word) -> bool {
    let Some(first) = word.letters.first_mut() else { return false };
    if first.base != 'd' {
        return false;
    }
    if first.mark == Mark::Stroke {
        first.mark = Mark::None;
        return false;
    }
    first.mark = Mark::Stroke;
    true
}

/// w: uo → ươ, ua → ưa, a → ă, o → ơ, u → ư.
/// Đứng riêng (không có nguyên âm) → ư nếu `cfg.w_standalone`.
fn horn(word: &mut Word, key: char, cfg: &Config) -> bool {
    let Some(g) = word.vowel_group() else {
        if cfg.w_standalone {
            word.letters.push(Letter {
                base: 'u',
                upper: key.is_ascii_uppercase(),
                mark: Mark::Horn,
            });
            return true;
        }
        return false;
    };
    let l = &mut word.letters;

    // "uo" → "ươ" (thuowng → thương)
    if let Some(i) = (g.start..g.end.saturating_sub(1)).find(|&i| l[i].base == 'u' && l[i + 1].base == 'o') {
        if l[i].mark == Mark::Horn && l[i + 1].mark == Mark::Horn {
            l[i].mark = Mark::None;
            l[i + 1].mark = Mark::None;
            return false;
        }
        l[i].mark = Mark::Horn;
        l[i + 1].mark = Mark::Horn;
        return true;
    }

    // "ua" → "ưa" (muaw → mưa); "qua" đã bị loại khỏi cụm nên vẫn ra "quă".
    let target = (g.start..g.end.saturating_sub(1))
        .find(|&i| l[i].base == 'u' && l[i + 1].base == 'a')
        .or_else(|| (g.start..g.end).rev().find(|&i| matches!(l[i].base, 'a' | 'o' | 'u')));
    let Some(i) = target else { return false };

    let want = if l[i].base == 'a' { Mark::Breve } else { Mark::Horn };
    if l[i].mark == want {
        l[i].mark = Mark::None;
        return false;
    }
    l[i].mark = want;
    true
}
