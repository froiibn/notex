//! Windows wheel remainder accumulation, including signed 16-bit wheel messages.
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_wheel_accumulate(delta: *mut i32, wparam: usize) -> bool {
    let step = ((wparam >> 16) as u16) as i16 as i32;
    let value = unsafe { delta.read() }.wrapping_sub(step);
    unsafe { delta.write(value) };
    value.wrapping_abs() >= 120
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_wheel_actions(delta: *mut i32) -> i32 {
    let value = unsafe { delta.read() };
    unsafe { delta.write(value % 120) };
    value / 120
}
