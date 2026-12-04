//! Lõi bộ gõ UniKey dịch sang Rust.
//!
//! Dựa trên `ukengine.cpp` / `inputproc.cpp` của UniKey
//! (Copyright (C) 2000-2005 Pham Kim Long, LGPL-2.0-or-later), bản trong ibus-unikey.
//! Chỉ giữ kiểu gõ Telex và bảng mã Unicode dựng sẵn; logic xử lý giữ nguyên cấu trúc
//! của bản gốc để dễ đối chiếu. Thay đổi của MingKey được ghi chú "MingKey:".

#![allow(non_upper_case_globals)]

// ---------------------------------------------------------------------------
// Ký hiệu chữ (VnLexiName): mỗi chữ có bản HOA (số chẵn) và thường (số lẻ);
// nguyên âm có thêm 5 dấu thanh (sắc, huyền, hỏi, ngã, nặng), mỗi dấu cách nhau 2.
// ---------------------------------------------------------------------------

pub type Lexi = i16;
pub const NV: Lexi = -1;

const LEXI_CHARS: &str = concat!(
    "AaÁáÀàẢảÃãẠạ", "ÂâẤấẦầẨẩẪẫẬậ", "ĂăẮắẰằẲẳẴẵẶặ", "BbCcDdĐđ",
    "EeÉéÈèẺẻẼẽẸẹ", "ÊêẾếỀềỂểỄễỆệ", "FfGgHh", "IiÍíÌìỈỉĨĩỊị", "JjKkLlMmNn",
    "OoÓóÒòỎỏÕõỌọ", "ÔôỐốỒồỔổỖỗỘộ", "ƠơỚớỜờỞởỠỡỢợ", "PpQqRrSsTt",
    "UuÚúÙùỦủŨũỤụ", "ƯưỨứỪừỬửỮữỰự", "VvWwXx", "YyÝýỲỳỶỷỸỹỴỵ", "Zz",
);
const LEXI_COUNT: usize = 186;
/// Vị trí đầu mỗi nhóm nguyên âm (12 ký hiệu: hoa/thường × 6 thanh).
const VOWEL_GROUPS: [Lexi; 12] = [0, 12, 24, 44, 56, 74, 96, 108, 120, 142, 154, 172];

const la: Lexi = 1;
const lar: Lexi = 13;
const lab: Lexi = 25;
const ld: Lexi = 41;
const ldd: Lexi = 43;
const le: Lexi = 45;
const ler: Lexi = 57;
const li: Lexi = 75;
const lo: Lexi = 97;
const lor: Lexi = 109;
const loh: Lexi = 121;
const lu: Lexi = 143;
const luh: Lexi = 155;
const ly: Lexi = 173;

/// Ký hiệu chữ thường của chữ cái a–z.
const fn az(c: u8) -> Lexi {
    match c {
        b'a' => 1, b'b' => 37, b'c' => 39, b'd' => 41, b'e' => 45, b'f' => 69, b'g' => 71,
        b'h' => 73, b'i' => 75, b'j' => 87, b'k' => 89, b'l' => 91, b'm' => 93, b'n' => 95,
        b'o' => 97, b'p' => 133, b'q' => 135, b'r' => 137, b's' => 139, b't' => 141,
        b'u' => 143, b'v' => 167, b'w' => 169, b'x' => 171, b'y' => 173, b'z' => 185,
        _ => NV,
    }
}

fn lexi_char(i: Lexi) -> char {
    use std::sync::OnceLock;
    static TABLE: OnceLock<Vec<char>> = OnceLock::new();
    let t = TABLE.get_or_init(|| LEXI_CHARS.chars().collect());
    debug_assert_eq!(t.len(), LEXI_COUNT);
    t[i as usize]
}

fn vowel_group(x: Lexi) -> Option<Lexi> {
    VOWEL_GROUPS.iter().copied().find(|&g| x >= g && x < g + 12)
}

fn is_vowel(x: Lexi) -> bool {
    x >= 0 && vowel_group(x).is_some()
}

fn to_lower(x: Lexi) -> Lexi {
    if x != NV && x % 2 == 0 { x + 1 } else { x }
}

/// Bỏ dấu thanh (StdVnNoTone), giữ hoa/thường.
fn no_tone(x: Lexi) -> Lexi {
    match vowel_group(x) {
        Some(g) if x >= 0 => g + (x - g) % 2,
        _ => x,
    }
}

/// Chữ gốc không dấu phụ (StdVnRootChar), cho ký hiệu chữ thường không thanh.
fn root(x: Lexi) -> Lexi {
    match x {
        lar | lab => la,
        ler => le,
        lor | loh => lo,
        luh => lu,
        ldd => ld,
        _ => x,
    }
}

fn iso_lexi(c: char) -> Lexi {
    if c.is_ascii_alphabetic() {
        let l = az(c.to_ascii_lowercase() as u8);
        if c.is_ascii_uppercase() { l - 1 } else { l }
    } else {
        NV
    }
}

// ---------------------------------------------------------------------------
// Cụm nguyên âm (VowelSeq) và phụ âm (ConSeq)
// ---------------------------------------------------------------------------

type Seq = i8;
const NIL: Seq = -1;

mod vs {
    use super::Seq;
    pub const A: Seq = 0; pub const AR: Seq = 1; pub const AB: Seq = 2; pub const E: Seq = 3;
    pub const ER: Seq = 4; pub const I: Seq = 5; pub const O: Seq = 6; pub const OR: Seq = 7;
    pub const OH: Seq = 8; pub const U: Seq = 9; pub const UH: Seq = 10; pub const Y: Seq = 11;
    pub const AI: Seq = 12; pub const AO: Seq = 13; pub const AU: Seq = 14; pub const AY: Seq = 15;
    pub const ARU: Seq = 16; pub const ARY: Seq = 17; pub const EO: Seq = 18; pub const EU: Seq = 19;
    pub const ERU: Seq = 20; pub const IA: Seq = 21; pub const IE: Seq = 22; pub const IER: Seq = 23;
    pub const IU: Seq = 24; pub const OA: Seq = 25; pub const OAB: Seq = 26; pub const OE: Seq = 27;
    pub const OI: Seq = 28; pub const ORI: Seq = 29; pub const OHI: Seq = 30; pub const UA: Seq = 31;
    pub const UAR: Seq = 32; pub const UE: Seq = 33; pub const UER: Seq = 34; pub const UI: Seq = 35;
    pub const UO: Seq = 36; pub const UOR: Seq = 37; pub const UOH: Seq = 38; pub const UU: Seq = 39;
    pub const UY: Seq = 40; pub const UHA: Seq = 41; pub const UHI: Seq = 42; pub const UHO: Seq = 43;
    pub const UHOH: Seq = 44; pub const UHU: Seq = 45; pub const YE: Seq = 46; pub const YER: Seq = 47;
    pub const IEU: Seq = 48; pub const IERU: Seq = 49; pub const OAI: Seq = 50; pub const OAY: Seq = 51;
    pub const OEO: Seq = 52; pub const UAY: Seq = 53; pub const UARY: Seq = 54; pub const UOI: Seq = 55;
    pub const UOU: Seq = 56; pub const UORI: Seq = 57; pub const UOHI: Seq = 58; pub const UOHU: Seq = 59;
    pub const UYA: Seq = 60; pub const UYE: Seq = 61; pub const UYER: Seq = 62; pub const UYU: Seq = 63;
    pub const UHOI: Seq = 64; pub const UHOU: Seq = 65; pub const UHOHI: Seq = 66; pub const UHOHU: Seq = 67;
    pub const YEU: Seq = 68; pub const YERU: Seq = 69;
}

