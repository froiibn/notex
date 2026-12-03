//! Keyword parsing, ownership and matching for the preserved WordList ABI.
use std::ffi::{CStr, c_char, c_void};

struct Words {
    _data: Vec<u8>,
    pointers: Vec<*mut c_char>,
    starts: *const i32,
}

impl Words {
    fn build(source: &[u8], lower: bool, line_ends: bool) -> Self {
        let mut data = source.to_vec();
        if lower {
            data.make_ascii_lowercase();
        }
        data.push(0);
        let mut offsets = Vec::new();
        let mut previous = 0;
        for (index, byte) in data[..source.len()].iter_mut().enumerate() {
            if matches!(*byte, b'\r' | b'\n') || (!line_ends && matches!(*byte, b' ' | b'\t')) {
                *byte = 0;
            } else if previous == 0 {
                offsets.push(index);
            }
            previous = *byte;
        }
        offsets.sort_unstable_by(|&a, &b| {
            let a_end = data[a..].iter().position(|&byte| byte == 0).unwrap() + a;
            let b_end = data[b..].iter().position(|&byte| byte == 0).unwrap() + b;
            data[a..a_end].cmp(&data[b..b_end])
        });
        offsets.push(source.len());
        let base = data.as_mut_ptr();
        let pointers = offsets
            .into_iter()
            .map(|offset| unsafe { base.add(offset).cast() })
            .collect();
        Self {
            _data: data,
            pointers,
            starts: std::ptr::null(),
        }
    }

    fn len(&self) -> usize {
        self.pointers.len() - 1
    }
    fn word(&self, index: usize) -> &[u8] {
        // SetWordAt can replace pointers through the C++ header's public API.
        // Always read the actual ABI array, never a stale copied keyword list.
        unsafe { CStr::from_ptr(self.pointers[index]).to_bytes() }
    }
    fn group(&self, first: u8) -> impl Iterator<Item = &[u8]> {
        // Reuse the ABI object's existing 1 KiB index instead of duplicating
        // it in every Rust keyword-list allocation. WordList is non-movable.
        let index = if self.starts.is_null() {
            -1
        } else {
            unsafe { *self.starts.add(usize::from(first)) }
        };
        let index = if index < 0 {
            self.len()
        } else {
            index as usize
        };
        (index..self.len())
            .map(|index| self.word(index))
            .take_while(move |word| word.first().copied() == Some(first))
    }
    fn prefix(&self, value: &[u8]) -> bool {
        self.group(b'^').any(|word| value.starts_with(&word[1..]))
    }
    fn contains(&self, value: &[u8], view: bool) -> bool {
        if view && value.is_empty() {
            return false;
        }
        self.group(value.first().copied().unwrap_or(0))
            .any(|word| word == value)
            || self.prefix(value)
    }
    fn abbreviated(&self, value: &[u8], marker: u8) -> bool {
        for word in self.group(at(value, 0)) {
            let mut subword = at(word, 1) == marker;
            let mut a = if subword { 2 } else { 1 };
            let mut b = 1;
            if at(value, b) != at(word, a) {
                continue;
            }
            while at(word, a) != 0 && at(word, a) == at(value, b) {
                a += 1;
                if at(word, a) == marker {
                    subword = true;
                    a += 1;
                }
                b += 1;
            }
            if (at(word, a) == 0 || subword) && at(value, b) == 0 {
                return true;
            }
        }
        self.prefix(value)
    }
    fn abridged(&self, value: &[u8], marker: u8) -> bool {
        for word in self.group(at(value, 0)) {
            let (mut a, mut b) = (0, 0);
            while at(word, a) != 0 && at(word, a) == at(value, b) {
                a += 1;
                if at(word, a) == marker {
                    a += 1;
                    let suffix_a = word.len().saturating_sub(a);
                    let suffix_b = value.len().saturating_sub(b);
                    if suffix_a >= suffix_b {
                        break;
                    }
                    b += suffix_b - suffix_a - 1;
                }
                b += 1;
            }
            if at(word, a) == 0 && at(value, b) == 0 {
                return true;
            }
        }
        self.group(marker).any(|word| value.ends_with(&word[1..]))
    }
}

fn at(bytes: &[u8], index: usize) -> u8 {
    bytes.get(index).copied().unwrap_or(0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_wordlist_new(
    source: *const c_char,
    lower: bool,
    line_ends: bool,
) -> *mut c_void {
    let bytes = unsafe { CStr::from_ptr(source).to_bytes() };
    Box::into_raw(Box::new(Words::build(bytes, lower, line_ends))).cast()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_wordlist_drop(words: *mut c_void) {
    if !words.is_null() {
        drop(unsafe { Box::from_raw(words.cast::<Words>()) });
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_wordlist_equal(a: *const c_void, b: *const c_void) -> bool {
    let a = unsafe { a.cast::<Words>().as_ref() };
    let b = unsafe { b.cast::<Words>().as_ref() };
    let a_len = a.map_or(0, Words::len);
    let b_len = b.map_or(0, Words::len);
    a_len == b_len && (0..a_len).all(|index| a.unwrap().word(index) == b.unwrap().word(index))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_wordlist_bind(
    words: *mut c_void,
    count: *mut usize,
    starts: *mut i32,
) -> *mut *mut c_char {
    let words = unsafe { &mut *words.cast::<Words>() };
    unsafe {
        *count = words.len();
        let index = std::slice::from_raw_parts_mut(starts, 256);
        index.fill(-1);
        for position in (0..words.len()).rev() {
            index[usize::from(*words.pointers[position].cast::<u8>())] = position as i32;
        }
        words.starts = starts;
    }
    words.pointers.as_mut_ptr()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_wordlist_contains(words: *const c_void, value: *const c_char) -> bool {
    unsafe { words.cast::<Words>().as_ref() }
        .is_some_and(|words| words.contains(unsafe { CStr::from_ptr(value).to_bytes() }, false))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_wordlist_contains_view(
    words: *const c_void,
    value: *const u8,
    length: usize,
) -> bool {
    let value = if length == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(value, length) }
    };
    unsafe { words.cast::<Words>().as_ref() }.is_some_and(|words| words.contains(value, true))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_wordlist_abbreviated(
    words: *const c_void,
    value: *const c_char,
    marker: u8,
) -> bool {
    unsafe { words.cast::<Words>().as_ref() }
        .is_some_and(|words| words.abbreviated(unsafe { CStr::from_ptr(value).to_bytes() }, marker))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_wordlist_abridged(
    words: *const c_void,
    value: *const c_char,
    marker: u8,
) -> bool {
    unsafe { words.cast::<Words>().as_ref() }
        .is_some_and(|words| words.abridged(unsafe { CStr::from_ptr(value).to_bytes() }, marker))
}
