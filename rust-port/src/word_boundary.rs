//! Default UTF-8 whole-word boundaries used by Scintilla literal search.
//! Unicode classes are derived from the vendored CharacterCategoryMap.cxx.
//! Copyright 2013 by Neil Hodgson. See scintilla/License.txt.

use std::ops::Range;

use crate::{literal_search, scintilla_byte_classes, scintilla_character, unicode_search};

#[derive(Clone, Copy, PartialEq)]
enum Class {
    Space,
    Newline,
    Word,
    Punctuation,
}

/// Search forward for a case-sensitive whole-word match. When replacing from
/// left to right, preceding is the already-built output up to start.
pub fn find_exact(
    pattern: &literal_search::Pattern,
    text: &[u8],
    start: usize,
    preceding: Option<&[u8]>,
) -> Option<Range<usize>> {
    let preceding = preceding.map(|bytes| before(bytes, bytes.len()));
    pattern.find_where(
        text,
        unicode_search::normalize_start(text, start),
        |range| {
            unicode_search::normalize_start(text, range.start) == range.start
                && matches(text, range, start, preceding)
        },
    )
}

/// Search forward for a case-folded whole-word match in the original bytes.
pub fn find_folded(
    pattern: &unicode_search::Pattern,
    text: &[u8],
    start: usize,
    preceding: Option<&[u8]>,
) -> Option<Range<usize>> {
    let preceding = preceding.map(|bytes| before(bytes, bytes.len()));
    pattern.find_where(text, start, |range| matches(text, range, start, preceding))
}

fn matches(text: &[u8], range: &Range<usize>, start: usize, preceding: Option<Class>) -> bool {
    let left = if range.start == start
        && let Some(preceding) = preceding
    {
        preceding
    } else {
        before(text, range.start)
    };
    edge(after(text, range.start), left) && edge(before(text, range.end), after(text, range.end))
}

fn edge(inside: Class, outside: Class) -> bool {
    matches!(inside, Class::Word | Class::Punctuation) && inside != outside
}

fn after(text: &[u8], position: usize) -> Class {
    let Some(&byte) = text.get(position) else {
        return Class::Space;
    };
    if byte.is_ascii() {
        ascii_class(byte)
    } else {
        // CharacterAfter reports malformed bytes and noncharacters as U+FFFD.
        unicode_search::non_ascii_scalar(&text[position..]).map_or(Class::Punctuation, scalar_class)
    }
}

fn before(text: &[u8], position: usize) -> Class {
    let Some(previous) = position.checked_sub(1) else {
        return Class::Space;
    };
    let byte = text[previous];
    if byte.is_ascii() {
        ascii_class(byte)
    } else {
        unicode_search::scalar_containing_trail(text, previous)
            .map_or(Class::Punctuation, |(scalar, _)| scalar_class(scalar))
    }
}

fn ascii_class(byte: u8) -> Class {
    class_from_scintilla(scintilla_byte_classes::default_byte_class(byte, true))
}

fn scalar_class(scalar: char) -> Class {
    let category = scintilla_character::categorise(scalar as i32);
    class_from_scintilla(scintilla_character::WORD_CLASSES[usize::from(category)])
}

