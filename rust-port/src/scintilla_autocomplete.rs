// List decoding and selection policy for Scintilla's native completion popup.
// Copyright 1998-2003 by Neil Hodgson. See ../../scintilla/License.txt.

use std::cmp::Ordering;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::slice;

const PRESORTED: c_int = 0;
const CUSTOM: c_int = 2;

/// One entry of a list: the word is `start..key_end`, and `end` is the start of the next
/// entry, so `start..end` includes the type and the separator.
pub(crate) struct Item {
    start: usize,
    key_end: usize,
    end: usize,
}

impl Item {
    pub(crate) fn key<'a>(&self, list: &'a [u8]) -> &'a [u8] {
        &list[self.start..self.key_end]
    }
}

pub(crate) fn items(list: &[u8], separator: u8, type_separator: u8) -> Vec<Item> {
    let mut items = Vec::new();
    let mut pos = 0;
    loop {
        let start = pos;
        while pos < list.len() && ![separator, type_separator].contains(&list[pos]) {
            pos += 1;
        }
        let key_end = pos;
        if list.get(pos) == Some(&type_separator) {
            while pos < list.len() && list[pos] != separator {
                pos += 1;
            }
        }
        let separated = list.get(pos) == Some(&separator);
        if separated {
            pos += 1;
        }
        items.push(Item {
            start,
            key_end,
            end: pos,
        });
        if !separated {
            return items;
        }
    }
}

pub(crate) fn compare(left: &[u8], right: &[u8], ignore_case: bool) -> Ordering {
    if ignore_case {
        left.iter()
            .map(|byte| byte.to_ascii_uppercase() as c_char)
            .cmp(right.iter().map(|byte| byte.to_ascii_uppercase() as c_char))
    } else {
        left.cmp(right)
    }
}

fn compare_prefix(prefix: &[u8], item: &[u8], ignore_case: bool) -> Ordering {
    let count = prefix.len().min(item.len());
    let comparison = compare(&prefix[..count], &item[..count], ignore_case);
    if comparison != Ordering::Equal || count == prefix.len() {
        return comparison;
    }
    let next = prefix[count];
    if ignore_case {
        (next as c_char).cmp(&0)
    } else {
        Ordering::Greater
    }
}

struct SortContext<'a> {
    list: &'a [u8],
    items: &'a [Item],
    ignore_case: bool,
}

type CompareItems = unsafe extern "C" fn(*const c_void, c_int, c_int) -> bool;

