//! Windows editor dispatch, DPI/cursor/timer policies and native failure status.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, *mut isize) -> bool;
#[unsafe(no_mangle)]
extern "C" fn notex_windows_wnd_status(class: i32, status: i32) -> i32 {
    match class {
        0 => 2,
        1 => status,
        _ => 1,
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_wnd_proc(
    owner: *mut c_void,
    native: Native,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    macro_rules! apply {
        ($op:expr,$a:expr) => {{
            let mut reply = 0;
            if !unsafe { native(owner, $op, $a, &mut reply) } {
                return 0;
            }
            reply
        }};
        ($op:expr) => {
            apply!($op, 0)
        };
    }
    match message {
        1 => {
            apply!(0);
            apply!(1);
            apply!(2);
            apply!(3);
        }
        0x111 => {
            apply!(4, (wparam & 0xffff) as isize);
        }
        0xf => return apply!(5),
        0x318 => {
            if apply!(6) == 0 {
                return apply!(7);
            }
            apply!(8);
        }
        0x115 => {
            apply!(9);
        }
        0x114 => {
            apply!(10);
        }
        5 => {
            apply!(11);
        }
        0x113 => {
            if wparam == 2 && apply!(12) != 0 {
                apply!(13);
            } else {
                apply!(14, wparam.wrapping_sub(3) as i32 as isize);
            }
        }
        5001 | 5002 => return apply!(15),
        0x24 => return apply!(7),
        0x201 | 0x202 | 0x204 | 0x200 | 0x2a3 | 0x20a | 0x20e => return apply!(16),
        0x20 => {
            if (lparam as usize & 0xffff) != 1 {
                return apply!(7);
            }
            if apply!(17) == 0 && apply!(18) != 0 {
                apply!(19);
                apply!(20);
            }
            return 1;
        }
        0x104 | 0x100 | 0x101 | 0x102 | 0x109 => return apply!(21),
        0x1a => {
            if apply!(45) != 0 && apply!(22) != 0 {
                apply!(23, 1);
            }
            apply!(1);
            apply!(2);
            apply!(24);
        }
        0x87 => return 12,
        7 | 8 => return apply!(25),
        0x15 => {
            apply!(1);
            apply!(26);
        }
        0x2e0 => {
            apply!(27, ((wparam >> 16) & 0xffff) as isize);
            apply!(28);
            apply!(24);
        }
        0x2e3 => {
            let dpi = apply!(29);
            if apply!(30) != dpi {
                apply!(27, dpi);
                apply!(28);
                apply!(24);
            }
        }
        0x7b => return apply!(31),
        0x14 => return 1,
        0xb => {
            apply!(7);
            if wparam != 0 {
                apply!(32);
                apply!(33);
                apply!(34);
            }
            return 0;
        }
        0x215 => {
            apply!(35);
            return 0;
        }
        3 | 0x21 | 0x84 | 0x83 | 0xa0 | 0xa1 | 0x112 | 0x46 => return apply!(7),
        0x85 | 0x47 => {
            if apply!(45) != 0 && apply!(22) != 0 && apply!(23, 0) != 0 {
                apply!(28);
                apply!(36);
                apply!(37);
            }
            return apply!(7);
        }
        0xe => return apply!(38),
        0xd => return apply!(39),
        0x51 | 0x50 | 0x290 | 0x288 | 0x10d | 0x10e | 0x10f | 0x281 | 0x282 => return apply!(40),
        0xc9 | 0x436 | 0xb0 | 0x434 | 0xb1 | 0x437 => return apply!(41),
        _ => {}
    }
    let mapped = apply!(42) as u32;
    match mapped {
        2184 | 2772 | 2185 | 2400 | 2630 | 2709 | 2447 | 2449 => apply!(43),
        5000 if apply!(46) != 0 => apply!(43),
        _ => apply!(44),
    }
}
