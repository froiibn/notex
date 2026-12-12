//! Clipboard/drag FORMATETC validation, enumeration and drag completion policy.
use std::ffi::c_void;
#[repr(C)]
struct Format {
    id: u16,
    device: *mut c_void,
    aspect: u32,
    index: i32,
    medium: u32,
}
unsafe fn valid(format: *const Format) -> bool {
    unsafe {
        (*format).device.is_null()
            && (*format).aspect & 1 != 0
            && (*format).index == -1
            && (*format).medium & 1 != 0
    }
}
unsafe fn fill(output: *mut Format, id: u16) {
    unsafe {
        std::ptr::addr_of_mut!((*output).id).write(id);
        std::ptr::addr_of_mut!((*output).device).write(std::ptr::null_mut());
        std::ptr::addr_of_mut!((*output).aspect).write(1);
        std::ptr::addr_of_mut!((*output).index).write(-1);
        std::ptr::addr_of_mut!((*output).medium).write(1);
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_format_valid(format: *const Format) -> bool {
    unsafe { valid(format) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_format_supported(format: *const Format) -> bool {
    unsafe { (*format).id == 13 && valid(format) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_format_query(rectangular: bool, format: *const Format) -> i32 {
    if (rectangular && unsafe { valid(format) }) || unsafe { (*format).id == 13 && valid(format) } {
        0
    } else {
        1
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_format_fill(output: *mut Format, id: u16) {
    unsafe { fill(output, id) };
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_format_next(
    formats: *const u16,
    length: usize,
    position: *mut u32,
    requested: u32,
    output: *mut Format,
    fetched: *mut u32,
) -> i32 {
    if output.is_null() {
        return 0x80004003u32 as i32;
    }
    let mut put = 0u32;
    while (unsafe { *position } as usize) < length && put < requested {
        let index = unsafe { *position } as usize;
        unsafe {
            fill(output.add(put as usize), *formats.add(index));
            *position = (*position).wrapping_add(1)
        };
        put = put.wrapping_add(1);
    }
    if !fetched.is_null() {
        unsafe { *fetched = put };
    }
    if put != 0 { 0 } else { 1 }
}
#[unsafe(no_mangle)]
extern "C" fn notex_windows_format_skip(position: u32, count: u32) -> u32 {
    position.wrapping_add(count)
}
#[unsafe(no_mangle)]
pub(crate) extern "C" fn notex_windows_drag_continue(escape: i32, keys: u32) -> i32 {
    if escape != 0 {
        0x40101
    } else if keys & 1 == 0 {
        0x40100
    } else {
        0
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_windows_rectangular_format(rectangular: bool, id: u16, column: u16) -> bool {
    rectangular && id == column
}
