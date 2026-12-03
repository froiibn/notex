//! View configuration policy. Native adapters only store fields and own resources.
#[repr(C)]
pub struct PrintDefaults {
    magnification: i32,
    colour: i32,
    wrap: i32,
}

#[repr(C)]
pub struct EditDefaults {
    minimum: i32,
    overstrike: u32,
    buffered: u32,
    phases: i32,
    width: i32,
    blink: u32,
    visible: u32,
    ime: u32,
    cache_level: i32,
    threads: u32,
    arrow_height: i32,
    reserved: u32,
    cache_size: usize,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_print_defaults(out: *mut PrintDefaults) {
    unsafe { out.write(PrintDefaults { magnification: 0, colour: 0, wrap: 1 }) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_edit_defaults(out: *mut EditDefaults, cache_size: usize) {
    unsafe {
        out.write(EditDefaults {
            minimum: 2, overstrike: 1, buffered: 1, phases: 1, width: 0,
            blink: 1, visible: 1, ime: 0, cache_level: 1, threads: 1,
            arrow_height: 4, reserved: 0, cache_size,
        });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_view_optional_colour(enabled: usize, rgb: isize, out: *mut u32) -> bool {
    if enabled == 0 { return false; }
    unsafe { out.write((rgb as u32 & 0x00ff_ffff) | 0xff00_0000) };
    true
}
