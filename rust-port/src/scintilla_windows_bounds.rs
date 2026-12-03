//! Windows update-region containment, including region allocation failures.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32) -> i32;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_bounds(owner: *mut c_void, native: Native) -> bool {
    let call = |op| unsafe { native(owner, op) };
    let mut contains = true;
    if call(0) == 0 {
        if call(1) == 0 {
            contains = false;
        } else if call(2) != 0 && call(3) != 0 {
            if call(4) != 0 {
                if call(5) != 1 {
                    contains = false;
                }
                call(6);
            }
            call(7);
        }
    }
    contains
}
