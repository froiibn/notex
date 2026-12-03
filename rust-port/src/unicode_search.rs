//! Forward, case-insensitive UTF-8 literal matching with Scintilla's folding.
//! Case conversion data is generated from the vendored CaseConvert.cxx.
//! Copyright 2013 by Neil Hodgson. See scintilla/License.txt.

use std::ops::Range;

use crate::{
    scintilla_case::{FOLD, find as case_conversion},
    scintilla_unicode::{INVALID, WIDTH_MASK, classify, decode},
};

const INLINE_BOUNDARIES: usize = 64;
const INSIDE_CHARACTER: usize = usize::MAX;

pub struct Pattern {
    bytes: Vec<u8>,
    prefix: Vec<usize>,
}

impl Pattern {
    pub fn new(bytes: &[u8]) -> Self {
        assert!(!bytes.is_empty());
        let mut folded = Vec::with_capacity(bytes.len());
        let mut rest = bytes;
        let mut ascii = [0];
        while !rest.is_empty() {
            let unit = Unit::first(rest);
            folded.extend_from_slice(unit.fold(&mut ascii));
            rest = &rest[unit.bytes.len()..];
        }

        let mut prefix = vec![0; folded.len()];
        let mut matched = 0;
        for index in 1..folded.len() {
            matched = advance(&folded, &prefix, matched, folded[index]);
            prefix[index] = matched;
        }
        Self {
            bytes: folded,
            prefix,
        }
    }

    /// Search forward to the end and return a range in the original bytes.
    pub fn find(&self, text: &[u8], start: usize) -> Option<Range<usize>> {
        self.find_where(text, start, |_| true)
    }

    pub(crate) fn find_where(
        &self,
        text: &[u8],
        start: usize,
        mut accept: impl FnMut(&Range<usize>) -> bool,
    ) -> Option<Range<usize>> {
        if start >= text.len() {
            return None;
        }
        let mut position = normalize_start(text, start);
        let length = self.bytes.len();
        let mut inline = [0; INLINE_BOUNDARIES];
        let mut allocated;
        let boundaries = if length <= inline.len() {
            &mut inline[..length]
        } else {
            allocated = vec![0; length];
            &mut allocated
        };
        let mut next_boundary = 0;
        let mut matched = 0;
        let mut ascii = [0];
        while position < text.len() {
            let unit = Unit::first(&text[position..]);
            let end = position + unit.bytes.len();
            let folded = unit.fold(&mut ascii);
            for (index, &byte) in folded.iter().enumerate() {
                boundaries[next_boundary] = if index == 0 {
                    position
                } else {
                    INSIDE_CHARACTER
                };
                next_boundary += 1;
                if next_boundary == length {
                    next_boundary = 0;
                }
                matched = advance(&self.bytes, &self.prefix, matched, byte);
                if matched == length {
                    // A fold expansion can cover more than one character in the
                    // pattern, but a match cannot cut through a document unit.
                    let first = boundaries[next_boundary];
                    if first != INSIDE_CHARACTER
                        && index + 1 == folded.len()
                        && accept(&(first..end))
                    {
                        return Some(first..end);
                    }
                    matched = self.prefix[matched - 1];
                }
            }
            position = end;
        }
        None
    }
}

fn advance(bytes: &[u8], prefix: &[usize], mut matched: usize, byte: u8) -> usize {
    while matched > 0 && bytes[matched] != byte {
        matched = prefix[matched - 1];
    }
    matched + usize::from(bytes[matched] == byte)
}

struct Unit<'a> {
    bytes: &'a [u8],
    scalar: Option<char>,
}

impl<'a> Unit<'a> {
    fn first(text: &'a [u8]) -> Self {
        let classification = classify(text);
        let width = (classification & WIDTH_MASK) as usize;
        let bytes = &text[..width];
        let scalar = if width > 1 && classification & INVALID == 0 {
            char::from_u32(decode(bytes))
        } else {
            None
        };
        Self { bytes, scalar }
    }

