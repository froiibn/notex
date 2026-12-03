//! Thread scheduling control; native callbacks own std::async and future objects.
use core::ffi::c_void;
type Call = unsafe extern "C" fn(*mut c_void, u32, usize) -> bool;
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_run_threads(context: *mut c_void, threads: usize, call: Call) -> bool {
    if threads <= 1 { return unsafe { call(context, 0, 0) }; }
    if !unsafe { call(context, 1, threads) } { return false; }
    for index in 0..threads {
        if !unsafe { call(context, 2, index) } { return false; }
    }
    for index in 0..threads {
        if !unsafe { call(context, 3, index) } { return false; }
    }
    true
}