#[allow(dead_code)]
mod cs {
    use super::Seq;
    pub const B: Seq = 0; pub const C: Seq = 1; pub const CH: Seq = 2; pub const D: Seq = 3;
    pub const DD: Seq = 4; pub const DZ: Seq = 5; pub const G: Seq = 6; pub const GH: Seq = 7;
    pub const GI: Seq = 8; pub const GIN: Seq = 9; pub const H: Seq = 10; pub const K: Seq = 11;
    pub const KH: Seq = 12; pub const L: Seq = 13; pub const M: Seq = 14; pub const N: Seq = 15;
    pub const NG: Seq = 16; pub const NGH: Seq = 17; pub const NH: Seq = 18; pub const P: Seq = 19;
    pub const PH: Seq = 20; pub const Q: Seq = 21; pub const QU: Seq = 22; pub const R: Seq = 23;
    pub const S: Seq = 24; pub const T: Seq = 25; pub const TH: Seq = 26; pub const TR: Seq = 27;
    pub const V: Seq = 28; pub const X: Seq = 29;
}

struct VSeqInfo {
    len: i32,
    complete: bool,
    con_suffix: bool,
    v: [Lexi; 3],
    sub: [Seq; 3],
    roof_pos: i32,
    with_roof: Seq,
    hook_pos: i32,
    with_hook: Seq,
}

const fn r(
    len: i32, complete: i32, con_suffix: i32, v: [Lexi; 3], sub: [Seq; 3],
    roof_pos: i32, with_roof: Seq, hook_pos: i32, with_hook: Seq,
) -> VSeqInfo {
    VSeqInfo { len, complete: complete != 0, con_suffix: con_suffix != 0, v, sub, roof_pos, with_roof, hook_pos, with_hook }
}

use vs::*;
static VSEQ: [VSeqInfo; 70] = [
    r(1, 1, 1, [la, NV, NV], [A, NIL, NIL], -1, AR, -1, AB),
    r(1, 1, 1, [lar, NV, NV], [AR, NIL, NIL], 0, NIL, -1, AB),
    r(1, 1, 1, [lab, NV, NV], [AB, NIL, NIL], -1, AR, 0, NIL),
    r(1, 1, 1, [le, NV, NV], [E, NIL, NIL], -1, ER, -1, NIL),
    r(1, 1, 1, [ler, NV, NV], [ER, NIL, NIL], 0, NIL, -1, NIL),
    r(1, 1, 1, [li, NV, NV], [I, NIL, NIL], -1, NIL, -1, NIL),
    r(1, 1, 1, [lo, NV, NV], [O, NIL, NIL], -1, OR, -1, OH),
    r(1, 1, 1, [lor, NV, NV], [OR, NIL, NIL], 0, NIL, -1, OH),
    r(1, 1, 1, [loh, NV, NV], [OH, NIL, NIL], -1, OR, 0, NIL),
    r(1, 1, 1, [lu, NV, NV], [U, NIL, NIL], -1, NIL, -1, UH),
    r(1, 1, 1, [luh, NV, NV], [UH, NIL, NIL], -1, NIL, 0, NIL),
    r(1, 1, 1, [ly, NV, NV], [Y, NIL, NIL], -1, NIL, -1, NIL),
    r(2, 1, 0, [la, li, NV], [A, AI, NIL], -1, NIL, -1, NIL),
    r(2, 1, 0, [la, lo, NV], [A, AO, NIL], -1, NIL, -1, NIL),
    r(2, 1, 0, [la, lu, NV], [A, AU, NIL], -1, ARU, -1, NIL),
    r(2, 1, 0, [la, ly, NV], [A, AY, NIL], -1, ARY, -1, NIL),
    r(2, 1, 0, [lar, lu, NV], [AR, ARU, NIL], 0, NIL, -1, NIL),
    r(2, 1, 0, [lar, ly, NV], [AR, ARY, NIL], 0, NIL, -1, NIL),
    r(2, 1, 0, [le, lo, NV], [E, EO, NIL], -1, NIL, -1, NIL),
    r(2, 0, 0, [le, lu, NV], [E, EU, NIL], -1, ERU, -1, NIL),
    r(2, 1, 0, [ler, lu, NV], [ER, ERU, NIL], 0, NIL, -1, NIL),
    r(2, 1, 0, [li, la, NV], [I, IA, NIL], -1, NIL, -1, NIL),
    r(2, 0, 1, [li, le, NV], [I, IE, NIL], -1, IER, -1, NIL),
    r(2, 1, 1, [li, ler, NV], [I, IER, NIL], 1, NIL, -1, NIL),
    r(2, 1, 0, [li, lu, NV], [I, IU, NIL], -1, NIL, -1, NIL),
    r(2, 1, 1, [lo, la, NV], [O, OA, NIL], -1, NIL, -1, OAB),
    r(2, 1, 1, [lo, lab, NV], [O, OAB, NIL], -1, NIL, 1, NIL),
    r(2, 1, 1, [lo, le, NV], [O, OE, NIL], -1, NIL, -1, NIL),
    r(2, 1, 0, [lo, li, NV], [O, OI, NIL], -1, ORI, -1, OHI),
    r(2, 1, 0, [lor, li, NV], [OR, ORI, NIL], 0, NIL, -1, OHI),
    r(2, 1, 0, [loh, li, NV], [OH, OHI, NIL], -1, ORI, 0, NIL),
    r(2, 1, 1, [lu, la, NV], [U, UA, NIL], -1, UAR, -1, UHA),
    r(2, 1, 1, [lu, lar, NV], [U, UAR, NIL], 1, NIL, -1, NIL),
    r(2, 0, 1, [lu, le, NV], [U, UE, NIL], -1, UER, -1, NIL),
    r(2, 1, 1, [lu, ler, NV], [U, UER, NIL], 1, NIL, -1, NIL),
    r(2, 1, 0, [lu, li, NV], [U, UI, NIL], -1, NIL, -1, UHI),
    r(2, 0, 1, [lu, lo, NV], [U, UO, NIL], -1, UOR, -1, UHO),
    r(2, 1, 1, [lu, lor, NV], [U, UOR, NIL], 1, NIL, -1, UOH),
    r(2, 1, 1, [lu, loh, NV], [U, UOH, NIL], -1, UOR, 1, UHOH),
    r(2, 0, 0, [lu, lu, NV], [U, UU, NIL], -1, NIL, -1, UHU),
    r(2, 1, 1, [lu, ly, NV], [U, UY, NIL], -1, NIL, -1, NIL),
    r(2, 1, 0, [luh, la, NV], [UH, UHA, NIL], -1, NIL, 0, NIL),
    r(2, 1, 0, [luh, li, NV], [UH, UHI, NIL], -1, NIL, 0, NIL),
    r(2, 0, 1, [luh, lo, NV], [UH, UHO, NIL], -1, NIL, 0, UHOH),
    r(2, 1, 1, [luh, loh, NV], [UH, UHOH, NIL], -1, NIL, 0, NIL),
    r(2, 1, 0, [luh, lu, NV], [UH, UHU, NIL], -1, NIL, 0, NIL),
    r(2, 0, 1, [ly, le, NV], [Y, YE, NIL], -1, YER, -1, NIL),
    r(2, 1, 1, [ly, ler, NV], [Y, YER, NIL], 1, NIL, -1, NIL),
    r(3, 0, 0, [li, le, lu], [I, IE, IEU], -1, IERU, -1, NIL),
    r(3, 1, 0, [li, ler, lu], [I, IER, IERU], 1, NIL, -1, NIL),
    r(3, 1, 0, [lo, la, li], [O, OA, OAI], -1, NIL, -1, NIL),
    r(3, 1, 0, [lo, la, ly], [O, OA, OAY], -1, NIL, -1, NIL),
    r(3, 1, 0, [lo, le, lo], [O, OE, OEO], -1, NIL, -1, NIL),
    r(3, 0, 0, [lu, la, ly], [U, UA, UAY], -1, UARY, -1, NIL),
    r(3, 1, 0, [lu, lar, ly], [U, UAR, UARY], 1, NIL, -1, NIL),
    r(3, 0, 0, [lu, lo, li], [U, UO, UOI], -1, UORI, -1, UHOI),
    r(3, 0, 0, [lu, lo, lu], [U, UO, UOU], -1, NIL, -1, UHOU),
    r(3, 1, 0, [lu, lor, li], [U, UOR, UORI], 1, NIL, -1, UOHI),
    r(3, 0, 0, [lu, loh, li], [U, UOH, UOHI], -1, UORI, 1, UHOHI),
    r(3, 0, 0, [lu, loh, lu], [U, UOH, UOHU], -1, NIL, 1, UHOHU),
    r(3, 1, 0, [lu, ly, la], [U, UY, UYA], -1, NIL, -1, NIL),
    r(3, 0, 1, [lu, ly, le], [U, UY, UYE], -1, UYER, -1, NIL),
    r(3, 1, 1, [lu, ly, ler], [U, UY, UYER], 2, NIL, -1, NIL),
    r(3, 1, 0, [lu, ly, lu], [U, UY, UYU], -1, NIL, -1, NIL),
    r(3, 0, 0, [luh, lo, li], [UH, UHO, UHOI], -1, NIL, 0, UHOHI),
    r(3, 0, 0, [luh, lo, lu], [UH, UHO, UHOU], -1, NIL, 0, UHOHU),
    r(3, 1, 0, [luh, loh, li], [UH, UHOH, UHOHI], -1, NIL, 0, NIL),
    r(3, 1, 0, [luh, loh, lu], [UH, UHOH, UHOHU], -1, NIL, 0, NIL),
    r(3, 0, 0, [ly, le, lu], [Y, YE, YEU], -1, YERU, -1, NIL),
    r(3, 1, 0, [ly, ler, lu], [Y, YER, YERU], 1, NIL, -1, NIL),
];

