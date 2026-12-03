//! Document EOL edit sequencing, including the rejected-edit progress guard.
use std::ffi::c_void;
#[repr(C)]
struct Reply {
    position: isize,
    kind: u8,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut Reply) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize, b: isize) -> Option<Reply> {
    let mut reply = Reply {
        position: 0,
        kind: 0,
    };
    unsafe { native(owner, op, a, b, &mut reply) }.then_some(reply)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_eol_controller(owner: *mut c_void, native: Native) {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b) } {
                Some(v) => v,
                None => return,
            }
        };
    }
    let mut position = 0isize;
    loop {
        let edit = apply!(0, position, 0);
        position = edit.position;
        match edit.kind {
            0 => return,
            1 => {
                apply!(1, position, 0);
                position = position.wrapping_add(1);
            }
            2 => {
                apply!(1, position.wrapping_add(1), 0);
                position = position.wrapping_add(1);
            }
            3 => {
                position = position
                    .wrapping_add(apply!(2, position, 0).position)
                    .wrapping_add(1);
            }
            4 => {
                position = position
                    .wrapping_add(apply!(2, position.wrapping_add(1), 1).position)
                    .wrapping_add(1);
            }
            5 | 6 => {
                let before = apply!(3, 0, 0).position;
                position = position
                    .wrapping_add(apply!(2, position, isize::from(edit.kind == 6)).position);
                let deleted = apply!(1, position, 0).position != 0;
                if !deleted && position == edit.position && apply!(3, 0, 0).position == before {
                    let pending = apply!(0, position, 0);
                    if pending.position == position && pending.kind == edit.kind {
                        return;
                    }
                }
            }
            _ => return,
        }
    }
}
