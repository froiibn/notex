// List decoding and selection policy for Scintilla's native completion popup.
// Copyright 1998-2003 by Neil Hodgson. See ../../scintilla/License.txt.

use std::cmp::Ordering;
use std::ffi::{c_char, c_int};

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

pub(crate) extern "C" fn notex_autocomplete_move(current: c_int, count: c_int, delta: c_int) -> c_int {
    current.wrapping_add(delta).min(count - 1).max(0)
}
