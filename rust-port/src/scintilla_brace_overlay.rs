// Temporary brace styles and indentation guide selection for Scintilla layout.
// Copyright 1998-2003 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::c_int;

fn offsets(first: isize, last: isize, braces: [isize; 2]) -> [Option<usize>; 2] {
    braces.map(|position| {
        if (first..last).contains(&position) {
            position.checked_sub(first).map(|offset| offset as usize)
        } else {
            None
        }
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_line_set_brace_overlay(
    styles: *mut u8,
    previous: *mut u8,
    first: isize,
    last: isize,
    left_brace: isize,
    right_brace: isize,
    matching_style: u8,
    ignore_style: bool,
    guide: c_int,
    old_guide: c_int,
) -> c_int {
    if !ignore_style {
        for (slot, offset) in offsets(first, last, [left_brace, right_brace])
            .into_iter()
            .enumerate()
        {
            if let Some(offset) = offset {
                unsafe {
                    let style = styles.add(offset);
                    previous.add(slot).write(style.replace(matching_style));
                }
            }
        }
    }
    if (left_brace >= first && right_brace <= last) || (right_brace >= first && left_brace <= last)
    {
        guide
    } else {
        old_guide
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_line_restore_brace_overlay(
    styles: *mut u8,
    previous: *const u8,
    first: isize,
    last: isize,
    left_brace: isize,
    right_brace: isize,
    ignore_style: bool,
) {
    if !ignore_style {
        for (slot, offset) in offsets(first, last, [left_brace, right_brace])
            .into_iter()
            .enumerate()
        {
            if let Some(offset) = offset {
                unsafe { styles.add(offset).write(previous.add(slot).read()) };
            }
        }
    }
}