struct CSeqInfo {
    len: i32,
    c: [Lexi; 3],
    suffix: bool,
}

const fn c(s: &[u8], suffix: bool) -> CSeqInfo {
    let mut v = [NV; 3];
    let mut i = 0;
    while i < s.len() {
        v[i] = az(s[i]);
        i += 1;
    }
    CSeqInfo { len: s.len() as i32, c: v, suffix }
}

static CSEQ: [CSeqInfo; 30] = [
    c(b"b", false), c(b"c", true), c(b"ch", true), c(b"d", false),
    CSeqInfo { len: 1, c: [ldd, NV, NV], suffix: false },
    c(b"dz", false), c(b"g", false), c(b"gh", false), c(b"gi", false), c(b"gin", false),
    c(b"h", false), c(b"k", false), c(b"kh", false), c(b"l", false), c(b"m", true),
    c(b"n", true), c(b"ng", true), c(b"ngh", false), c(b"nh", true), c(b"p", true),
    c(b"ph", false), c(b"q", false), c(b"qu", false), c(b"r", false), c(b"s", false),
    c(b"t", true), c(b"th", false), c(b"tr", false), c(b"v", false), c(b"x", false),
];

/// Các cặp (cụm nguyên âm, phụ âm cuối) hợp lệ.
static VC_PAIRS: &[(Seq, &[Seq])] = {
    use cs::*;
    &[
        (vs::A, &[C, CH, M, N, NG, NH, P, T]),
        (vs::AR, &[C, M, N, NG, P, T]),
        (vs::AB, &[C, M, N, NG, P, T]),
        (vs::E, &[C, CH, M, N, NG, NH, P, T]),
        (vs::ER, &[C, CH, M, N, NH, P, T]),
        (vs::I, &[C, CH, M, N, NH, P, T]),
        (vs::O, &[C, M, N, NG, P, T]),
        (vs::OR, &[C, M, N, NG, P, T]),
        (vs::OH, &[M, N, P, T]),
        (vs::U, &[C, M, N, NG, P, T]),
        (vs::UH, &[C, M, N, NG, T]),
        (vs::Y, &[T]),
        (vs::IE, &[C, M, N, NG, P, T]),
        (vs::IER, &[C, M, N, NG, P, T]),
        (vs::OA, &[C, CH, M, N, NG, NH, P, T]),
        (vs::OAB, &[C, M, N, NG, T]),
        (vs::OE, &[N, T]),
        (vs::UA, &[N, NG, T]),
        (vs::UAR, &[N, NG, T]),
        (vs::UE, &[C, CH, N, NH]),
        (vs::UER, &[C, CH, N, NH]),
        (vs::UO, &[C, M, N, NG, P, T]),
        (vs::UOR, &[C, M, N, NG, T]),
        (vs::UHO, &[C, M, N, NG, P, T]),
        (vs::UHOH, &[C, M, N, NG, P, T]),
        (vs::UY, &[C, CH, N, NH, P, T]),
        (vs::YE, &[M, N, NG, P, T]),
        (vs::YER, &[M, N, NG, T]),
        (vs::UYE, &[N, T]),
        (vs::UYER, &[N, T]),
    ]
};

fn vinfo(s: Seq) -> &'static VSeqInfo {
    &VSEQ[s as usize]
}

fn lookup_vseq(v1: Lexi, v2: Lexi, v3: Lexi) -> Seq {
    VSEQ.iter().position(|x| x.v == [v1, v2, v3]).map_or(NIL, |i| i as Seq)
}

fn lookup_cseq(c1: Lexi, c2: Lexi, c3: Lexi) -> Seq {
    CSEQ.iter().position(|x| x.c == [c1, c2, c3]).map_or(NIL, |i| i as Seq)
}

fn is_valid_cv(c: Seq, v: Seq) -> bool {
    if c == NIL || v == NIL {
        return true;
    }
    let v0 = vinfo(v).v[0];
    if (c == cs::GI && v0 == li) || (c == cs::QU && v0 == lu) {
        return false; // gi không đi với i, qu không đi với u
    }
    if c == cs::K {
        // k chỉ đi với các cụm sau
        return [E, I, Y, ER, EO, EU, ERU, IA, IE, IER, IEU, IERU].contains(&v);
    }
    true
}

fn is_valid_vc(v: Seq, c: Seq) -> bool {
    if v == NIL || c == NIL {
        return true;
    }
    if !vinfo(v).con_suffix || !CSEQ[c as usize].suffix {
        return false;
    }
    VC_PAIRS.iter().any(|(pv, cs)| *pv == v && cs.contains(&c))
}

