//! Undo, redo and tentative replay policy with native Action/storage ABI.
use std::ffi::c_void;
#[repr(C)]
struct Reply {
    value: isize,
    position: isize,
    length: isize,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, isize, *mut Reply) -> bool;
unsafe fn call(
    owner: *mut c_void,
    native: Native,
    op: i32,
    a: isize,
    b: isize,
    c: isize,
) -> Option<Reply> {
    let mut reply = Reply {
        value: 0,
        position: 0,
        length: 0,
    };
    unsafe { native(owner, op, a, b, c, &mut reply) }.then_some(reply)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_replay(owner: *mut c_void, native: Native, mode: i32) -> isize {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr,$c:expr) => {
            match unsafe { call(owner, native, $op, $a, $b, $c) } {
                Some(v) => v,
                None => return -1,
            }
        };
        ($op:expr,$a:expr) => {
            apply!($op, $a, 0, 0)
        };
        ($op:expr) => {
            apply!($op, 0, 0, 0)
        };
    }
    let tentative = mode == 2;
    let redo = mode == 1;
    let mut new_pos: isize = -1;
    if tentative && apply!(17).value == 0 {
        return new_pos;
    }
    apply!(0);
    if apply!(1).value != 0 || (!tentative && apply!(3).value == 0) {
        return new_pos;
    }
    let entered = apply!(1).value;
    apply!(2, entered.wrapping_add(1));
    if apply!(4).value == 0 {
        let start_saved = apply!(5).value;
        let mut multiline = false;
        let steps = apply!(6).value;
        let mut coalesced_start: isize = 0;
        let mut coalesced_end: isize = 0;
        for step in 0..steps {
            let lines = apply!(7).value;
            let action = apply!(8);
            let base = if redo { 0x40 } else { 0x20 };
            let before = base
                | if action.value == 2 {
                    0x40000
                } else if action.value == isize::from(!redo) {
                    0x400
                } else {
                    0x800
                };
            apply!(9, before);
            apply!(10);
            if action.value != 2 {
                let modified = if !tentative
                    && !redo
                    && action.value == 0
                    && action.position >= apply!(11).value
                    && action.position > 0
                {
                    apply!(12, action.position).value
                } else {
                    action.position
                };
                apply!(13, modified);
                if !tentative {
                    new_pos = action.position;
                }
            }
            let mut flags = base;
            if action.value == isize::from(!redo) {
                flags |= 1;
                if !tentative {
                    new_pos = new_pos.wrapping_add(action.length);
                }
                if !redo && !tentative {
                    let contains = if coalesced_start < coalesced_end {
                        action.position >= coalesced_start && action.position <= coalesced_end
                    } else {
                        action.position <= coalesced_start && action.position >= coalesced_end
                    };
                    if contains {
                        coalesced_end = coalesced_end.wrapping_add(action.length);
                        new_pos = coalesced_end;
                    } else {
                        coalesced_start = action.position;
                        coalesced_end = action.position.wrapping_add(action.length);
                    }
                }
            } else if action.value == isize::from(redo) {
                flags |= 2;
                if !redo && !tentative {
                    coalesced_start = 0;
                    coalesced_end = 0;
                }
            }
            if steps > 1 {
                flags |= 0x80;
            }
            let added = apply!(7).value.wrapping_sub(lines);
            if added != 0 {
                multiline = true;
            }
            if step == steps - 1 {
                flags |= 0x100;
                if multiline {
                    flags |= 0x1000;
                }
            }
            apply!(14, flags, if tentative { -1 } else { new_pos }, added);
        }
        let saved = apply!(5).value;
        if start_saved != saved {
            apply!(15, saved);
        }
        if tentative {
            apply!(18);
        }
    }
    let entered = apply!(1).value;
    apply!(2, entered.wrapping_sub(1));
    new_pos
}
