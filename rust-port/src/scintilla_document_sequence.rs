//! Remaining document map-iteration, progress and word-option sequencing.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize, b: isize) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, op, a, b, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_sequence(
    owner: *mut c_void,
    native: Native,
    operation: i32,
    a: isize,
    b: isize,
    word: bool,
    word_start: bool,
) -> isize {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b) } {
                Some(v) => v,
                None => return 0,
            }
        };
        ($op:expr,$a:expr) => {
            apply!($op, $a, 0)
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    match operation {
        0 => {
            apply!(0);
            while apply!(1) != 0 {
                apply!(2);
                apply!(3);
            }
        }
        1 => {
            let after = apply!(4, a).wrapping_add(b);
            if after >= apply!(5) {
                return apply!(6);
            }
            let line = apply!(7, after);
            return if line > a { line } else { line.wrapping_add(1) };
        }
        2 => return isize::from(a < b && apply!(8, a) != 0 && apply!(9, b) != 0),
        3 => {
            return isize::from(
                (!word && !word_start)
                    || (word && apply!(10, a, a.wrapping_add(b)) != 0)
                    || (word_start && apply!(8, a) != 0),
            );
        }
        _ => {}
    }
    0
}
#[unsafe(no_mangle)]
extern "C" fn notex_document_position_valid(position: isize, length: isize) -> bool {
    position >= 0 && position <= length
}