fn is_valid_cvc(c1: Seq, v: Seq, c2: Seq) -> bool {
    if v == NIL {
        return c1 == NIL || c2 != NIL;
    }
    if c1 == NIL {
        return is_valid_vc(v, c2);
    }
    if c2 == NIL {
        return is_valid_cv(c1, v);
    }
    let ok_cv = is_valid_cv(c1, v);
    let ok_vc = is_valid_vc(v, c2);
    if ok_cv && ok_vc {
        return true;
    }
    if !ok_vc {
        // quyn, quynh
        if c1 == cs::QU && v == Y && (c2 == cs::N || c2 == cs::NH) {
            return true;
        }
        // gieng, giêng
        if c1 == cs::GI && (v == E || v == ER) && (c2 == cs::N || c2 == cs::NG) {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Phím → sự kiện (Telex)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EvType {
    RoofA, RoofE, RoofO, HookAll, Dd, Tone, TelexW, MapChar, Normal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ch {
    Vn, WordBreak, NonVn, Reset,
}

#[derive(Clone, Copy, Debug)]
struct KeyEvent {
    ev: EvType,
    ch: Ch,
    sym: Lexi,
    key: char,
    tone: i32,
}

/// Ký tự ngắt từ (bỏ ~ ` ^ như bản gốc).
pub const WORD_BREAK: &[char] = &[
    ',', ';', ':', '.', '"', '\'', '!', '?', ' ', '<', '>', '=', '+', '-', '*', '/', '\\',
    '_', '@', '#', '$', '%', '&', '(', ')', '{', '}', '[', ']', '|',
];

fn char_type(c: char) -> Ch {
    if WORD_BREAK.contains(&c) {
        Ch::WordBreak
    } else if (c as u32) <= 32 {
        Ch::Reset
    } else if c.is_ascii_alphabetic() {
        if matches!(c.to_ascii_lowercase(), 'j' | 'f' | 'w') { Ch::NonVn } else { Ch::Vn }
    } else {
        Ch::NonVn
    }
}

fn key_symbol(c: char) -> KeyEvent {
    KeyEvent { ev: EvType::Normal, ch: char_type(c), sym: iso_lexi(c), key: c, tone: 0 }
}

fn key_event(c: char, opts: &Options) -> KeyEvent {
    let mut e = key_symbol(c);
    let (ev, tone) = match c.to_ascii_lowercase() {
        'z' => (EvType::Tone, 0),
        's' => (EvType::Tone, 1),
        'f' => (EvType::Tone, 2),
        'r' => (EvType::Tone, 3),
        'x' => (EvType::Tone, 4),
        'j' => (EvType::Tone, 5),
        'w' if opts.w_standalone => (EvType::TelexW, 0),
        'w' => (EvType::HookAll, 0),
        'a' => (EvType::RoofA, 0),
        'e' => (EvType::RoofE, 0),
        'o' => (EvType::RoofO, 0),
        'd' => (EvType::Dd, 0),
        _ => (EvType::Normal, 0),
    };
    e.ev = ev;
    e.tone = tone;
    e
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Gõ dấu tự do (dấu ở cuối từ vẫn được).
    pub free_marking: bool,
    /// Đặt dấu kiểu mới: hoà, thuỷ.
    pub modern_style: bool,
    /// Kiểm tra chính tả: từ không hợp lệ thì không bỏ dấu tiếp.
    pub spell_check: bool,
    /// Tự khôi phục phím đã gõ khi kết thúc một từ sai chính tả.
    pub auto_restore: bool,
    /// `w` đứng riêng → `ư`.
    pub w_standalone: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Form {
    NonVn, Empty, C, V, Cv, Vc, Cvc,
}

#[derive(Clone, Copy, Debug)]
struct WordInfo {
    form: Form,
    c1: i32,
    v_off: i32,
    c2: i32,
    /// Như `union { vseq; cseq; }` của bản gốc.
    seq: Seq,
    caps: bool,
    tone: i32,
    sym: Lexi,
    key: char,
}

const EMPTY: WordInfo =
    WordInfo { form: Form::Empty, c1: -1, v_off: -1, c2: -1, seq: NIL, caps: false, tone: 0, sym: NV, key: '\0' };

const MAX: usize = 128;

pub struct UkEngine {
    pub opts: Options,
    buf: [WordInfo; MAX],
    cur: i32,
    keys: [(KeyEvent, bool); MAX],
    key_cur: i32,
    change_pos: i32,
    backs: i32,
    single_mode: bool,
    out: String,
    output_written: bool,
    reverted: bool,
    key_restored: bool,
    key_restoring: bool,
    used_as_map_char: bool,
}

impl UkEngine {
    pub fn new(opts: Options) -> Self {
        UkEngine {
            opts,
            buf: [EMPTY; MAX],
            cur: -1,
            keys: [(key_symbol(' '), false); MAX],
            key_cur: -1,
            change_pos: 0,
            backs: 0,
            single_mode: false,
            out: String::new(),
            output_written: false,
            reverted: false,
            key_restored: false,
            key_restoring: false,
            used_as_map_char: false,
        }
    }

    fn e(&self, i: i32) -> &WordInfo {
        &self.buf[i as usize]
    }

    fn em(&mut self, i: i32) -> &mut WordInfo {
        &mut self.buf[i as usize]
    }

    pub fn reset(&mut self) {
        self.cur = -1;
        self.key_cur = -1;
        self.single_mode = false;
    }

    /// Chữ của từ đang gõ.
    pub fn current_word(&self) -> String {
        let mut start = self.cur;
        while start >= 0 && self.e(start).form != Form::Empty {
            start -= 1;
        }
        (start + 1..=self.cur).map(|i| self.render(i)).collect()
    }

    /// MingKey: từ đang gõ không phải tiếng Việt hợp lệ (gõ xong sẽ bị khôi phục phím).
    pub fn word_invalid(&self) -> bool {
        self.last_word_is_non_vn()
    }

    /// Phím thô của từ đang gõ.
    pub fn current_keys(&self) -> String {
        let mut start = self.key_cur;
        while start >= 0 && self.keys[start as usize].0.ch != Ch::WordBreak {
            start -= 1;
        }
        (start + 1..=self.key_cur).map(|i| self.keys[i as usize].0.key).collect()
    }

    fn render(&self, i: i32) -> char {
        let w = self.e(i);
        if w.sym != NV {
            lexi_char(w.sym - w.caps as Lexi + (w.tone * 2) as Lexi)
        } else {
            w.key
        }
    }

    /// Xử lý một phím. `None`: để phím đi qua. `Some((n, s))`: xoá n ký tự rồi gõ s.
    pub fn process(&mut self, key: char) -> Option<(usize, String)> {
        self.prepare_buffer();
        self.backs = 0;
        self.change_pos = self.cur + 1;
        self.out.clear();
        self.output_written = false;
        self.reverted = false;
        self.key_restored = false;
        self.key_restoring = false;

        let mut ev = key_event(key, &self.opts);
        let mut ret = self.dispatch(&mut ev);

        if self.cur >= 0
            && self.e(self.cur).form == Form::NonVn
            && ev.ch == Ch::Vn
            && (!self.opts.spell_check || self.single_mode)
        {
            // Sai chính tả nhưng không kiểm tra: coi chữ mới là đầu một từ mới.
            ret = self.process_no_spell_check(&ev);
        }

        // Chỉ ghi phím nếu phím đó không làm reset.
        if self.cur >= 0 {
            ev.ch = char_type(ev.key);
            self.key_cur += 1;
            self.keys[self.key_cur as usize] = (ev, ret && !self.key_restored);
        }

        if !ret {
            return None;
        }
        if !self.output_written {
            self.write_output();
        }
        Some((self.backs as usize, self.out.clone()))
    }

    fn dispatch(&mut self, ev: &mut KeyEvent) -> bool {
        match ev.ev {
            EvType::RoofA | EvType::RoofE | EvType::RoofO => self.process_roof(ev),
            EvType::HookAll => self.process_hook(ev),
            EvType::Dd => self.process_dd(ev),
            EvType::Tone => self.process_tone(ev),
            EvType::TelexW => self.process_telex_w(ev),
            EvType::MapChar => self.process_map_char(ev),
            EvType::Normal => self.process_append(ev),
        }
    }

    fn write_output(&mut self) {
        self.out = (self.change_pos..=self.cur).map(|i| self.render(i)).collect();
    }

    fn mark_change(&mut self, pos: i32) {
        if pos < self.change_pos {
            // Unicode: mỗi ký hiệu là một ký tự trên màn hình.
            self.backs += self.change_pos - pos;
            self.change_pos = pos;
        }
    }

    fn prepare_buffer(&mut self) {
        if self.cur >= 0 && self.cur + 10 >= MAX as i32 {
            // Bỏ ít nhất nửa đầu, không cắt giữa một từ.
            let mut rid = self.cur / 2;
            while self.e(rid).form != Form::Empty && rid < self.cur {
                rid += 1;
            }
            if rid == self.cur {
                self.cur = -1;
            } else {
                rid += 1;
                self.buf.copy_within(rid as usize..=self.cur as usize, 0);
                self.cur -= rid;
            }
        }
        if self.key_cur > 0 && self.key_cur + 1 >= MAX as i32 {
            let rid = self.key_cur / 2;
            self.keys.copy_within(rid as usize..=self.key_cur as usize, 0);
            self.key_cur -= rid;
        }
    }

    fn tone_position(&self, s: Seq, terminated: bool) -> i32 {
        if s == NIL {
            return 0;
        }
        let info = vinfo(s);
        if info.len == 1 {
            return 0;
        }
        if info.roof_pos != -1 {
            return info.roof_pos;
        }
        if info.hook_pos != -1 {
            if s == UHOH || s == UHOHI || s == UHOHU {
                return 1;
            }
            return info.hook_pos;
        }
        if info.len == 3 {
            return 1;
        }
        if self.opts.modern_style && (s == OA || s == OE || s == UY) {
            return 1;
        }
        if terminated { 0 } else { 1 }
    }

    fn c1_c2_of_current(&self) -> (Seq, Seq) {
        let w = self.e(self.cur);
        let c1 = if w.c1 != -1 { self.e(self.cur - w.c1).seq } else { NIL };
        let c2 = if w.c2 != -1 { self.e(self.cur - w.c2).seq } else { NIL };
        (c1, c2)
    }

    fn lookup_from_buffer(&self, start: i32, len: i32) -> Seq {
        let s = |i: i32| if i < len { self.e(start + i).sym } else { NV };
        lookup_vseq(s(0), s(1), s(2))
    }

    fn set_subs(&mut self, v_start: i32, new_vs: Seq) {
        if new_vs == NIL {
            return;
        }
        let p = vinfo(new_vs);
        for i in 0..p.len {
            self.em(v_start + i).seq = p.sub[i as usize];
        }
    }

    fn move_tone(&mut self, from: i32, to: i32, tone: i32) {
        if from != to && tone != 0 {
            self.mark_change(to);
            self.em(to).tone = tone;
            self.mark_change(from);
            self.em(from).tone = 0;
        }
    }

    fn undo_with_append(&mut self, ev: &mut KeyEvent) -> bool {
        self.single_mode = false;
        self.process_append(ev);
        self.reverted = true;
        true
    }

    // aa → â, ee → ê, oo → ô
    fn process_roof(&mut self, ev: &mut KeyEvent) -> bool {
        if self.cur < 0 || self.e(self.cur).v_off < 0 {
            return self.process_append(ev);
        }
        let target = match ev.ev {
            EvType::RoofA => lar,
            EvType::RoofE => ler,
            EvType::RoofO => lor,
            _ => NV,
        };

        let v_end = self.cur - self.e(self.cur).v_off;
        let s = self.e(v_end).seq;
        let info = vinfo(s);
        let v_start = v_end - (info.len - 1);
        let cur_tone_pos = v_start + self.tone_position(s, v_end == self.cur);
        let tone = self.e(cur_tone_pos).tone;

        let double_uo = matches!(s, UHO | UHOH | UHOI | UHOHI);
        let mut new_vs = if double_uo {
            // ư+ơ → uô, ưo → uô, ươi → uôi, ưoi → uôi
            lookup_vseq(lu, lor, info.v[2])
        } else {
            info.with_roof
        };

        let mut roof_removed = false;
        if new_vs == NIL {
            if info.roof_pos == -1 {
                return self.process_append(ev); // không đặt mũ được
            }
            // đã có mũ → bỏ mũ
            let change_pos = v_start + info.roof_pos;
            let cur_ch = self.e(change_pos).sym;
            if target != NV && cur_ch != target {
                return self.process_append(ev);
            }
            let new_ch = if cur_ch == lar { la } else if cur_ch == ler { le } else { lo };
            if !self.opts.free_marking && change_pos != self.cur {
                return self.process_append(ev);
            }
            self.mark_change(change_pos);
            self.em(change_pos).sym = new_ch;
            new_vs = self.lookup_from_buffer(v_start, info.len);
            roof_removed = true;
        } else {
            let p = vinfo(new_vs);
            if target != NV && (p.roof_pos < 0 || p.v[p.roof_pos as usize] != target) {
                return self.process_append(ev);
            }
            let (c1, c2) = self.c1_c2_of_current();
            if !is_valid_cvc(c1, new_vs, c2) {
                return self.process_append(ev);
            }
            let change_pos = if double_uo { v_start } else { v_start + p.roof_pos };
            if !self.opts.free_marking && change_pos != self.cur {
                return self.process_append(ev);
            }
            self.mark_change(change_pos);
            if double_uo {
                self.em(v_start).sym = lu;
                self.em(v_start + 1).sym = lor;
            } else {
                self.em(change_pos).sym = p.v[p.roof_pos as usize];
            }
        }

        self.set_subs(v_start, new_vs);
        let new_tone_pos = v_start + self.tone_position(new_vs, v_end == self.cur);
        self.move_tone(cur_tone_pos, new_tone_pos, tone);

        if roof_removed {
            return self.undo_with_append(ev);
        }
        true
    }

    // Chỉ gọi từ process_hook: cụm bắt đầu bằng u/ư + o/ô/ơ.
    fn process_hook_with_uo(&mut self, ev: &mut KeyEvent) -> bool {
        if !self.opts.free_marking && self.e(self.cur).v_off != 0 {
            return self.process_append(ev);
        }
        let v_end = self.cur - self.e(self.cur).v_off;
        let s = self.e(v_end).seq;
        let info = vinfo(s);
        let v_start = v_end - (info.len - 1);
        let v = info.v;
        let cur_tone_pos = v_start + self.tone_position(s, v_end == self.cur);
        let tone = self.e(cur_tone_pos).tone;
        let mut hook_removed = false;

        let new_vs;
        if v[0] == lu {
            if v[1] == lo || v[1] == lor {
                let th_prefix = (s == UO || s == UOR)
                    && v_end == self.cur
                    && self.e(self.cur).form == Form::Cv
                    && self.cur >= 2
                    && self.e(self.cur - 2).seq == cs::TH;
                if th_prefix {
                    // thuo → thuơ
                    new_vs = UOH;
                    self.mark_change(v_start + 1);
                    self.em(v_start + 1).sym = loh;
                } else {
                    // uo → ươ
                    let h = vinfo(s).with_hook;
                    self.mark_change(v_start);
                    self.em(v_start).sym = luh;
                    new_vs = if h == NIL { NIL } else { vinfo(h).with_hook };
                    self.em(v_start + 1).sym = loh;
                }
            } else {
                // uơ → ươ
                new_vs = info.with_hook;
                self.mark_change(v_start);
                self.em(v_start).sym = luh;
            }
        } else if v[1] == lo {
            // ưo → ươ
            new_vs = info.with_hook;
            self.mark_change(v_start + 1);
            self.em(v_start + 1).sym = loh;
        } else {
            // ươ → uo
            new_vs = lookup_vseq(lu, lo, v[2]);
            self.mark_change(v_start);
            self.em(v_start).sym = lu;
            self.em(v_start + 1).sym = lo;
            hook_removed = true;
        }

        self.set_subs(v_start, new_vs);
        let new_tone_pos = v_start + self.tone_position(new_vs, v_end == self.cur);
        self.move_tone(cur_tone_pos, new_tone_pos, tone);

        if hook_removed {
            return self.undo_with_append(ev);
        }
        true
    }

    // w: a → ă, o → ơ, u → ư, uo → ươ
    fn process_hook(&mut self, ev: &mut KeyEvent) -> bool {
        if self.cur < 0 || self.e(self.cur).v_off < 0 {
            return self.process_append(ev);
        }
        let v_end = self.cur - self.e(self.cur).v_off;
        let s = self.e(v_end).seq;
        let info = vinfo(s);
        let v = info.v;

        if info.len > 1 && (v[0] == lu || v[0] == luh) && (v[1] == lo || v[1] == loh || v[1] == lor) {
            return self.process_hook_with_uo(ev);
        }

        let v_start = v_end - (info.len - 1);
        let cur_tone_pos = v_start + self.tone_position(s, v_end == self.cur);
        let tone = self.e(cur_tone_pos).tone;

        let mut new_vs = info.with_hook;
        let mut hook_removed = false;
        if new_vs == NIL {
            if info.hook_pos == -1 {
                return self.process_append(ev); // không đặt móc được
            }
            // đã có móc → bỏ móc
            let change_pos = v_start + info.hook_pos;
            let cur_ch = self.e(change_pos).sym;
            let new_ch = if cur_ch == lab { la } else if cur_ch == luh { lu } else { lo };
            if !self.opts.free_marking && change_pos != self.cur {
                return self.process_append(ev);
            }
            self.mark_change(change_pos);
            self.em(change_pos).sym = new_ch;
            new_vs = self.lookup_from_buffer(v_start, info.len);
            hook_removed = true;
        } else {
            let p = vinfo(new_vs);
            let (c1, c2) = self.c1_c2_of_current();
            if !is_valid_cvc(c1, new_vs, c2) {
                return self.process_append(ev);
            }
            let change_pos = v_start + p.hook_pos;
            if !self.opts.free_marking && change_pos != self.cur {
                return self.process_append(ev);
            }
            self.mark_change(change_pos);
            self.em(change_pos).sym = p.v[p.hook_pos as usize];
        }

        self.set_subs(v_start, new_vs);
        let new_tone_pos = v_start + self.tone_position(new_vs, v_end == self.cur);
        self.move_tone(cur_tone_pos, new_tone_pos, tone);

        if hook_removed {
            return self.undo_with_append(ev);
        }
        true
    }

    // s f r x j z
    fn process_tone(&mut self, ev: &mut KeyEvent) -> bool {
        if self.cur < 0 {
            return self.process_append(ev);
        }
        let w = *self.e(self.cur);
        if w.form == Form::C && (w.seq == cs::GI || w.seq == cs::GIN) {
            let p = if w.seq == cs::GI { self.cur } else { self.cur - 1 };
            if self.e(p).tone == 0 && ev.tone == 0 {
                return self.process_append(ev);
            }
            self.mark_change(p);
            if self.e(p).tone == ev.tone {
                self.em(p).tone = 0;
                return self.undo_with_append(ev);
            }
            self.em(p).tone = ev.tone;
            return true;
        }

        if w.v_off < 0 {
            return self.process_append(ev);
        }
        let v_end = self.cur - w.v_off;
        let s = self.e(v_end).seq;
        let info = vinfo(s);
        if self.opts.spell_check && !self.opts.free_marking && !info.complete {
            return self.process_append(ev);
        }
        if w.form == Form::Vc || w.form == Form::Cvc {
            let c = w.seq;
            if matches!(c, cs::C | cs::CH | cs::P | cs::T) && matches!(ev.tone, 2 | 3 | 4) {
                return self.process_append(ev); // c, ch, p, t không đi với huyền, hỏi, ngã
            }
        }
        let tone_pos = v_end - (info.len - 1) + self.tone_position(s, v_end == self.cur);
        if self.e(tone_pos).tone == 0 && ev.tone == 0 {
            return self.process_append(ev);
        }
        self.mark_change(tone_pos);
        if self.e(tone_pos).tone == ev.tone {
            self.em(tone_pos).tone = 0;
            return self.undo_with_append(ev);
        }
        self.em(tone_pos).tone = ev.tone;
        true
    }

    // dd → đ
    fn process_dd(&mut self, ev: &mut KeyEvent) -> bool {
        if self.cur < 0 {
            return self.process_append(ev);
        }
        // Cho phép dd cả trong chuỗi không phải tiếng Việt (hay dùng trong viết tắt),
        // miễn là chữ trước đó không phải nguyên âm.
        let w = *self.e(self.cur);
        if w.form == Form::NonVn
            && w.sym == ld
            && (self.cur == 0 || self.e(self.cur - 1).sym == NV || !is_vowel(self.e(self.cur - 1).sym))
        {
            self.single_mode = true;
            let pos = self.cur;
            self.mark_change(pos);
            let e = self.em(pos);
            e.seq = cs::DD;
            e.sym = ldd;
            e.form = Form::C;
            e.c1 = 0;
            e.c2 = -1;
            e.v_off = -1;
            return true;
        }

        if w.c1 < 0 {
            return self.process_append(ev);
        }
        let pos = self.cur - w.c1;
        if !self.opts.free_marking && pos != self.cur {
            return self.process_append(ev);
        }
        if self.e(pos).seq == cs::D {
            self.mark_change(pos);
            self.em(pos).seq = cs::DD;
            self.em(pos).sym = ldd;
            // Không kiểm tra chính tả từ bắt đầu bằng đ (hay dùng viết tắt).
            self.single_mode = true;
            return true;
        }
        if self.e(pos).seq == cs::DD {
            self.mark_change(pos);
            self.em(pos).seq = cs::D;
            self.em(pos).sym = ld;
            return self.undo_with_append(ev);
        }
        self.process_append(ev)
    }

    fn process_map_char(&mut self, ev: &mut KeyEvent) -> bool {
        let ret = self.process_append(ev);
        if self.cur >= 0 && !matches!(self.e(self.cur).form, Form::Empty | Form::NonVn) {
            return true;
        }
        if self.cur < 0 {
            return false;
        }

        // Không áp được: xem có phải gõ lặp để huỷ không (ww → w).
        self.cur -= 1;
        let mut undo = false;
        if self.cur >= 0 {
            let entry = *self.e(self.cur);
            if !matches!(entry.form, Form::Empty | Form::NonVn) {
                let prev_sym = if entry.caps { entry.sym - 1 } else { entry.sym };
                if prev_sym == ev.sym {
                    if entry.form != Form::C {
                        let v_end = self.cur - entry.v_off;
                        let s = self.e(v_end).seq;
                        let v_start = v_end - vinfo(s).len + 1;
                        let cur_tone_pos = v_start + self.tone_position(s, v_end == self.cur);
                        let tone = self.e(cur_tone_pos).tone;
                        self.mark_change(self.cur);
                        self.cur -= 1;
                        if tone != 0 && self.cur >= 0 && matches!(self.e(self.cur).form, Form::V | Form::Cv) {
                            let new_vs = self.e(self.cur).seq;
                            let new_tone_pos = v_start + self.tone_position(new_vs, true);
                            self.move_tone(cur_tone_pos, new_tone_pos, tone);
                        }
                    } else {
                        self.mark_change(self.cur);
                        self.cur -= 1;
                    }
                    undo = true;
                }
            }
        }
        let _ = ret;

        ev.ev = EvType::Normal;
        ev.ch = char_type(ev.key);
        ev.sym = iso_lexi(ev.key);
        let ret = self.process_append(ev);
        if undo {
            self.single_mode = false;
            self.reverted = true;
            return true;
        }
        ret
    }

    fn map_to_uh(&self, ev: &mut KeyEvent) {
        ev.ev = EvType::MapChar;
        ev.sym = if ev.key.is_ascii_uppercase() { luh - 1 } else { luh };
        ev.ch = Ch::Vn;
    }

    // w trong Telex: thử làm móc, không được thì thành chữ ư.
    fn process_telex_w(&mut self, ev: &mut KeyEvent) -> bool {
        if self.used_as_map_char {
            self.map_to_uh(ev);
            let ret = self.process_map_char(ev);
            if !ret {
                if self.cur >= 0 {
                    self.cur -= 1;
                }
                self.used_as_map_char = false;
                ev.ev = EvType::HookAll;
                return self.process_hook(ev);
            }
            return ret;
        }

        ev.ev = EvType::HookAll;
        self.used_as_map_char = false;
        let ret = self.process_hook(ev);
        if !ret {
            if self.cur >= 0 {
                self.cur -= 1;
            }
            self.map_to_uh(ev);
            self.used_as_map_char = true;
            return self.process_map_char(ev);
        }
        ret
    }

    fn process_append(&mut self, ev: &mut KeyEvent) -> bool {
        match ev.ch {
            Ch::Reset => {
                self.reset();
                false
            }
            Ch::WordBreak => {
                self.single_mode = false;
                self.process_word_end(ev)
            }
            Ch::NonVn => {
                self.cur += 1;
                let sym = to_lower(ev.sym);
                let e = self.em(self.cur);
                e.form = Form::NonVn;
                e.c1 = -1;
                e.c2 = -1;
                e.v_off = -1;
                e.key = ev.key;
                e.sym = sym;
                e.tone = 0;
                e.caps = sym != ev.sym;
                false
            }
            Ch::Vn => {
                if is_vowel(ev.sym) {
                    let v = no_tone(to_lower(ev.sym));
                    if self.cur >= 0 && self.e(self.cur).form == Form::C {
                        let c = self.e(self.cur).seq;
                        if (c == cs::Q && v == lu) || (c == cs::G && v == li) {
                            return self.append_consonant(ev); // u sau q, i sau g là phụ âm
                        }
                    }
                    return self.append_vowel(ev);
                }
                self.append_consonant(ev)
            }
        }
    }

    fn set_form(&mut self, i: i32, form: Form, c1: i32, v_off: i32, c2: i32) {
        let e = self.em(i);
        e.form = form;
        e.c1 = c1;
        e.v_off = v_off;
        e.c2 = c2;
    }

    fn append_vowel(&mut self, ev: &mut KeyEvent) -> bool {
        let mut auto_completed = false;
        self.cur += 1;
        let cur = self.cur;
        let lower = to_lower(ev.sym);
        let can = no_tone(lower);
        {
            let e = self.em(cur);
            e.sym = can;
            e.caps = lower != ev.sym;
            e.tone = ((lower - can) / 2) as i32;
            e.key = ev.key;
        }

        if cur == 0 {
            self.set_form(cur, Form::V, -1, 0, -1);
            self.em(cur).seq = lookup_vseq(can, NV, NV);
            if ev.key.is_ascii_alphabetic() {
                return false;
            }
            self.mark_change(cur);
            return true;
        }

        let prev = *self.e(cur - 1);
        match prev.form {
            Form::Empty => {
                self.set_form(cur, Form::V, -1, 0, -1);
                self.em(cur).seq = lookup_vseq(can, NV, NV);
            }
            Form::NonVn | Form::Cvc | Form::Vc => {
                self.set_form(cur, Form::NonVn, -1, -1, -1);
            }
            Form::V | Form::Cv => {
                let s = prev.seq;
                let info = vinfo(s);
                let prev_tone_pos = (cur - 1) - (info.len - 1) + self.tone_position(s, true);
                let mut tone = self.e(prev_tone_pos).tone;

                let mut new_vs = if (lower != can && tone != 0) || info.len == 3 {
                    NIL
                } else if info.len == 2 {
                    lookup_vseq(info.v[0], info.v[1], can)
                } else {
                    lookup_vseq(info.v[0], can, NV)
                };

                if new_vs != NIL && prev.form == Form::Cv {
                    let c = self.e(cur - 1 - prev.c1).seq;
                    if !is_valid_cv(c, new_vs) {
                        new_vs = NIL;
                    }
                }

                // MingKey: "ưo" có thêm i/u theo sau thì chắc chắn là "ươ":
                // nguwoi → người, huwou → hươu (chỉ cần gõ w một lần).
                if s == UHO && (new_vs == UHOI || new_vs == UHOU) {
                    self.mark_change(cur - 1);
                    self.em(cur - 1).sym = loh;
                    self.em(cur - 1).seq = UHOH;
                    new_vs = if new_vs == UHOI { UHOHI } else { UHOHU };
                    auto_completed = true;
                }

                if new_vs == NIL {
                    self.set_form(cur, Form::NonVn, -1, -1, -1);
                } else {
                    let c1 = if prev.form == Form::Cv { prev.c1 + 1 } else { -1 };
                    self.set_form(cur, prev.form, c1, 0, -1);
                    self.em(cur).seq = new_vs;
                    self.em(cur).tone = 0;

                    let new_tone = ((lower - can) / 2) as i32;
                    let base = (cur - 1) - info.len + 1;
                    if tone == 0 {
                        if new_tone != 0 {
                            let tone_pos = self.tone_position(new_vs, true) + base;
                            self.mark_change(tone_pos);
                            self.em(tone_pos).tone = new_tone;
                            return true;
                        }
                    } else {
                        let new_tone_pos = self.tone_position(new_vs, true) + base;
                        if new_tone_pos != prev_tone_pos {
                            self.mark_change(prev_tone_pos);
                            self.em(prev_tone_pos).tone = 0;
                            self.mark_change(new_tone_pos);
                            if new_tone != 0 {
                                tone = new_tone;
                            }
                            self.em(new_tone_pos).tone = tone;
                            return true;
                        }
                        if new_tone != 0 && new_tone != tone {
                            self.mark_change(prev_tone_pos);
                            self.em(prev_tone_pos).tone = new_tone;
                            return true;
                        }
                    }
                }
            }
            Form::C => {
                let new_vs = lookup_vseq(can, NV, NV);
                let c = prev.seq;
                if !is_valid_cv(c, new_vs) {
                    self.set_form(cur, Form::NonVn, -1, -1, -1);
                } else {
                    self.set_form(cur, Form::Cv, 1, 0, -1);
                    self.em(cur).seq = new_vs;
                    if c == cs::GI && prev.tone != 0 {
                        if self.e(cur).tone == 0 {
                            self.em(cur).tone = prev.tone;
                        }
                        self.mark_change(cur - 1);
                        self.em(cur - 1).tone = 0;
                        return true;
                    }
                }
            }
        }

        if !auto_completed && ev.key.is_ascii_alphabetic() {
            return false;
        }
        self.mark_change(cur);
        true
    }

    fn append_consonant(&mut self, ev: &mut KeyEvent) -> bool {
        let mut complex_event = false;
        self.cur += 1;
        let cur = self.cur;
        let lower = to_lower(ev.sym);
        {
            let e = self.em(cur);
            e.sym = lower;
            e.caps = lower != ev.sym;
            e.key = ev.key;
            e.tone = 0;
        }

        if cur == 0 {
            self.set_form(cur, Form::C, 0, -1, -1);
            self.em(cur).seq = lookup_cseq(lower, NV, NV);
            return false;
        }

        let prev = *self.e(cur - 1);
        match prev.form {
            Form::NonVn => {
                self.set_form(cur, Form::NonVn, -1, -1, -1);
                false
            }
            Form::Empty => {
                self.set_form(cur, Form::C, 0, -1, -1);
                self.em(cur).seq = lookup_cseq(lower, NV, NV);
                false
            }
            Form::V | Form::Cv => {
                let s = prev.seq;
                let new_vs = if s == UOH || s == UHO { UHOH } else { s };
                let c1 = if prev.c1 != -1 { self.e(cur - 1 - prev.c1).seq } else { NIL };
                let new_cs = lookup_cseq(lower, NV, NV);

                if is_valid_cvc(c1, new_vs, new_cs) {
                    // ưo / uơ + phụ âm cuối → ươ
                    if s == UHO {
                        self.mark_change(cur - 1);
                        self.em(cur - 1).sym = loh;
                        self.em(cur - 1).seq = UHOH;
                        complex_event = true;
                    } else if s == UOH {
                        self.mark_change(cur - 2);
                        self.em(cur - 2).sym = luh;
                        self.em(cur - 2).seq = vs::UH;
                        self.em(cur - 1).seq = UHOH;
                        complex_event = true;
                    }

                    if prev.form == Form::V {
                        self.set_form(cur, Form::Vc, -1, 1, 0);
                    } else {
                        self.set_form(cur, Form::Cvc, prev.c1 + 1, 1, 0);
                    }
                    self.em(cur).seq = new_cs;

                    // đổi vị trí dấu thanh nếu cần
                    let old_idx = (cur - 1) - (vinfo(s).len - 1) + self.tone_position(s, true);
                    let t = self.e(old_idx).tone;
                    if t != 0 {
                        let new_idx = (cur - 1) - (vinfo(new_vs).len - 1) + self.tone_position(new_vs, false);
                        if new_idx != old_idx {
                            self.move_tone(old_idx, new_idx, t);
                            return true;
                        }
                    }
                } else {
                    self.set_form(cur, Form::NonVn, -1, -1, -1);
                }
                complex_event
            }
            // Phụ âm trước không có trong tiếng Việt (vd. "z" đứng đầu: "zbc"): cả từ không phải tiếng Việt.
            Form::C | Form::Vc | Form::Cvc if prev.seq == NIL => {
                self.set_form(cur, Form::NonVn, -1, -1, -1);
                false
            }
            Form::C | Form::Vc | Form::Cvc => {
                let c = prev.seq;
                let info = &CSEQ[c as usize];
                let mut new_cs = match info.len {
                    3 => NIL,
                    2 => lookup_cseq(info.c[0], info.c[1], lower),
                    _ => lookup_cseq(info.c[0], lower, NV),
                };
                if new_cs != NIL && (prev.form == Form::Vc || prev.form == Form::Cvc) {
                    let c1 = if prev.c1 != -1 { self.e(cur - 1 - prev.c1).seq } else { NIL };
                    let v_idx = (cur - 1) - prev.v_off;
                    let s = self.e(v_idx).seq;
                    if !is_valid_cvc(c1, s, new_cs) {
                        new_cs = NIL;
                    }
                }
                if new_cs == NIL {
                    self.set_form(cur, Form::NonVn, -1, -1, -1);
                } else {
                    match prev.form {
                        Form::C => self.set_form(cur, Form::C, 0, -1, -1),
                        Form::Vc => self.set_form(cur, Form::Vc, -1, prev.v_off + 1, 0),
                        _ => self.set_form(cur, Form::Cvc, prev.c1 + 1, prev.v_off + 1, 0),
                    }
                    self.em(cur).seq = new_cs;
                }
                false
            }
        }
    }

    fn process_no_spell_check(&mut self, ev: &KeyEvent) -> bool {
        let cur = self.cur;
        let sym = self.e(cur).sym;
        if is_vowel(sym) {
            self.set_form(cur, Form::V, -1, 0, -1);
            self.em(cur).seq = lookup_vseq(sym, NV, NV);
        } else {
            self.set_form(cur, Form::C, 0, -1, -1);
            self.em(cur).seq = lookup_cseq(sym, NV, NV);
        }
        if ev.ev == EvType::Normal && self.e(cur).key.is_ascii_alphabetic() {
            return false;
        }
        self.mark_change(cur);
        true
    }

    fn sync_key_strokes(&mut self) {
        if self.key_cur >= 0 {
            self.key_cur -= 1;
        }
        if self.cur >= 0 && self.e(self.cur).form == Form::Empty {
            while self.key_cur >= 0 && self.keys[self.key_cur as usize].0.ch != Ch::WordBreak {
                self.key_cur -= 1;
            }
        }
    }

    /// Backspace. `None`: để phím đi qua. `Some((n, s))`: xoá n ký tự rồi gõ s.
    pub fn process_backspace(&mut self) -> Option<(usize, String)> {
        if self.cur < 0 {
            return None;
        }
        self.backs = 0;
        self.change_pos = self.cur + 1;
        self.mark_change(self.cur);
        let cur = self.cur;
        let simple = |f: Form| matches!(f, Form::C | Form::Cvc | Form::Vc);
        let done = |me: &mut Self| {
            me.cur -= 1;
            me.sync_key_strokes();
            if me.backs > 1 { Some((me.backs as usize, String::new())) } else { None }
        };

        if cur == 0
            || matches!(self.e(cur).form, Form::Empty | Form::NonVn | Form::C)
            || simple(self.e(cur - 1).form)
        {
            return done(self);
        }

        let v_end = cur - self.e(cur).v_off;
        let s = self.e(v_end).seq;
        let v_start = v_end - vinfo(s).len + 1;
        let new_vs = self.e(cur - 1).seq;
        let cur_tone_pos = v_start + self.tone_position(s, v_end == cur);
        let new_tone_pos = v_start + self.tone_position(new_vs, true);
        let tone = self.e(cur_tone_pos).tone;

        if tone == 0 || cur_tone_pos == new_tone_pos || (cur_tone_pos == cur && self.e(cur).tone != 0) {
            return done(self);
        }

        // Dấu thanh phải dời chỗ sau khi xoá.
        self.move_tone(cur_tone_pos, new_tone_pos, tone);
        self.cur -= 1;
        self.sync_key_strokes();
        self.write_output();
        Some((self.backs as usize, self.out.clone()))
    }

    fn restore_key_strokes(&mut self) -> bool {
        if !self.last_word_has_vn_mark() {
            return false;
        }
        self.backs = 0;
        self.change_pos = self.cur + 1;

        let mut key_start = self.key_cur;
        let mut converted = false;
        while key_start >= 0 && self.keys[key_start as usize].0.ch != Ch::WordBreak {
            if self.keys[key_start as usize].1 {
                converted = true;
            }
            key_start -= 1;
        }
        key_start += 1;
        if !converted {
            // không phím nào bị biến đổi thì không cần khôi phục
            return false;
        }

        while self.cur >= 0 && self.e(self.cur).form != Form::Empty {
            self.cur -= 1;
        }
        self.mark_change(self.cur + 1);

        self.key_restoring = true;
        self.out.clear();
        for i in key_start..=self.key_cur {
            let key = self.keys[i as usize].0.key;
            self.out.push(key);
            self.keys[i as usize].1 = false;
            let mut ev = key_symbol(key);
            self.process_append(&mut ev);
        }
        self.key_restoring = false;
        true
    }

    fn push_word_break(&mut self, ev: &KeyEvent) {
        self.cur += 1;
        let sym = to_lower(ev.sym);
        let e = self.em(self.cur);
        e.form = Form::Empty;
        e.c1 = -1;
        e.c2 = -1;
        e.v_off = -1;
        e.key = ev.key;
        e.sym = sym;
        e.caps = sym != ev.sym;
    }

    fn process_word_end(&mut self, ev: &mut KeyEvent) -> bool {
        if !self.opts.spell_check || self.single_mode || self.cur < 0 || self.key_restoring {
            self.push_word_break(ev);
            return false;
        }
        if self.opts.auto_restore && self.last_word_is_non_vn() && self.restore_key_strokes() {
            self.key_restored = true;
            self.output_written = true;
        }
        self.push_word_break(ev);
        if self.key_restored {
            self.out.push(ev.key);
            return true;
        }
        false
    }

    /// Từ vừa gõ có phải tiếng Việt hợp lệ không (để khôi phục phím).
    fn last_word_is_non_vn(&self) -> bool {
        if self.cur < 0 {
            return false;
        }
        let w = self.e(self.cur);
        match w.form {
            Form::NonVn => true,
            Form::Empty | Form::C => false,
            Form::V | Form::Cv => !vinfo(w.seq).complete,
            Form::Vc | Form::Cvc => {
                let v_idx = self.cur - w.v_off;
                let s = self.e(v_idx).seq;
                if !vinfo(s).complete {
                    return true;
                }
                let c = w.seq;
                let c1 = if w.c1 != -1 { self.e(self.cur - w.c1).seq } else { NIL };
                if !is_valid_cvc(c1, s, c) {
                    return true;
                }
                let tone_pos = (v_idx - vinfo(s).len + 1) + self.tone_position(s, false);
                let tone = self.e(tone_pos).tone;
                matches!(c, cs::C | cs::CH | cs::P | cs::T) && matches!(tone, 2 | 3 | 4)
            }
        }
    }

    /// Từ vừa gõ có dấu thanh hoặc dấu phụ không.
    fn last_word_has_vn_mark(&self) -> bool {
        let mut i = self.cur;
        while i >= 0 && self.e(i).form != Form::Empty {
            let w = self.e(i);
            if w.sym != NV {
                if is_vowel(w.sym) && w.tone != 0 {
                    return true;
                }
                if w.sym != root(w.sym) {
                    return true;
                }
            }
            i -= 1;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_consistent() {
        assert_eq!(LEXI_CHARS.chars().count(), LEXI_COUNT);
        for (i, v) in VSEQ.iter().enumerate() {
            assert_eq!(v.sub[(v.len - 1) as usize], i as Seq, "VSEQ[{i}]");
        }
        assert_eq!(lexi_char(luh), 'ư');
        assert_eq!(lexi_char(ldd - 1), 'Đ');
        assert_eq!(lexi_char(az(b'z')), 'z');
        assert_eq!(lookup_cseq(az(b'n'), az(b'g'), az(b'h')), cs::NGH);
    }
}
