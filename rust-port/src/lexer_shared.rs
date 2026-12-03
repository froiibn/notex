//! Remaining Lexilla shared policy. Native code owns generic C++ values only.
use std::{
    collections::{BTreeMap, HashMap},
    ffi::{CStr, c_char, c_void},
    sync::{Mutex, MutexGuard, OnceLock},
};

type Position = unsafe extern "C" fn(*const c_void, usize) -> isize;
type Equal = unsafe extern "C" fn(*const c_void, usize) -> bool;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_sparse_find(
    context: *const c_void,
    size: usize,
    position: isize,
    read: Position,
) -> usize {
    let (mut low, mut high) = (0, size);
    while low < high {
        let middle = low + (high - low) / 2;
        if unsafe { read(context, middle) } < position {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}
#[unsafe(no_mangle)]
extern "C" fn notex_sparse_lookup_needed(size: usize, position: isize, first: isize) -> bool {
    size != 0 && position >= first
}
#[unsafe(no_mangle)]
extern "C" fn notex_sparse_value_index(
    low: usize,
    size: usize,
    position: isize,
    low_position: isize,
) -> usize {
    if low == size || low_position > position {
        low.saturating_sub(1)
    } else {
        low
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_sparse_append(size: usize, differs: bool) -> bool {
    size == 0 || differs
}
#[unsafe(no_mangle)]
extern "C" fn notex_sparse_after(position: isize, output: *mut isize) -> bool {
    if let Some(next) = position.checked_add(1) {
        unsafe { *output = next };
        true
    } else {
        false
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_sparse_different(
    context: *const c_void,
    size: usize,
    low: usize,
    other_size: usize,
    equal: Equal,
) -> bool {
    if size.checked_sub(low) != Some(other_size) {
        return true;
    }
    (0..other_size).any(|index| !unsafe { equal(context, index) })
}
#[unsafe(no_mangle)]
extern "C" fn notex_sparse_append_start(size: usize, other_size: usize, equal: bool) -> usize {
    usize::from(size != 0 && other_size != 0 && equal)
}
#[unsafe(no_mangle)]
extern "C" fn notex_sparse_changed(erased: bool, appended: bool) -> bool {
    erased || appended
}

type Words = BTreeMap<Vec<u8>, i32>;
fn words() -> MutexGuard<'static, HashMap<usize, Words>> {
    static WORDS: OnceLock<Mutex<HashMap<usize, Words>>> = OnceLock::new();
    WORDS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}
#[unsafe(no_mangle)]
extern "C" fn notex_subword_construct(owner: *const c_void) {
    words().insert(owner as usize, Words::new());
}
#[unsafe(no_mangle)]
extern "C" fn notex_subword_drop(owner: *const c_void) {
    words().remove(&(owner as usize));
}
#[unsafe(no_mangle)]
extern "C" fn notex_subword_copy(destination: *const c_void, source: *const c_void) {
    if destination == source {
        return;
    }
    let mut sets = words();
    let copy = sets.get(&(source as usize)).cloned().unwrap_or_default();
    sets.insert(destination as usize, copy);
}
#[unsafe(no_mangle)]
extern "C" fn notex_subword_move(destination: *const c_void, source: *const c_void) {
    if destination == source {
        return;
    }
    let mut sets = words();
    let moved = sets
        .get_mut(&(source as usize))
        .map(std::mem::take)
        .unwrap_or_default();
    sets.insert(destination as usize, moved);
}
#[unsafe(no_mangle)]
extern "C" fn notex_subword_clear(owner: *const c_void) {
    if let Some(set) = words().get_mut(&(owner as usize)) {
        set.clear();
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_subword_remove(owner: *const c_void, style: i32) {
    if let Some(set) = words().get_mut(&(owner as usize)) {
        set.retain(|_, value| *value != style);
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_subword_value(
    owner: *const c_void,
    value: *const u8,
    length: usize,
) -> i32 {
    let value = if length == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(value, length) }
    };
    words()
        .get(&(owner as usize))
        .and_then(|set| set.get(value))
        .copied()
        .unwrap_or(-1)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_subword_identifiers(
    owner: *const c_void,
    style: i32,
    identifiers: *const c_char,
    lower: bool,
) {
    let input = if identifiers.is_null() {
        Vec::new()
    } else {
        unsafe { CStr::from_ptr(identifiers) }.to_bytes().to_vec()
    };
    let mut sets = words();
    let set = sets.entry(owner as usize).or_default();
    set.retain(|_, value| *value != style);
    for word in input
        .split(|ch| matches!(ch, b' ' | b'\t' | b'\r' | b'\n'))
        .filter(|word| !word.is_empty())
    {
        let word = if lower {
            word.to_ascii_lowercase()
        } else {
            word.to_vec()
        };
        set.insert(word, style);
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_subword_live_count() -> usize {
    words().len()
}
#[unsafe(no_mangle)]
extern "C" fn notex_substyle_last(first: i32, length: i32) -> i32 {
    first.wrapping_add(length).wrapping_sub(1)
}
#[unsafe(no_mangle)]
extern "C" fn notex_substyle_includes(first: i32, length: i32, style: i32) -> bool {
    style >= first && style < first.wrapping_add(length)
}

#[repr(C)]
struct Style {
    first: i32,
    length: i32,
    base: i32,
}
type ReadStyle = unsafe extern "C" fn(*const c_void, usize, *mut Style);
type CreateStyle = unsafe extern "C" fn(*mut c_void, i32) -> bool;
type ClearStyle = unsafe extern "C" fn(*mut c_void, usize);
unsafe fn style(context: *const c_void, index: usize, read: ReadStyle) -> Style {
    let mut result = Style {
        first: 0,
        length: 0,
        base: 0,
    };
    unsafe { read(context, index, &mut result) };
    result
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_substyle_construct(
    context: *mut c_void,
    bases: *const c_char,
    create: CreateStyle,
) {
    let mut index = 0;
    loop {
        let base = unsafe { *bases.add(index) };
        if base == 0 || !unsafe { create(context, i32::from(base)) } {
            return;
        }
        index += 1;
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_substyle_block_base(bases: *const c_char, count: i32, base: i32) -> i32 {
    (0..count.max(0))
        .find(|index| i32::from(unsafe { *bases.add(*index as usize) }) == base)
        .unwrap_or(-1)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_substyle_block_style(
    context: *const c_void,
    count: usize,
    value: i32,
    read: ReadStyle,
) -> i32 {
    (0..count)
        .find(|index| {
            let entry = unsafe { style(context, *index, read) };
            notex_substyle_includes(entry.first, entry.length, value)
        })
        .map_or(-1, |index| index as i32)
}
#[unsafe(no_mangle)]
extern "C" fn notex_substyle_allocate(
    block: i32,
    allocated: i32,
    requested: i32,
    available: i32,
    first: i32,
    start: *mut i32,
    total: *mut i32,
) -> bool {
    if block < 0 || allocated.wrapping_add(requested) > available {
        return false;
    }
    unsafe {
        *start = first.wrapping_add(allocated);
        *total = allocated.wrapping_add(requested);
    }
    true
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_substyle_bound(
    context: *const c_void,
    count: usize,
    last: bool,
    read: ReadStyle,
) -> i32 {
    let mut bound = if last { -1 } else { 257 };
    for index in 0..count {
        let entry = unsafe { style(context, index, read) };
        if entry.length > 0 {
            if last {
                bound = bound.max(notex_substyle_last(entry.first, entry.length));
            } else {
                bound = bound.min(entry.first);
            }
        }
    }
    if !last && bound >= 256 { -1 } else { bound }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_substyle_free(context: *mut c_void, count: usize, clear: ClearStyle) {
    for index in 0..count {
        unsafe { clear(context, index) };
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_substyle_classifier(block: i32) -> usize {
    block.max(0) as usize
}

#[unsafe(no_mangle)]
extern "C" fn notex_character_predicate(operation: u32, ch: i32, base: i32) -> bool {
    let digit = (b'0' as i32..=b'9' as i32).contains(&ch);
    let lower = (b'a' as i32..=b'z' as i32).contains(&ch);
    let upper = (b'A' as i32..=b'Z' as i32).contains(&ch);
    match operation {
        0 | 11 => ch == 32 || (9..=13).contains(&ch),
        1 => matches!(ch, 32 | 9),
        2 => digit,
        3 => digit || (65..=70).contains(&ch) || (97..=102).contains(&ch),
        4 => (48..=55).contains(&ch),
        5 => {
            if base <= 10 {
                ch >= 48 && ch < 48_i32.wrapping_add(base)
            } else {
                digit
                    || (ch >= 65 && ch < 65_i32.wrapping_add(base).wrapping_sub(10))
                    || (ch >= 97 && ch < 97_i32.wrapping_add(base).wrapping_sub(10))
            }
        }
        6 => (0..=127).contains(&ch),
        7 => lower,
        8 => upper,
        9 => lower || upper,
        10 => digit || lower || upper,
        12 => digit || lower || upper || matches!(ch, 46 | 95),
        13 => digit || lower || upper || ch == 95,
        14 => {
            !(digit || lower || upper)
                && b"%^&*()-+=|{}[]:;<>,/?! .~".contains(&(ch as u8))
                && (0..=255).contains(&ch)
                && ch != 32
        }
        15 => (33..=126).contains(&ch),
        _ => false,
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_character_case_signed(ch: i64, upper: bool) -> i64 {
    if upper && (97..=122).contains(&ch) {
        ch - 32
    } else if !upper && (65..=90).contains(&ch) {
        ch + 32
    } else {
        ch
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_character_case_unsigned(ch: u64, upper: bool) -> u64 {
    if upper && (97..=122).contains(&ch) {
        ch - 32
    } else if !upper && (65..=90).contains(&ch) {
        ch + 32
    } else {
        ch
    }
}
#[repr(C)]
struct Pair {
    left: u64,
    right: u64,
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_character_any(pairs: *const Pair, size: usize) -> bool {
    (0..size).any(|index| {
        let pair = unsafe { &*pairs.add(index) };
        pair.left == pair.right
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_character_starts_with(
    value: *const c_char,
    size: usize,
    first: c_char,
) -> bool {
    size != 0 && unsafe { *value == first }
}
