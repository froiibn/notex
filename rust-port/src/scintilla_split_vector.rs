//! SplitVector gap, growth, bounds and range decisions. Element lifetime and
//! allocation remain native typed operations, preserving C++ template ABI.
use std::ffi::c_void;
#[repr(C)]
#[derive(Default)]
struct State {
    length: isize,
    part: isize,
    gap: isize,
    grow: usize,
    size: usize,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, isize, *mut State) -> bool;
unsafe fn call(
    owner: *mut c_void,
    native: Native,
    op: i32,
    a: isize,
    b: isize,
    c: isize,
) -> Option<State> {
    let mut s = State::default();
    unsafe { native(owner, op, a, b, c, &mut s) }.then_some(s)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_split_gap(owner: *mut c_void, native: Native, position: isize) {
    let Some(s) = (unsafe { call(owner, native, 0, 0, 0, 0) }) else {
        return;
    };
    if position == s.part {
        return;
    }
    if s.gap > 0 {
        let r = if position < s.part {
            unsafe {
                call(
                    owner,
                    native,
                    1,
                    position,
                    s.part,
                    s.gap.wrapping_add(s.part),
                )
            }
        } else {
            unsafe {
                call(
                    owner,
                    native,
                    2,
                    s.part.wrapping_add(s.gap),
                    s.gap.wrapping_add(position),
                    s.part,
                )
            }
        };
        if r.is_none() {
            return;
        }
    }
    unsafe { call(owner, native, 3, position, 0, 0) };
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_split_room(owner: *mut c_void, native: Native, insertion: isize) {
    let Some(s) = (unsafe { call(owner, native, 0, 0, 0, 0) }) else {
        return;
    };
    if s.gap < insertion {
        let mut grow = s.grow;
        while grow < s.size / 6 {
            grow = grow.wrapping_mul(2);
        }
        if unsafe { call(owner, native, 4, grow as isize, 0, 0) }.is_none() {
            return;
        }
        unsafe {
            call(
                owner,
                native,
                5,
                s.size.wrapping_add(insertion as usize).wrapping_add(grow) as isize,
                0,
                0,
            )
        };
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_split_reallocate(owner: *mut c_void, native: Native, size: usize) {
    let Some(s) = (unsafe { call(owner, native, 0, 0, 0, 0) }) else {
        return;
    };
    if size <= s.size {
        return;
    }
    if unsafe { call(owner, native, 6, s.length, 0, 0) }.is_none() {
        return;
    }
    let Some(s) = (unsafe { call(owner, native, 0, 0, 0, 0) }) else {
        return;
    };
    if unsafe { call(owner, native, 7, size.wrapping_sub(s.size) as isize, 0, 0) }.is_none() {
        return;
    }
    if unsafe { call(owner, native, 8, size as isize, 0, 0) }.is_none() {
        return;
    }
    unsafe { call(owner, native, 9, size as isize, 0, 0) };
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_split_init(owner: *mut c_void, native: Native) {
    for op in [10, 11, 12] {
        if unsafe { call(owner, native, op, 0, 0, 0) }.is_none() {
            return;
        }
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_split_insert(
    owner: *mut c_void,
    native: Native,
    position: isize,
    length: isize,
    kind: i32,
) -> isize {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b, 0) } {
                Some(v) => v,
                None => return isize::MIN,
            }
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    if kind != 0 && length <= 0 {
        return position;
    }
    let s = apply!(0);
    if position < 0 || position > s.length {
        return isize::MIN;
    }
    apply!(15, length, 0);
    apply!(6, position, 0);
    apply!(20, kind as isize, length);
    apply!(13, length, 0);
    position
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_split_delete(
    owner: *mut c_void,
    native: Native,
    position: isize,
    length: isize,
) {
    let Some(s) = (unsafe { call(owner, native, 0, 0, 0, 0) }) else {
        return;
    };
    if position < 0 || position.wrapping_add(length) > s.length {
        return;
    }
    if position == 0 && length == s.length {
        unsafe { call(owner, native, 16, 0, 0, 0) };
    } else if length > 0 {
        if unsafe { call(owner, native, 6, position, 0, 0) }.is_none() {
            return;
        }
        unsafe { call(owner, native, 14, length, 0, 0) };
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_split_range(
    owner: *mut c_void,
    native: Native,
    position: isize,
    length: isize,
) {
    let Some(s) = (unsafe { call(owner, native, 0, 0, 0, 0) }) else {
        return;
    };
    let first = if position < s.part {
        length.min(s.part.wrapping_sub(position))
    } else {
        0
    };
    if unsafe { call(owner, native, 21, position, first, 0) }.is_none() {
        return;
    }
    let Some(s) = (unsafe { call(owner, native, 0, 0, 0, 0) }) else {
        return;
    };
    unsafe {
        call(
            owner,
            native,
            21,
            position.wrapping_add(first).wrapping_add(s.gap),
            length.wrapping_sub(first),
            first,
        )
    };
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_split_buffer(owner: *mut c_void, native: Native) {
    if unsafe { call(owner, native, 15, 1, 0, 0) }.is_none() {
        return;
    }
    let Some(s) = (unsafe { call(owner, native, 0, 0, 0, 0) }) else {
        return;
    };
    if unsafe { call(owner, native, 6, s.length, 0, 0) }.is_none() {
        return;
    }
    unsafe { call(owner, native, 22, 0, 0, 0) };
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_split_pointer(
    owner: *mut c_void,
    native: Native,
    position: isize,
    length: isize,
) -> isize {
    let Some(s) = (unsafe { call(owner, native, 0, 0, 0, 0) }) else {
        return position;
    };
    if position < s.part {
        if position.wrapping_add(length) > s.part {
            if unsafe { call(owner, native, 6, position, 0, 0) }.is_none() {
                return position;
            }
            let Some(s) = (unsafe { call(owner, native, 0, 0, 0, 0) }) else {
                return position;
            };
            return position.wrapping_add(s.gap);
        }
        return position;
    }
    position.wrapping_add(s.gap)
}
#[unsafe(no_mangle)]
extern "C" fn notex_split_index(
    position: isize,
    part: isize,
    gap: isize,
    length: isize,
    bounds: bool,
) -> isize {
    if bounds && ((position < part && position < 0) || (position >= part && position >= length)) {
        return isize::MIN;
    }
    if position < part {
        position
    } else {
        position.wrapping_add(gap)
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_split_ensure(owner: *mut c_void, native: Native, wanted: isize) {
    let Some(s) = (unsafe { call(owner, native, 0, 0, 0, 0) }) else {
        return;
    };
    if s.length < wanted {
        unsafe {
            call(
                owner,
                native,
                23,
                s.length,
                wanted.wrapping_sub(s.length),
                0,
            )
        };
    }
}
