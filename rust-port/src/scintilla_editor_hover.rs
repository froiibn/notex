//! Margin hit testing and hotspot/dynamic-indicator state/invalidation policy.
use std::ffi::c_void;
#[repr(C)]
#[derive(Default)]
struct Reply {
    value: isize,
    first: isize,
    second: isize,
    real: [f64; 4],
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut Reply) -> bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_hover(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    parameter: isize,
    x: f64,
    y: f64,
) -> isize {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {{
            let mut reply = Reply::default();
            if !unsafe { native(owner, $op, $a, $b, &mut reply) } {
                return 0;
            }
            reply
        }};
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    match kind {
        0 => {
            if apply!(0).value <= 0 {
                return 0;
            }
            let rectangle = apply!(1);
            let widths = apply!(2);
            let right = (widths.first as i32).wrapping_sub(widths.second as i32) as f64;
            let left = (widths.first as i32).wrapping_sub(widths.value as i32) as f64;
            let origin = apply!(3).real[0];
            let top = rectangle.real[1] + (-origin);
            let bottom = rectangle.real[3] + (-origin);
            isize::from(x >= left + 0.0 && x + 1.0 <= right + 0.0 && y >= top && y + 1.0 <= bottom)
        }
        1 => {
            let count = apply!(4).value;
            let mut start = 0i32;
            for index in 0..count {
                let margin = apply!(5, index, 0);
                let end = start.wrapping_add(margin.value as i32);
                if x >= start as f64 && x < end as f64 {
                    return margin.first;
                }
                start = end;
            }
            7
        }
        2 => {
            let position = apply!(7, 1, 0).value;
            if position == -1 {
                0
            } else {
                apply!(6, position, 0).value
            }
        }
        3 => {
            let previous = apply!(9).value;
            apply!(10, -1, 0);
            if apply!(8).value == 0 {
                return 0;
            }
            if parameter != -1 {
                apply!(11);
                while apply!(12).value != 0 {
                    let indicator = apply!(13).value;
                    if apply!(14, indicator, 0).value != 0 {
                        let indicator = apply!(13).value;
                        if apply!(15, indicator, parameter).value != 0 {
                            apply!(10, parameter, 0);
                        }
                    }
                    apply!(16);
                }
            }
            if previous != apply!(9).value {
                apply!(17);
            }
            0
        }
        4 => {
            let position = if apply!(8).value == 0 {
                -1
            } else {
                apply!(7, 1, 0).value
            };
            apply!(18, position, 0);
            0
        }
        5 => {
            let range = apply!(19);
            if range.first != range.second {
                apply!(20);
            }
            apply!(21);
            0
        }
        6 => {
            apply!(7, 0, 0);
            let next = apply!(22);
            let current = apply!(19);
            if next.first != current.first || next.second != current.second {
                if current.first != current.second {
                    apply!(20);
                }
                apply!(23);
                apply!(20);
            }
            0
        }
        _ => 0,
    }
}
