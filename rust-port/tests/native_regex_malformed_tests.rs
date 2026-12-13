//! Searches of a UTF-8 document that holds malformed bytes, through the C entry points.
use super::*;

unsafe extern "C" fn byte(context: *mut c_void, position: isize) -> u8 {
    let text = unsafe { &*context.cast::<Vec<u8>>() };
    usize::try_from(position)
        .ok()
        .and_then(|position| text.get(position).copied())
        .unwrap_or(0)
}
/// Like Scintilla, a malformed byte is a character of its own.
fn next(text: &[u8], position: usize) -> usize {
    (2..=4)
        .filter_map(|length| text.get(position..position + length))
        .find(|bytes| std::str::from_utf8(bytes).is_ok_and(|text| text.chars().count() == 1))
        .map_or(position + 1, |bytes| position + bytes.len())
}
unsafe extern "C" fn query(context: *mut c_void, operation: u32, position: isize) -> isize {
    let text = unsafe { &*context.cast::<Vec<u8>>() };
    match operation {
        0 => next(text, position as usize) as isize,
        1 => {
            let position = position as usize;
            let around = (position.saturating_sub(3)..position)
                .map(|start| next(text, start))
                .find(|end| *end > position);
            around.unwrap_or(position) as isize
        }
        2 => text.len() as isize,
        3 => 65001,
        _ => 0,
    }
}
unsafe extern "C" fn copy(context: *mut c_void, start: isize, out: *mut u8, length: usize) {
    let text = unsafe { &*context.cast::<Vec<u8>>() };
    unsafe { ptr::copy_nonoverlapping(text[start as usize..].as_ptr(), out, length) };
}
/// The start and length of the match, or the negative status.
type Found = Result<(isize, isize), isize>;
struct Searcher(*mut c_void);
impl Searcher {
    fn new() -> Self {
        Self(notex_regex_new())
    }
    fn find(&self, text: &[u8], start: usize, end: usize, pattern: &str) -> Found {
        let mut text = text.to_vec();
        let pattern = CString::new(pattern).unwrap();
        let mut length = -100;
        let found = unsafe {
            notex_regex_find(
                self.0,
                (&raw mut text).cast(),
                start as isize,
                end as isize,
                pattern.as_ptr(),
                true,
                0x2000_0000,
                &mut length,
                byte,
                query,
                copy,
            )
        };
        if found < 0 { Err(found) } else { Ok((found, length)) }
    }
    fn all(&self, text: &[u8], pattern: &str) -> Found {
        self.find(text, 0, text.len(), pattern)
    }
}
impl Drop for Searcher {
    fn drop(&mut self) {
        unsafe { notex_regex_drop(self.0) }
    }
}

#[test]
fn greedy_repeat_backtracks_over_malformed_bytes() {
    let cases: &[(&[u8], &str, Found)] = &[
        // A stray trail byte at the end, in the middle and at the start.
        (b"a\xA9", ".*z", Err(-1)),
        (b"a\xA9z\xA9", ".*z", Ok((0, 3))),
        (b"\xA9az", ".*z", Ok((0, 3))),
        (b"\xA9", ".*z", Err(-1)),
        (b"a\xA9\xA9\xA9\xA9\xA9", ".*z", Err(-1)),
        // A truncated lead byte.
        (b"a\xE2\x82", ".*z", Err(-1)),
        (b"a\xE2z\xE2", ".*z", Ok((0, 3))),
        (b"\xF0\x9F\x98zb", ".*z", Ok((0, 4))),
        // Overlong, surrogate, beyond U+10FFFF and never valid bytes.
        (b"z\xC0\x80\xE0\x80\x80", ".*z", Ok((0, 1))),
        (b"z\xED\xA0\x80\xED\xB0\x80", ".*z", Ok((0, 1))),
        (b"z\xF4\x90\x80\x80\xF8\x88\x80\x80\x80", ".*z", Ok((0, 1))),
        (b"z\xFF\xFE\xBF\xBE", ".*z", Ok((0, 1))),
        // Valid text around it keeps its character and surrogate halves.
        ("z\u{1F600}\u{AC00}a".as_bytes(), ".*z", Ok((0, 1))),
        (b"z\xF0\x9F\x98\x80\x80\x80\xF0\x9F\x98\x80", ".*z", Ok((0, 1))),
        // The repeat gives back one step, which is the three bytes A9 A9 A9, not all.
        (b"a\xA9\xA9\xA9\xA9\xA9\xA9", "(?<=a).+(?=.)", Ok((1, 3))),
        (b"a\xA9\xA9\xA9\xA9\xA9\xA9", "a.{1,9}(?=.)", Ok((0, 4))),
        // The line starts at the malformed byte.
        (b"\n\x80a", "^a", Err(-1)),
    ];
    for (text, pattern, expected) in cases {
        assert_eq!(Searcher::new().all(text, pattern), *expected, "{pattern} in {text:x?}");
    }
}

