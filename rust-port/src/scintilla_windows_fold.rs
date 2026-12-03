//! Windows single-byte/DBCS fold-map creation, cache decisions and byte traversal.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, usize, usize, *mut usize) -> bool;
unsafe extern "C" {
    fn notex_scintilla_dbcs_lead(page: i32, byte: u8) -> bool;
    fn notex_scintilla_dbcs_trail(page: i32, byte: u8) -> bool;
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_fold_control(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    page: i32,
) {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {{
            let mut reply = 0;
            if !unsafe { native(owner, $op, $a, $b, &mut reply) } {
                return;
            }
            reply
        }};
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    match kind {
        0 => {
            for first in (128u16..=255).rev() {
                if unsafe { notex_scintilla_dbcs_lead(page, first as u8) } {
                    for second in (48u16..=255).rev() {
                        let index = usize::from(((first & 127) << 8) | second);
                        let pair = usize::from(first | (second << 8));
                        apply!(0, index, pair);
                        if unsafe { notex_scintilla_dbcs_trail(page, second as u8) }
                            && apply!(1, pair, 0) == 1
                            && apply!(2, pair, 0) != 0
                            && apply!(3) != 0
                        {
                            let count = apply!(4);
                            if apply!(5, count, 0) == 2 {
                                let mapped = apply!(6);
                                apply!(7, index, mapped);
                            }
                        }
                    }
                }
            }
        }
        1 => {
            if apply!(0) == 0 {
                apply!(1);
                apply!(2);
                apply!(3);
            }
        }
        2 => {
            let page = apply!(0) as i32;
            if page == 65001 {
                apply!(1);
                return;
            }
            if apply!(2) != 0 {
                apply!(3, page as usize, 0);
                return;
            }
            apply!(4);
            for byte in 128usize..=255 {
                if apply!(5, byte, 0) == 1 && apply!(6) != 0 && apply!(7) == 1 && apply!(8) == 1 {
                    let mapped = apply!(9);
                    if mapped != byte {
                        apply!(10, byte, mapped);
                    }
                }
            }
            apply!(11);
        }
        _ => {}
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_dbcs_fold(
    owner: *mut c_void,
    native: Native,
    page: i32,
    folded: *mut u8,
    mixed: *const u8,
    length: usize,
) -> usize {
    let mut offset = 0;
    while offset < length {
        let byte = unsafe { *mixed.add(offset) };
        if offset + 1 < length && unsafe { notex_scintilla_dbcs_lead(page, byte) } {
            let second = unsafe { *mixed.add(offset + 1) };
            let index = ((usize::from(byte) & 127) << 8) | usize::from(second);
            let mut pair = 0;
            if !unsafe { native(owner, 0, index, 0, &mut pair) } {
                return offset;
            }
            unsafe {
                *folded.add(offset) = pair as u8;
                *folded.add(offset + 1) = (pair >> 8) as u8;
            }
            offset += 2;
        } else {
            let mut mapped = 0;
            if !unsafe { native(owner, 1, usize::from(byte), 0, &mut mapped) } {
                return offset;
            }
            unsafe {
                *folded.add(offset) = mapped as u8;
            }
            offset += 1;
        }
    }
    offset
}
