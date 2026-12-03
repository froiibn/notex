//! Runtime policies from Scintilla's character and small state headers.
use std::ffi::{c_char, c_void};

#[repr(C)]
pub struct Pair { left: u64, right: u64 }

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_core_character_any(pairs: *const Pair, count: usize) -> bool {
    for i in 0..count {
        let p = unsafe { &*pairs.add(i) };
        if p.left == p.right { return true; }
    }
    false
}

#[unsafe(no_mangle)]
extern "C" fn notex_core_character_predicate(operation: u32, ch: i32) -> bool {
    match operation {
        0 => (0..=31).contains(&ch) || ch == 127,
        1 => matches!(ch, 10 | 13),
        2 => (0..=32).contains(&ch),
        3 => matches!(ch, 33..=47 | 58..=64 | 91..=96 | 123..=126),
        _ => false,
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_core_unicode_decode(text: *const u8) -> i32 {
    let width = crate::scintilla_unicode::lead_width(unsafe { text.read() });
    crate::scintilla_unicode::decode(unsafe { std::slice::from_raw_parts(text, width) }) as i32
}

#[unsafe(no_mangle)]
extern "C" fn notex_core_unicode_predicate(operation: u32, a: u32, b: u32, c: u32) -> u32 {
    let separator = |a,b,c| a == 0xe2 && b == 0x80 && matches!(c,0xa8|0xa9);
    match operation {
        0 => (0x80..=0xbf).contains(&a) as u32,
        1 => (0xc2..=0xf4).contains(&a) as u32,
        2 => (a < 0x80) as u32,
        3 => separator(a,b,c) as u32,
        4 => (a == 0xc2 && b == 0x85) as u32,
        5 => (separator(a,b,c) || (b == 0xc2 && c == 0x85)) as u32,
        6 => (0xd800..=0xdfff).contains(&a) as u32,
        7 => if (0xd800..=0xdfff).contains(&a) { 2 } else { 1 },
        8 => if a < 4 { 1 } else { 2 },
        _ => 0,
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_core_unicode_sequence(operation:u32,text:*const u8)->bool {
    // Retain the native short-circuit read contract for short sequences.
    let a = unsafe { text.read() };
    match operation {
        3 => a == 0xe2 && unsafe { text.add(1).read() } == 0x80
            && matches!(unsafe { text.add(2).read() },0xa8|0xa9),
        4 => a == 0xc2 && unsafe { text.add(1).read() } == 0x85,
        _ => false,
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_core_dbcs_page(page:i32)->bool { matches!(page,932|936|949|950|1361) }
#[unsafe(no_mangle)]
extern "C" fn notex_core_dbcs_index(first:u8,second:u8)->u16 { (u16::from(first & 0x7f)<<8)|u16::from(second) }
#[unsafe(no_mangle)]
extern "C" fn notex_core_is_word(class:u8)->bool { class==2 }
#[unsafe(no_mangle)]
extern "C" fn notex_core_is_protected(changeable:bool,visible:bool)->bool { !(changeable&&visible) }
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_core_null_or_empty(text:*const c_char)->bool { text.is_null()||unsafe{text.read()}==0 }
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_core_category_for(
    context:*mut c_void,dense:*const u8,length:usize,character:i32,
    fallback:unsafe extern "C" fn(*mut c_void,i32)->i32,
)->i32 {
    let offset=character as usize;
    if offset<length { (unsafe { dense.add(offset).read() }) as i32 }
    else { unsafe { fallback(context,character) } }
}
#[unsafe(no_mangle)]
extern "C" fn notex_core_category_size(count:i32)->i32 { count.clamp(256,0x110000) }
