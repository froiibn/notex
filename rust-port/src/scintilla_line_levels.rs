// Fold-level edits and custom tab stops over Scintilla's native line storage.
// Copyright 1998-2009 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::c_int;
use std::slice;

const BASE: c_int = 0x400;
const HEADER: c_int = 0x2000;
const NUMBER: c_int = 0x0fff;

unsafe fn values<'a>(pointer: *const c_int, len: usize) -> &'a [c_int] {
    if len == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(pointer, len) }
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_fold_level_after_removal(
    previous: c_int,
    removed: c_int,
    last_line: bool,
) -> c_int {
    if last_line {
        previous & !HEADER
    } else {
        previous | (removed & HEADER)
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_fold_level_parent(
    before: *const c_int,
    before_len: usize,
    after: *const c_int,
    after_len: usize,
    line: isize,
) -> isize {
    if line <= 0 {
        return -1;
    }
    let before = unsafe { values(before, before_len) };
    let after = unsafe { values(after, after_len) };
    let line = line as usize;
    let level = if line < before.len() {
        before[line]
    } else {
        after.get(line - before.len()).copied().unwrap_or(BASE)
    } & NUMBER;
    let before_end = line.min(before.len());
    let after_end = line.saturating_sub(before.len()).min(after.len());
    let parent = |&value: &c_int| value & HEADER != 0 && value & NUMBER < level;
    after[..after_end]
        .iter()
        .rposition(parent)
        .map(|index| index + before.len())
        .or_else(|| before[..before_end].iter().rposition(parent))
        .map_or(-1, |index| index as isize)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_tabstop_lower_bound(
    pointer: *const c_int,
    len: usize,
    x: c_int,
) -> usize {
    unsafe { values(pointer, len) }.partition_point(|&stop| stop < x)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_tabstop_next(pointer: *const c_int, len: usize, x: c_int) -> c_int {
    let stops = unsafe { values(pointer, len) };
    stops
        .get(stops.partition_point(|&stop| stop <= x))
        .copied()
        .unwrap_or(0)
}
