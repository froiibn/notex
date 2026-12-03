// Fold and hidden-line stroke selection for Scintilla's native painter.
// Copyright 1998-2003 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::c_int;

const NUMBER_MASK: c_int = 0x0fff;
const HEADER: c_int = 0x2000;
const BEFORE_EXPANDED: c_int = 0x0002;
const BEFORE_CONTRACTED: c_int = 0x0004;
const AFTER_EXPANDED: c_int = 0x0008;
const AFTER_CONTRACTED: c_int = 0x0010;

const TOP: u8 = 1;
const BOTTOM: u8 = 2;
const CHECK_HIDDEN: u8 = 4;

#[unsafe(no_mangle)]
extern "C" fn notex_fold_stroke_flags(
    level: c_int,
    next_level: c_int,
    flags: c_int,
    subline: c_int,
    lines: c_int,
    expanded: bool,
) -> u8 {
    let last = subline == lines.saturating_sub(1);
    let mut result = if last { CHECK_HIDDEN } else { 0 };
    if level & HEADER == 0 || level & NUMBER_MASK >= next_level & NUMBER_MASK {
        return result;
    }
    let (before, after) = if expanded {
        (BEFORE_EXPANDED, AFTER_EXPANDED)
    } else {
        (BEFORE_CONTRACTED, AFTER_CONTRACTED)
    };
    if subline == 0 && flags & before != 0 {
        result |= TOP;
    }
    if last && flags & after != 0 {
        result |= BOTTOM;
        if !expanded {
            result &= !CHECK_HIDDEN;
        }
    }
    result
}
