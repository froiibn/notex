//! IMContext buffer lengths, window geometry, font and notify policies.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize, b: isize) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, op, a, b, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_im_buffer(owner: *mut c_void, native: Native, text: bool) {
    let Some(bytes) = (unsafe { call(owner, native, 0, 0, 0) }) else {
        return;
    };
    let count = if text {
        (bytes as i32 / 2) as isize
    } else {
        bytes
    };
    let op = if text { 3 } else { 1 };
    if unsafe { call(owner, native, op, count, 0) }.is_none() {
        return;
    }
    unsafe { call(owner, native, if text { 4 } else { 2 }, 0, 0) };
}
#[unsafe(no_mangle)]
extern "C" fn notex_windows_im_character_length(bytes: i32) -> i32 {
    ((bytes as usize) / 2) as i32
}
#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[repr(C)]
struct Composition {
    style: u32,
    point: Point,
    area: Rect,
}
#[repr(C)]
struct Candidate {
    index: u32,
    style: u32,
    point: Point,
    area: Rect,
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_im_composition_form(output: *mut Composition, x: f64, y: f64) {
    unsafe {
        output.write(Composition {
            style: 2,
            point: Point {
                x: x as i32,
                y: y as i32,
            },
            area: Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
        })
    };
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_im_candidate_form(
    output: *mut Candidate,
    x: f64,
    y: f64,
    left: f64,
    right: f64,
    height: i32,
) {
    unsafe {
        output.write(Candidate {
            index: 0,
            style: 128,
            point: Point {
                x: x as i32,
                y: (y + (height / 4).max(4) as f64) as i32,
            },
            area: Rect {
                left: left as i32,
                top: y as i32,
                right: right as i32,
                bottom: (y + height as f64) as i32,
            },
        })
    };
}
#[unsafe(no_mangle)]
extern "C" fn notex_windows_im_notify(complete: bool) -> u32 {
    if complete { 1 } else { 4 }
}
#[repr(C)]
struct Font {
    height: i32,
    width: i32,
    escapement: i32,
    orientation: i32,
    weight: i32,
    italic: u8,
    underline: u8,
    strikeout: u8,
    charset: u8,
    output_precision: u8,
    clip_precision: u8,
    quality: u8,
    pitch: u8,
    face: [u16; 32],
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_im_font(owner: *mut c_void, native: Native, font: *mut Font) {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b) } {
                Some(v) => v,
                None => return,
            }
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    let size = apply!(10) as i32;
    let zoom = apply!(11) as i32;
    let zoomed = size.wrapping_add(zoom.wrapping_mul(100)).max(200);
    let height = (apply!(12, zoomed as isize, 7200) as i32).wrapping_neg();
    unsafe { std::ptr::addr_of_mut!((*font).height).write(height) };
    let weight = apply!(13) as i32;
    unsafe { std::ptr::addr_of_mut!((*font).weight).write(weight) };
    let italic = apply!(14) != 0;
    unsafe {
        std::ptr::addr_of_mut!((*font).italic).write(u8::from(italic));
        std::ptr::addr_of_mut!((*font).charset).write(1);
        std::ptr::addr_of_mut!((*font).face[0]).write(0)
    };
    if apply!(15) != 0 {
        apply!(16, 32, 0);
    }
}