fn class_from_scintilla(class: u8) -> Class {
    match class {
        0 => Class::Space,
        1 => Class::Newline,
        2 => Class::Word,
        _ => Class::Punctuation,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unicode_search::tests as native;
    use windows_sys::Win32::Foundation::HWND;

    // Scintilla.h
    const SCI_GETTEXT: u32 = 2182;
    const SCI_REPLACETARGET: u32 = 2194;
    const SCI_ISRANGEWORD: u32 = 2691;
    const SCFIND_WHOLEWORD: usize = 2;
    const SCFIND_MATCHCASE: usize = 4;

    #[test]
    fn rejects_a_non_word_candidate_without_skipping_an_overlap() {
        let pattern = literal_search::Pattern::new(b"a-a");
        assert_eq!(find_exact(&pattern, b"_a-a-a", 0, None), Some(3..6));
        let pattern = unicode_search::Pattern::new(b"ss-ss");
        assert_eq!(
            find_folded(&pattern, "_ß-ß-ß".as_bytes(), 0, None),
            Some(4..9)
        );
    }

    fn compare(window: HWND, text: &[u8], needles: &[&[u8]]) {
        native::set_text(window, text);
        for &needle in needles {
            let exact = literal_search::Pattern::new(needle);
            let folded = unicode_search::Pattern::new(needle);
            for case_sensitive in [false, true] {
                native::set_flags(
                    window,
                    SCFIND_WHOLEWORD | if case_sensitive { SCFIND_MATCHCASE } else { 0 },
                );
                for start in 0..=text.len() {
                    let result = if case_sensitive {
                        find_exact(&exact, text, start, None)
                    } else {
                        find_folded(&folded, text, start, None)
                    };
                    assert_eq!(
                        result,
                        native::native_find(window, text.len(), needle, start),
                        "case-sensitive={case_sensitive} needle={needle:?} start={start} text={text:?}",
                    );
                }
            }
        }
    }

    fn compare_category_edges(window: HWND) {
        let mut text = [0; 6];
        let mut input = [0; 4];
        // Check both sides of every category transition. Adjacent
        // word, punctuation, and space identify all whole-word edge classes.
        for scalar in scintilla_character::CATEGORY_RANGES
            .iter()
            .flat_map(|&entry| [(entry >> 5).saturating_sub(1), entry >> 5])
            .filter_map(char::from_u32)
        {
            let bytes = scalar.encode_utf8(&mut input).as_bytes();
            let end = bytes.len() + 1;
            text[1..end].copy_from_slice(bytes);
            for adjacent in *b"a. " {
                text[0] = adjacent;
                text[end] = adjacent;
                let text = &text[..=end];
                native::set_text(window, text);
                assert_eq!(
                    matches(text, &(1..end), 0, None),
                    native::send(window, SCI_ISRANGEWORD, 1, end as isize) != 0,
                    "U+{:04X} adjacent to {adjacent}",
                    scalar as u32,
                );
            }
        }
    }

    #[test]
    fn whole_word_literals_match_native_scintilla() {
        native::with_native_window(|window| {
            compare_category_edges(window);
            let text = "cat_cat 21cat cat21 Cat CAT cat\r\nword한 한word 한국어 \
                e\u{301} e é ١cat cat² Ⅷx ǅǆ Straße STRASSE ßs ß s \u{200d} \
                👩‍💻😀! 😀 🙂️ 👩 \u{203f}cat cat\u{203f} \
                \u{a0}cat\u{2028}cat\u{2029}\u{80}cat\u{e000}cat \
                \u{fdd0}x\u{fffe} \u{1ffff}\0x _a-a-a _ß-ß-ß !!..";
            let needles = [
                "cat",
                "_cat",
                "21",
                "²",
                "١",
                "Ⅷ",
                "word",
                "한",
                "한국어",
                "e",
                "e\u{301}",
                "\u{301}",
                "é",
                "ß",
                "s",
                "ss",
                "strasse",
                "👩",
                "😀",
                "👩‍💻",
                "🙂️",
                "!",
                "!!..",
                "\u{203f}",
                "\u{a0}",
                "\u{2028}",
                "\u{80}",
                "\u{e000}",
                "\u{fdd0}",
                "\u{fffe}",
                "\u{1ffff}",
                "a-a",
                "ss-ss",
                "\0",
                "x",
            ]
            .map(str::as_bytes);
            compare(window, text.as_bytes(), &needles);

            let malformed = b"a\x80x \xffx a\xc3\x9fx \xf4\x9f\xbf\xbe!\x80 \
                \xef\xb7\x90x \xed\xa0\x80 \xe2\x82X a\xc0\xaf";
            compare(
                window,
                malformed,
                &[
                    b"x",
                    b"\xff",
                    b"\x80",
                    b"\x9f",
                    b"\xc3",
                    b"\xe2\x82",
                    b"\xef\xb7\x90",
                    b"\xbf",
                ],
            );
        });
    }

    #[test]
    fn replacement_uses_the_current_left_boundary() {
        native::with_native_window(|window| {
            for (source, query, replacement, sensitive, expected, count) in [
                ("a-a-", "a-", "x", true, "xa-", 1),
                ("a-a-", "a-", "!", true, "!!", 2),
                ("a-a-", "a-", "", true, "", 2),
                ("Straße-STRASSE-", "strasse-", "x", false, "xSTRASSE-", 1),
            ] {
                let text = source.as_bytes();
                let needle = query.as_bytes();
                let replacement = replacement.as_bytes();
                let exact = literal_search::Pattern::new(needle);
                let folded = unicode_search::Pattern::new(needle);
                let mut output = Vec::new();
                let mut cursor = 0;
                let mut replacements = 0;
                loop {
                    let preceding = Some(output.as_slice());
                    let found = if sensitive {
                        find_exact(&exact, text, cursor, preceding)
                    } else {
                        find_folded(&folded, text, cursor, preceding)
                    };
                    let Some(found) = found else { break };
                    output.extend_from_slice(&text[cursor..found.start]);
                    output.extend_from_slice(replacement);
                    cursor = found.end;
                    replacements += 1;
                }
                output.extend_from_slice(&text[cursor..]);
                assert_eq!(output, expected.as_bytes());
                assert_eq!(replacements, count);

                native::set_text(window, text);
                native::set_flags(
                    window,
                    SCFIND_WHOLEWORD | if sensitive { SCFIND_MATCHCASE } else { 0 },
                );
                let mut length = text.len();
                let mut cursor = 0;
                let mut replacements = 0;
                while let Some(found) = native::native_find(window, length, needle, cursor) {
                    assert_eq!(
                        native::send(
                            window,
                            SCI_REPLACETARGET,
                            replacement.len(),
                            replacement.as_ptr() as isize
                        ),
                        replacement.len() as isize,
                    );
                    length = length - found.len() + replacement.len();
                    cursor = found.start + replacement.len();
                    replacements += 1;
                }
                let mut current = vec![0; length + 1];
                native::send(
                    window,
                    SCI_GETTEXT,
                    current.len(),
                    current.as_mut_ptr() as isize,
                );
                assert_eq!(&current[..length], output);
                assert_eq!(replacements, count);
            }
        });
    }
}
