//! Partition step propagation, typed range updates and binary search.
use std::ffi::c_void;
#[repr(C)]
struct Reply {
    value: isize,
    step: isize,
    delta: isize,
    length: isize,
    gap: isize,
    pointer: *mut c_void,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut Reply) -> bool;
fn narrow(value: isize, bits: i32) -> isize {
    if bits == 32 {
        value as i32 as isize
    } else {
        value
    }
}
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize, b: isize) -> Option<Reply> {
    let mut reply = Reply {
        value: 0,
        step: 0,
        delta: 0,
        length: 0,
        gap: 0,
        pointer: std::ptr::null_mut(),
    };
    unsafe { native(owner, op, a, b, &mut reply) }.then_some(reply)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_partition_range_add(
    owner: *mut c_void,
    native: Native,
    start: isize,
    end: isize,
    delta: isize,
    bits: i32,
) {
    let Some(state) = (unsafe { call(owner, native, 0, 0, 0) }) else {
        return;
    };
    let length = narrow(end.wrapping_sub(start), bits);
    let first = length.min(state.gap.wrapping_sub(start)).max(0);
    let mut index = 0;
    for count in [first, length.wrapping_sub(first)] {
        if count <= 0 {
            continue;
        }
        let Some(reply) = (unsafe { call(owner, native, 15, start.wrapping_add(index), 0) }) else {
            return;
        };
        if bits == 32 {
            let p = reply.pointer.cast::<i32>();
            for i in 0..count {
                unsafe { *p.offset(i) = (*p.offset(i)).wrapping_add(delta as i32) };
            }
        } else {
            let p = reply.pointer.cast::<isize>();
            for i in 0..count {
                unsafe { *p.offset(i) = (*p.offset(i)).wrapping_add(delta) };
            }
        }
        index = index.wrapping_add(count);
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_partition_policy(
    owner: *mut c_void,
    native: Native,
    operation: i32,
    a: isize,
    b: isize,
    count: usize,
    cast_source: *const isize,
    bits: i32,
) -> isize {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b) } {
                Some(v) => v,
                None => return 0,
            }
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    let add = |x: isize, y: isize| narrow(x.wrapping_add(y), bits);
    let sub = |x: isize, y: isize| narrow(x.wrapping_sub(y), bits);
    match operation {
        0 => {
            let s = apply!(0);
            if s.delta != 0 {
                apply!(1, add(s.step, 1), add(a, 1));
            }
            apply!(2, a, 0);
            let s = apply!(0);
            if s.step >= s.value {
                apply!(2, s.value, 0);
                apply!(3, 0, 0);
            }
        }
        1 => {
            let s = apply!(0);
            if s.delta != 0 {
                apply!(16, add(a, 1), add(s.step, 1));
            }
            apply!(2, a, 0);
        }
        2..=4 => {
            if apply!(0).step < a {
                apply!(8, a, 0);
            }
            match operation {
                2 => {
                    apply!(4, a, b);
                }
                3 => {
                    apply!(5, a, 0);
                }
                _ => {
                    let pointer = apply!(6, a, count as isize).pointer;
                    if bits == 32 {
                        for i in 0..count {
                            unsafe { *pointer.cast::<i32>().add(i) = *cast_source.add(i) as i32 };
                        }
                    } else {
                        for i in 0..count {
                            unsafe { *pointer.cast::<isize>().add(i) = *cast_source.add(i) };
                        }
                    }
                }
            }
            let step = apply!(0).step;
            apply!(
                2,
                add(step, if operation == 2 { 1 } else { count as isize }),
                0
            );
        }
        5 => {
            apply!(8, add(a, 1), 0);
            let s = apply!(0);
            if a < 0 || a >= s.length {
                return 0;
            }
            apply!(7, a, b);
        }
        6 => {
            let s = apply!(0);
            if s.delta != 0 {
                if a >= s.step {
                    apply!(8, a, 0);
                    let delta = apply!(0).delta;
                    apply!(3, add(delta, b), 0);
                } else if a >= s.step.wrapping_sub(s.length / 10) {
                    apply!(9, a, 0);
                    let delta = apply!(0).delta;
                    apply!(3, add(delta, b), 0);
                } else {
                    apply!(8, s.value, 0);
                    apply!(2, a, 0);
                    apply!(3, b, 0);
                }
            } else {
                apply!(2, a, 0);
                apply!(3, b, 0);
            }
        }
        7 => {
            if a > apply!(0).step {
                apply!(8, a, 0);
            }
            let step = apply!(0).step;
            apply!(2, sub(step, 1), 0);
            apply!(10, a, 0);
        }
        8 => {
            let s = apply!(0);
            if a < 0 || a >= s.length {
                return 0;
            }
            let value = apply!(11, a, 0).value;
            return if a > s.step {
                add(value, s.delta)
            } else {
                value
            };
        }
        9 => {
            let s = apply!(0);
            if s.length <= 1 {
                return 0;
            }
            let last = apply!(17, s.value, 0).value;
            if a >= last {
                return sub(s.value, 1);
            }
            let mut lower = 0;
            let mut upper = s.value;
            loop {
                let middle = add(add(upper, lower), 1) / 2;
                let raw = apply!(12, middle, 0).value;
                let current = apply!(0);
                let pos = if middle > current.step {
                    add(raw, current.delta)
                } else {
                    raw
                };
                if a < pos {
                    upper = sub(middle, 1);
                } else {
                    lower = middle;
                }
                if lower >= upper {
                    break;
                }
            }
            return lower;
        }
        10 | 11 => {
            if operation == 10 {
                apply!(13);
                apply!(2, 0, 0);
                apply!(3, 0, 0);
            }
            apply!(4, 0, 0);
            apply!(4, 1, 0);
        }
        12 => {
            let s = apply!(0);
            let length = apply!(17, s.value, 0).value;
            if length < 0 {
                return 1;
            }
            if s.value < 1 {
                return 2;
            }
            if length == 0 {
                if apply!(17, 0, 0).value != 0 || apply!(17, 1, 0).value != 0 {
                    return 3;
                }
            } else {
                for partition in 0..s.value {
                    let pos = apply!(17, partition, 0).value;
                    let next = apply!(17, add(partition, 1), 0).value;
                    if pos > next {
                        return 4;
                    }
                    if pos == next {
                        return 5;
                    }
                }
            }
        }
        _ => {}
    }
    0
}
