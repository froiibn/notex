// Native font cache key comparisons for Scintilla styles.
// Copyright 1998-2001 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::c_int;

#[repr(C)]
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct FontKey {
    name: usize,
    weight: c_int,
    italic: bool,
    size: c_int,
    stretch: c_int,
    character_set: c_int,
    quality: c_int,
    check_monospace: bool,
}

#[unsafe(no_mangle)]
extern "C" fn notex_font_keys_equal(left: FontKey, right: FontKey) -> bool {
    left == right
}

#[unsafe(no_mangle)]
extern "C" fn notex_font_key_precedes(left: FontKey, right: FontKey) -> bool {
    left < right
}