unsafe extern "C" fn item_precedes(context: *const c_void, a: c_int, b: c_int) -> bool {
    let context = unsafe { &*context.cast::<SortContext<'_>>() };
    let a = &context.items[a as usize];
    let b = &context.items[b as usize];
    compare(
        a.key(context.list),
        b.key(context.list),
        context.ignore_case,
    ) == Ordering::Less
}

/// The list with its items in the order of `matrix`. The caller's popup then holds them
/// in that order, so `matrix` becomes the identity.
pub(crate) fn sorted_list(
    list: &[u8],
    items: &[Item],
    matrix: &mut [c_int],
    separator: u8,
) -> Vec<u8> {
    let count = matrix.len();
    let mut sorted = Vec::with_capacity(list.len() + 1);
    for (index, entry) in matrix.iter_mut().enumerate() {
        let item = &items[*entry as usize];
        *entry = index as c_int;
        let bytes = &list[item.start..item.end];
        sorted.extend_from_slice(bytes);
        if index + 1 == count {
            if bytes.last() == Some(&separator) {
                sorted.pop();
            }
        } else if bytes.last() != Some(&separator) {
            sorted.push(separator);
        }
    }
    sorted
}

#[repr(C)]
struct ListOperations {
    set: unsafe extern "C" fn(*mut c_void, *const c_char) -> bool,
    length: unsafe extern "C" fn(*mut c_void, *mut c_int) -> bool,
    resize_matrix: unsafe extern "C" fn(*mut c_void, usize) -> *mut c_int,
    sort_matrix: unsafe extern "C" fn(*mut c_void, *const c_void, CompareItems),
}

unsafe fn identity(matrix: *mut c_int, size: usize) {
    for index in 0..size {
        unsafe { matrix.add(index).write(index as c_int) };
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_autocomplete_list(
    text: *const c_char,
    separator: u8,
    type_separator: u8,
    ordering: c_int,
    ignore_case: bool,
    context: *mut c_void,
    ops: &ListOperations,
) {
    if ordering == PRESORTED {
        unsafe {
            let mut count = 0;
            if (ops.set)(context, text) && (ops.length)(context, &mut count) {
                let count = count.max(0) as usize;
                let matrix = (ops.resize_matrix)(context, count);
                if !matrix.is_null() {
                    identity(matrix, count);
                }
            }
        }
        return;
    }
    let list = unsafe { CStr::from_ptr(text) }.to_bytes();
    let items = items(list, separator, type_separator);
    let count = items.len();
    let sorting = SortContext {
        list,
        items: &items,
        ignore_case,
    };
    let matrix = unsafe { (ops.resize_matrix)(context, count) };
    if matrix.is_null() {
        return;
    }
    unsafe {
        identity(matrix, count);
        // The C++ sort keeps the existing toolchain's ordering for equal keys.
        (ops.sort_matrix)(context, (&raw const sorting).cast(), item_precedes);
    }
    if ordering == CUSTOM || count < 2 {
        unsafe { (ops.set)(context, text) };
        return;
    }
    let matrix = unsafe { slice::from_raw_parts_mut(matrix, count) };
    let mut sorted = sorted_list(list, &items, matrix, separator);
    sorted.push(0);
    unsafe { (ops.set)(context, sorted.as_ptr().cast()) };
}

type ItemText = unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char;

/// How `select_item` looks for a word.
#[derive(Clone, Copy)]
pub(crate) struct Matching {
    /// The list is in its own order and `matrix` in alphabetical order.
    pub(crate) custom_order: bool,
    pub(crate) ignore_case: bool,
    /// Prefer an item with the same case when `ignore_case` is set.
    pub(crate) respect_case: bool,
}

/// The index of the item to select for `word`, searching the items in the order of
/// `matrix`. `get` gives the text of an item and stops the search when it has none.
pub(crate) fn select_item<T: AsRef<[u8]>>(
    word: &[u8],
    matrix: &[c_int],
    matching: Matching,
    mut get: impl FnMut(c_int) -> Option<T>,
) -> Option<c_int> {
    let Matching {
        custom_order,
        ignore_case,
        respect_case,
    } = matching;
    let mut compare_item = |index: usize| {
        let item = get(matrix[index])?;
        Some(move |ignore| compare_prefix(word, item.as_ref(), ignore))
    };
    let mut start = 0;
    let mut end = matrix.len().checked_sub(1)?;
    while start <= end {
        let mut pivot = start + (end - start) / 2;
        match compare_item(pivot)?(ignore_case) {
            Ordering::Less if pivot == 0 => break,
            Ordering::Less => end = pivot - 1,
            Ordering::Greater => start = pivot + 1,
            Ordering::Equal => {
                while pivot > start && compare_item(pivot - 1)?(ignore_case) == Ordering::Equal {
                    pivot -= 1;
                }
                let mut selected = pivot;
                if ignore_case && respect_case {
                    for candidate in pivot..=end {
                        let comparison = compare_item(candidate)?;
                        if comparison(false) == Ordering::Equal {
                            selected = candidate;
                            break;
                        }
                        if comparison(true) != Ordering::Equal {
                            break;
                        }
                    }
                }
                if custom_order {
                    for candidate in selected + 1..=end {
                        let comparison = compare_item(candidate)?;
                        if comparison(true) != Ordering::Equal {
                            break;
                        }
                        if matrix[candidate] < matrix[selected]
                            && comparison(false) == Ordering::Equal
                        {
                            selected = candidate;
                        }
                    }
                }
                return Some(matrix[selected]);
            }
        }
    }
    None
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_autocomplete_select(
    word: *const c_char,
    matrix: *const c_int,
    count: usize,
    ordering: c_int,
    ignore_case: bool,
    respect_case: bool,
    context: *mut c_void,
    get: ItemText,
) -> c_int {
    if count == 0 {
        return -1;
    }
    let word = unsafe { CStr::from_ptr(word) }.to_bytes();
    let matrix = unsafe { slice::from_raw_parts(matrix, count) };
    let matching = Matching {
        custom_order: ordering == CUSTOM,
        ignore_case,
        respect_case,
    };
    select_item(word, matrix, matching, |index| {
        let item = unsafe { get(context, index) };
        (!item.is_null()).then(|| unsafe { CStr::from_ptr(item) }.to_bytes())
    })
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn notex_autocomplete_move(current: c_int, count: c_int, delta: c_int) -> c_int {
    current.wrapping_add(delta).min(count - 1).max(0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_autocomplete_contains(chars: *const c_char, byte: u8) -> bool {
    byte != 0 && unsafe { CStr::from_ptr(chars) }.to_bytes().contains(&byte)
}
