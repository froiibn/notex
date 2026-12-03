//! Document DBCS, word-edge and UTF-8 extraction controllers.
use crate::scintilla_unicode::{INVALID, WIDTH_MASK, classify, decode, lead_width};
use std::ffi::c_void;
unsafe extern "C" {
    fn notex_scintilla_dbcs_lead(page: i32, byte: u8) -> bool;
    fn notex_scintilla_dbcs_trail(page: i32, byte: u8) -> bool;
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize) -> Option<isize> {
    let mut v = 0;
    unsafe { native(owner, op, a, &mut v) }.then_some(v)
}
#[repr(C)]
struct Character {
    character: u32,
    width: u32,
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_character_extract(
    owner: *mut c_void,
    native: Native,
    position: isize,
) -> Character {
    let bad = Character {
        character: 0xfffd,
        width: 1,
    };
    let Some(lead) = (unsafe { call(owner, native, 0, position) }) else {
        return bad;
    };
    let lead = lead as u8;
    if lead.is_ascii() {
        return Character {
            character: lead as u32,
            width: 1,
        };
    }
    let length = lead_width(lead);
    let mut bytes = [lead, 0, 0, 0];
    for (offset, byte) in bytes.iter_mut().enumerate().take(length).skip(1) {
        let Some(value) =
            (unsafe { call(owner, native, 0, position.wrapping_add(offset as isize)) })
        else {
            return bad;
        };
        *byte = value as u8;
    }
    let status = classify(&bytes[..length]);
    if status & INVALID != 0 {
        bad
    } else {
        Character {
            character: decode(&bytes[..length]),
            width: (status & WIDTH_MASK) as u32,
        }
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_character_predicate(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    position: isize,
    page: i32,
) -> bool {
    macro_rules! apply {
        ($op:expr,$a:expr) => {
            match unsafe { call(owner, native, $op, $a) } {
                Some(v) => v,
                None => return false,
            }
        };
        ($op:expr) => {
            apply!($op, 0)
        };
    }
    if kind == 2 {
        let lead = apply!(0, position) as u8;
        if !unsafe { notex_scintilla_dbcs_lead(page, lead) } {
            return false;
        }
        let trail = apply!(0, position.wrapping_add(1)) as u8;
        return unsafe { notex_scintilla_dbcs_trail(page, trail) };
    }
    if kind == 3 {
        return position >= 0
            && position < apply!(1).wrapping_sub(1)
            && apply!(0, position) == 13
            && apply!(0, position.wrapping_add(1)) == 10;
    }
    let (current, previous) = if kind == 0 {
        if position >= apply!(1) {
            return false;
        }
        if position < 0 {
            return true;
        }
        let current = apply!(2, position);
        let previous = if position > 0 {
            apply!(3, position)
        } else {
            32
        };
        (current, previous)
    } else {
        if position <= 0 {
            return false;
        }
        if position > apply!(1) {
            return true;
        }
        let current = if position < apply!(1) {
            apply!(2, position)
        } else {
            32
        };
        let previous = apply!(3, position);
        (previous, current)
    };
    let class = apply!(4, current);
    let neighbour = apply!(4, previous);
    class != neighbour && (class == 2 || class == 3)
}
#[unsafe(no_mangle)]
extern "C" fn notex_document_dbcs_minimum(page: i32) -> u8 {
    match page {
        932 | 936 | 950 => 0x40,
        949 => 0x41,
        1361 => 0x31,
        _ => 0,
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_dbcs_draw(page: i32, text: *const u8, length: usize) -> i32 {
    if length <= 1 {
        return length as i32;
    }
    if unsafe { notex_scintilla_dbcs_lead(page, *text) }
        && unsafe { notex_scintilla_dbcs_trail(page, *text.add(1)) }
    {
        2
    } else {
        1
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_document_code_page_family(page: i32, unicode: i32) -> i32 {
    if page == unicode {
        1
    } else if page != 0 {
        2
    } else {
        0
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_character_update(position: *mut isize, next: isize) -> bool {
    if unsafe { *position } == next {
        false
    } else {
        unsafe { *position = next };
        true
    }
}