/// Alternatives save the position they started from, so they say where the repeat that they
/// spell out has to return to. No text here is longer than the five characters.
#[test]
fn greedy_repeat_returns_only_to_visited_positions() {
    const BYTES: [u8; 10] = [b'a', b'z', b'\n', 0x80, 0xA9, 0xC3, 0xE2, 0xED, 0xF0, 0xFF];
    let pairs = [
        (".*z", "(?:.....|....|...|..|.|)z"),
        (".+(?=.)", "(?:.....|....|...|..|.)(?=.)"),
        ("[^z]*[^a]", "(?:[^z]{5}|[^z]{4}|[^z]{3}|[^z]{2}|[^z]|)[^a]"),
        (".{1,3}a", "(?:...|..|.)a"),
        (".*\\xA9", "(?:.....|....|...|..|.|)\\xA9"),
    ]
    .map(|(fast, saved)| ((fast, Searcher::new()), (saved, Searcher::new())));
    for length in 0..=5_u32 {
        for number in 0..BYTES.len().pow(length) {
            let text: Vec<u8> = (0..length)
                .map(|at| BYTES[number / BYTES.len().pow(at) % BYTES.len()])
                .collect();
            for ((fast, first), (saved, second)) in &pairs {
                assert_eq!(first.all(&text, fast), second.all(&text, saved), "{fast} in {text:x?}");
            }
        }
    }
}

/// A match can neither end before it starts nor leave the searched range, and no search
/// may panic: a panic cannot leave these entry points.
#[test]
fn malformed_text_gives_ordered_matches_inside_the_range() {
    const BYTES: [u8; 7] = [b'a', b'\n', 0x80, 0xA9, 0xE2, 0xF0, 0xFF];
    let searches = [
        "\\b", "\\B", "(\\B)\\1", "(.\\B)\\1", "(.*)\\1", "(?<=.)a", "(?<!a).", "^.", ".$", "\\<", "\\>",
        "\\X+", ".*\\K.", "(?<x>.(?&x)?.)", "(?:.\\B)*a", ".*?\\B.", "(?>.*).|a", "\\R", "[^a]*\\B.",
    ]
    .map(|pattern| (pattern, Searcher::new()));
    for length in 0..=4_u32 {
        for number in 0..BYTES.len().pow(length) {
            let text: Vec<u8> = (0..length)
                .map(|at| BYTES[number / BYTES.len().pow(at) % BYTES.len()])
                .collect();
            for (pattern, searcher) in &searches {
                for (start, end) in (0..=text.len()).flat_map(|start| [(start, text.len()), (text.len(), start)]) {
                    match searcher.find(&text, start, end, pattern) {
                        Ok((at, length)) => assert!(
                            at >= start.min(end) as isize && length >= 0 && at + length <= text.len() as isize,
                            "{pattern} in {text:x?} from {start} to {end}: {at}, {length}"
                        ),
                        Err(status) => assert_eq!(status, -1, "{pattern} in {text:x?} from {start} to {end}"),
                    }
                }
            }
        }
    }
}

#[test]
fn number_of_a_recursion_that_is_too_large_is_an_error() {
    let pattern = format!("a(?{}0)", usize::MAX);
    assert_eq!(Searcher::new().all(b"a", &pattern), Err(-2));
}

#[test]
fn panic_of_the_engine_is_a_failed_search() {
    let searcher = Searcher::new();
    let regex = Regex::new(&[u16::from(b'a')], true, true, false).unwrap();
    let controller = unsafe { &mut *searcher.0.cast::<Controller>() };
    controller.caches[1] = Cache {
        pattern: b"a".to_vec(),
        case: true,
        dot: false,
        regex: Some(regex.broken()),
        captures: None,
    };
    assert_eq!(searcher.all(b"a", "a"), Err(-3));
    assert_eq!(unsafe { CStr::from_ptr(notex_regex_error(searcher.0)) }, c"Internal");
    assert_eq!(searcher.all(b"a", "(a)"), Ok((0, 1)));
}
