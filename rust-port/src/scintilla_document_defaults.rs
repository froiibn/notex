//! Document defaults, option synthesis, plugin-owner guard and status policy.
use std::ffi::{c_char, c_void};
#[repr(C)]
struct Defaults {
    styles: bool,
    large: bool,
    eol: i32,
    code_page: i32,
    line_ends: i32,
    tabs: i32,
    indent: i32,
    actual_indent: i32,
    use_tabs: bool,
    tab_indents: bool,
    backspace_unindents: bool,
    duration: f64,
    minimum: f64,
    maximum: f64,
}
#[unsafe(no_mangle)]
extern "C" fn notex_document_defaults(options: i32) -> Defaults {
    const EXPECTED: f64 = 1.0 / 1_000_000.0;
    Defaults {
        styles: options & 1 == 0,
        large: options & 0x100 != 0,
        eol: 0,
        code_page: 65001,
        line_ends: 0,
        tabs: 8,
        indent: 0,
        actual_indent: 8,
        use_tabs: true,
        tab_indents: true,
        backspace_unindents: false,
        duration: EXPECTED,
        minimum: EXPECTED / 10.0,
        maximum: EXPECTED * 10.0,
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_document_options(large: bool, styles: bool) -> i32 {
    (if large { 0x100 } else { 0 }) | (if styles { 0 } else { 1 })
}
#[unsafe(no_mangle)]
extern "C" fn notex_document_add_status(category: i32) -> i32 {
    match category {
        0 => 0,
        1 => 2,
        _ => 1,
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_document_word_separator(class: i32, character: u32) -> bool {
    class == 2 && matches!(character,0x21..=0x2f|0x3a..=0x40|0x5b..=0x60|0x7b..=0x7e)
}
#[unsafe(no_mangle)]
extern "C" fn notex_document_initial_unicode(page: i32) -> bool {
    page == 65001
}
type Native = unsafe extern "C" fn(*mut c_void, i32, *mut *const c_char) -> bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_substitute(
    owner: *mut c_void,
    native: Native,
) -> *const c_char {
    let mut value = std::ptr::null();
    if !unsafe { native(owner, 0, &mut value) } {
        return value;
    }
    if !unsafe { native(owner, 1, &mut value) } {
        return std::ptr::null();
    }
    value
}