    fn fold<'b>(&'b self, ascii: &'b mut [u8; 1]) -> &'b [u8] {
        if self.bytes[0].is_ascii() {
            ascii[0] = self.bytes[0].to_ascii_lowercase();
            ascii
        } else if let Some(scalar) = self.scalar
            && let Some(converted) = case_conversion(FOLD, scalar as u32)
        {
            converted.to_bytes()
        } else {
            self.bytes
        }
    }
}

pub(crate) fn normalize_start(text: &[u8], start: usize) -> usize {
    scalar_containing_trail(text, start).map_or(start, |(_, end)| end)
}

pub(crate) fn non_ascii_scalar(text: &[u8]) -> Option<char> {
    text.first()?;
    Unit::first(text).scalar
}

pub(crate) fn scalar_containing_trail(text: &[u8], position: usize) -> Option<(char, usize)> {
    if !trail(*text.get(position)?) {
        return None;
    }
    for lead in (position.saturating_sub(3)..position).rev() {
        if !trail(text[lead]) {
            let unit = Unit::first(&text[lead..]);
            let end = lead + unit.bytes.len();
            return unit
                .scalar
                .filter(|_| position < end)
                .map(|scalar| (scalar, end));
        }
    }
    None
}

fn trail(byte: u8) -> bool {
    (0x80..=0xbf).contains(&byte)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::editor::Editor;
    use std::ptr::{null, null_mut};
    use std::sync::{Mutex, Once};
    use windows_sys::{
        Win32::{
            Foundation::HWND,
            System::LibraryLoader::GetModuleHandleW,
            UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, SendMessageW, WS_POPUP},
        },
        core::w,
    };

    // Scintilla.h
    const SCI_ADDTEXT: u32 = 2001;
    const SCI_CLEARALL: u32 = 2004;
    const SCI_GETTARGETEND: u32 = 2193;
    const SCI_SEARCHINTARGET: u32 = 2197;
    const SCI_SETSEARCHFLAGS: u32 = 2198;
    const SCI_SETTARGETRANGE: u32 = 2686;

    static REGISTER: Once = Once::new();
    static NATIVE_TEST: Mutex<()> = Mutex::new(());

    struct TestWindow(HWND);

    impl Drop for TestWindow {
        fn drop(&mut self) {
            unsafe { DestroyWindow(self.0) };
        }
    }

    pub(crate) fn send(window: HWND, message: u32, first: usize, second: isize) -> isize {
        unsafe { SendMessageW(window, message, first, second) }
    }

    pub(crate) fn set_text(window: HWND, text: &[u8]) {
        send(window, SCI_CLEARALL, 0, 0);
        send(window, SCI_ADDTEXT, text.len(), text.as_ptr() as isize);
    }

    pub(crate) fn set_flags(window: HWND, flags: usize) {
        send(window, SCI_SETSEARCHFLAGS, flags, 0);
    }

    pub(crate) fn native_find(
        window: HWND,
        length: usize,
        needle: &[u8],
        start: usize,
    ) -> Option<Range<usize>> {
        send(window, SCI_SETTARGETRANGE, start, length as isize);
        let first = send(
            window,
            SCI_SEARCHINTARGET,
            needle.len(),
            needle.as_ptr() as isize,
        );
        (first >= 0).then(|| first as usize..send(window, SCI_GETTARGETEND, 0, 0) as usize)
    }

    fn compare(window: HWND, text: &[u8], needle: &[u8]) {
        let pattern = Pattern::new(needle);
        for start in 0..=text.len() {
            assert_eq!(
                pattern.find(text, start),
                native_find(window, text.len(), needle, start),
                "needle {needle:?} at {start} in {text:?}",
            );
        }
    }

    #[test]
    fn folded_matches_require_complete_document_characters() {
        let input = "ßs ﬃfi Ᏸꮀ";
        assert_eq!(Pattern::new(b"s").find(input.as_bytes(), 0), Some(2..3));
        assert_eq!(Pattern::new(b"ss").find(input.as_bytes(), 0), Some(0..2));
        assert_eq!(Pattern::new(b"fi").find(input.as_bytes(), 0), Some(7..9));
        assert_eq!(Pattern::new("ß".as_bytes()).find(b"SS", 0), Some(0..2));

        let mut query = vec![b'A'; INLINE_BOUNDARIES + 7];
        query.extend_from_slice(b"SS");
        let mut text = vec![b'a'; query.len() + 50];
        text.extend_from_slice("ß".as_bytes());
        assert_eq!(Pattern::new(&query).find(&text, 0), Some(52..text.len()),);
    }

    #[test]
    fn unicode_literals_match_native_scintilla() {
        with_native_window(check_folded_matching);
    }

    pub(crate) fn with_native_window(test: impl FnOnce(HWND)) {
        // The native converter initializes its process-wide tables lazily.
        let _native = NATIVE_TEST
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let instance = unsafe { GetModuleHandleW(null()) };
        REGISTER.call_once(|| Editor::register(instance).unwrap());
        let parent = TestWindow(unsafe {
            CreateWindowExW(
                0,
                w!("Static"),
                null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        });
        assert!(!parent.0.is_null());
        let editor = Editor::create(parent.0, instance).unwrap();
        test(editor.hwnd());
    }

    fn check_folded_matching(window: HWND) {
        set_flags(window, 0);

        let text = "a\0a\r\nßs ẞ SS Straße STRASSE İ I ı i\u{307} \
            ﬃfi FFI ςΣσ Kk ǅǆ Ꭰꭰ Აა 𐐀𐐨 한국어 \
            \u{fdd0}\u{fffe}\u{1ffff} X";
        set_text(window, text.as_bytes());
        for needle in [
            "a",
            "\0",
            "\n",
            "\r\n",
            "s",
            "ss",
            "sss",
            "Straße",
            "i",
            "İ",
            "ı",
            "i\u{307}",
            "f",
            "fi",
            "ffi",
            "σ",
            "K",
            "ǅ",
            "Ꭰ",
            "ა",
            "𐐨",
            "한",
            "\u{fdd0}",
            "\u{fffe}",
            "\u{1ffff}",
            "X",
        ] {
            compare(window, text.as_bytes(), needle.as_bytes());
        }

        let malformed = b"\xffA\xc0\xaf\xf4\x9f\xbf\xbe \xed\xa0\x80 \xe2\x82X\
            \xef\xb7\x90 \xef\xbf\xbf \xf0\x8f\xbf\xbf \x80\xdf\0";
        set_text(window, malformed);
        for needle in [
            &b"a"[..],
            b"\xff",
            b"\xc0\xaf",
            b"\x9f",
            b"\xf4\x9f\xbf\xbe",
            b"\xbf",
            b"\xa0",
            b"\xed",
            b"\xe2\x82x",
            b"\xef",
            b"\xef\xb7\x90",
            b"\xef\xbf\xbf",
            b"\x80",
            b"\xf0\x8f\xbf\xbf",
            b"\xdf\0",
        ] {
            compare(window, malformed, needle);
        }

        // Compare each generated mapping as both a document character and a
        // search term. This also checks the table parser against native folding.
        let mut bytes = [0; 4];
        for &(code, folded) in FOLD {
            let original = char::from_u32(code)
                .unwrap()
                .encode_utf8(&mut bytes)
                .as_bytes();
            set_text(window, original);
            compare(window, original, folded.to_bytes());
            set_text(window, folded.to_bytes());
            compare(window, folded.to_bytes(), original);
        }

        let mut seed = 0x89ab_cdef_u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as usize
        };
        let pieces: &[&[u8]] = &[
            b"A",
            b"s",
            b"\0",
            b"\x80",
            b"\xc3",
            b"\x9f",
            b"\xff",
            "ß".as_bytes(),
            "ﬃ".as_bytes(),
            "Σ".as_bytes(),
            "İ".as_bytes(),
            "한".as_bytes(),
        ];
        for _ in 0..180 {
            let mut text = Vec::new();
            for _ in 0..1 + next() % 30 {
                text.extend_from_slice(pieces[next() % pieces.len()]);
            }
            let first = next() % text.len();
            let end = first + 1 + next() % (text.len() - first);
            set_text(window, &text);
            compare(window, &text, &text[first..end]);
        }
    }
}
