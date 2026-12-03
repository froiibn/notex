// Caret visibility and shape policy for Scintilla's native renderer.
// Copyright 1998-2003 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::c_int;

const INVISIBLE: c_int = 0;
const LINE: c_int = 1;
const BLOCK: c_int = 2;
const BAR: c_int = 3;
const INSERT_MASK: c_int = 0x0f;
const OVERSTRIKE_BLOCK: c_int = 0x10;
const CURSES: c_int = 0x20;
const BLOCK_AFTER: c_int = 0x100;

#[unsafe(no_mangle)]
extern "C" fn notex_view_caret_block_style(style: c_int) -> bool {
    style & INSERT_MASK == BLOCK || style & (OVERSTRIKE_BLOCK | CURSES) != 0
}

#[unsafe(no_mangle)]
extern "C" fn notex_view_caret_visible(style: c_int, width: c_int, main_selection: bool) -> bool {
    width > 0 && (style & INSERT_MASK != INVISIBLE || (style & CURSES != 0 && !main_selection))
}

#[unsafe(no_mangle)]
extern "C" fn notex_view_caret_inside_selection(
    style: c_int,
    overstrike: bool,
    ime_block: bool,
) -> bool {
    style & BLOCK_AFTER == 0
        && (style & INSERT_MASK == BLOCK
            || (overstrike && style & OVERSTRIKE_BLOCK != 0)
            || ime_block
            || style & CURSES != 0)
}

#[unsafe(no_mangle)]
extern "C" fn notex_view_caret_shape(
    style: c_int,
    overstrike: bool,
    main_selection: bool,
) -> c_int {
    if overstrike {
        return if style & OVERSTRIKE_BLOCK != 0 {
            BLOCK
        } else {
            BAR
        };
    }
    if style & CURSES != 0 && !main_selection {
        return BLOCK;
    }
    match style & INSERT_MASK {
        INVISIBLE => INVISIBLE,
        BLOCK => BLOCK,
        _ => LINE,
    }
}
