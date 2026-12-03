//! Julia identifier and operator character sets from LexJulia.cxx.
//! See ../../lexilla/License.txt.

use super::support;

pub fn unicode_start(ch: i32) -> bool {
    let cat = support::category(ch);
    cat == 0
        || cat == 1
        || cat == 2
        || cat == 3
        || cat == 4
        || cat == 9
        || cat == 19
        || (cat == 21
            && !(0x2190..=0x21FF).contains(&ch)
            && ch != 0xfffc
            && ch != 0xfffd
            && ch != 0x233f
            && ch != 0x00a6)
        || ((0x2140..=0x2a1c).contains(&ch)
            && ((0x2140..=0x2144).contains(&ch)
                || ch == 0x223f
                || ch == 0x22be
                || ch == 0x22bf
                || ch == 0x22a4
                || ch == 0x22a5
                || ((0x2200..=0x2233).contains(&ch)
                    && (ch == 0x2202
                        || ch == 0x2205
                        || ch == 0x2206
                        || ch == 0x2207
                        || ch == 0x220e
                        || ch == 0x220f
                        || ch == 0x2200
                        || ch == 0x2203
                        || ch == 0x2204
                        || ch == 0x2210
                        || ch == 0x2211
                        || ch == 0x221e
                        || ch == 0x221f
                        || ch >= 0x222b))
                || (0x22c0..=0x22c3).contains(&ch)
                || (0x25F8..=0x25ff).contains(&ch)
                || (ch >= 0x266f
                    && (ch == 0x266f
                        || ch == 0x27d8
                        || ch == 0x27d9
                        || (0x27c0..=0x27c1).contains(&ch)
                        || (0x29b0..=0x29b4).contains(&ch)
                        || (0x2a00..=0x2a06).contains(&ch)
                        || (0x2a09..=0x2a16).contains(&ch)
                        || ch == 0x2a1b
                        || ch == 0x2a1c))))
        || (ch >= 0x1d6c1
            && (ch == 0x1d6c1
                || ch == 0x1d6db
                || ch == 0x1d6fb
                || ch == 0x1d715
                || ch == 0x1d735
                || ch == 0x1d74f
                || ch == 0x1d76f
                || ch == 0x1d789
                || ch == 0x1d7a9
                || ch == 0x1d7c3))
        || (0x207a..=0x207e).contains(&ch)
        || (0x208a..=0x208e).contains(&ch)
        || (0x2220..=0x2222).contains(&ch)
        || (0x299b..=0x29af).contains(&ch)
        || ch == 0x2118
        || ch == 0x212E
        || (0x309B..=0x309C).contains(&ch)
        || (0x1D7CE..=0x1D7E1).contains(&ch)
}

const SUFFIXES: &[i32] = &[
    0x00b2, 0x00b3, 0x00b9, 0x02b0, 0x02b2, 0x02b3, 0x02b7, 0x02b8, 0x02e1, 0x02e2, 0x02e3, 0x1d2c,
    0x1d2e, 0x1d30, 0x1d31, 0x1d33, 0x1d34, 0x1d35, 0x1d36, 0x1d37, 0x1d38, 0x1d39, 0x1d3a, 0x1d3c,
    0x1d3e, 0x1d3f, 0x1d40, 0x1d41, 0x1d42, 0x1d43, 0x1d47, 0x1d48, 0x1d49, 0x1d4d, 0x1d4f, 0x1d50,
    0x1d52, 0x1d56, 0x1d57, 0x1d58, 0x1d5b, 0x1d5d, 0x1d5e, 0x1d5f, 0x1d60, 0x1d61, 0x1d62, 0x1d63,
    0x1d64, 0x1d65, 0x1d66, 0x1d67, 0x1d68, 0x1d69, 0x1d6a, 0x1d9c, 0x1da0, 0x1da5, 0x1da6, 0x1dab,
    0x1db0, 0x1db8, 0x1dbb, 0x1dbf, 0x2032, 0x2033, 0x2034, 0x2035, 0x2036, 0x2037, 0x2057, 0x2070,
    0x2071, 0x2074, 0x2075, 0x2076, 0x2077, 0x2078, 0x2079, 0x207a, 0x207b, 0x207c, 0x207d, 0x207e,
    0x207f, 0x2080, 0x2081, 0x2082, 0x2083, 0x2084, 0x2085, 0x2086, 0x2087, 0x2088, 0x2089, 0x208a,
    0x208b, 0x208c, 0x208d, 0x208e, 0x2090, 0x2091, 0x2092, 0x2093, 0x2095, 0x2096, 0x2097, 0x2098,
    0x2099, 0x209a, 0x209b, 0x209c, 0x2c7c, 0x2c7d, 0xa71b, 0xa71c, 0xa71d,
];

pub fn identifier_start(ch: i32) -> bool {
    if (0..128).contains(&ch) {
        (ch as u8).is_ascii_alphabetic() || ch == 95
    } else {
        (0xA1..=0x10ffff).contains(&ch) && unicode_start(ch)
    }
}
pub fn identifier(ch: i32) -> bool {
    if (0..128).contains(&ch) {
        (ch as u8).is_ascii_alphanumeric() || matches!(ch, 95 | 33)
    } else if !(0xA1..=0x10ffff).contains(&ch) {
        false
    } else {
        unicode_start(ch)
            || matches!(support::category(ch), 5 | 6 | 8 | 11 | 20 | 7 | 10)
            || (0x2032..=0x2037).contains(&ch)
            || ch == 0x2057
    }
}
fn suffix(ch: i32) -> bool {
    (0xA1..=0x10ffff).contains(&ch)
        && (matches!(support::category(ch), 5..=7) || SUFFIXES.contains(&ch))
}
fn never_identifier(ch: i32) -> bool {
    let cat = support::category(ch);
    (22..=27).contains(&cat)
        || (ch < 0xff && (12..=17).contains(&cat))
        || ch == 96
        || (0x27e6..=0x27ef).contains(&ch)
        || (0x3008..=0x3011).contains(&ch)
        || (0x3014..=0x301b).contains(&ch)
        || matches!(ch, 0xff08 | 0xff09 | 0xff3b | 0xff3d)
}
pub fn operator_start(ch: i32) -> bool {
    if (0..128).contains(&ch) {
        b"%^&*-+=|<>/~\\!?:;,.".contains(&(ch as u8))
    } else if unicode_start(ch) {
        false
    } else {
        matches!(
            ch,
            0x00ac | 0x221a | 0x221b | 0x221c | 0x22c6 | 0x00b1 | 0x2213
        ) || !never_identifier(ch)
    }
}
pub fn operator(ch: i32) -> bool {
    operator_start(ch) || (!(0..128).contains(&ch) && suffix(ch))
}
