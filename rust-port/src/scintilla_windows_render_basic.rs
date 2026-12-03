//! Windows render-target recovery, resizing and full-paint control.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, u32, isize, *mut isize) -> bool;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_render_basic(owner: *mut c_void, native: Native, kind: u32) -> isize {
    let call = |op, argument| {
        let mut value = 0;
        unsafe { native(owner, op, argument, &mut value) }.then_some(value)
    };
    let run = || -> Option<isize> {
        match kind {
            0 => {
                if call(0, 0)? != 0 { return Some(0); }
                call(1, 0)?; call(2, 0)?; call(3, 0)?;
                let result = call(4, 0)?;
                if result < 0 { call(3, 0)?; }
                Some(result)
            }
            1 => {
                if call(0, 0)? == 0 { call(1, 0)?; call(2, 0)?; }
                if call(3, 0)? == 0 { call(4, 0)?; call(5, 0)?; }
                if call(6, 0)? != 0 && call(7, 0)? != 0 {
                    let result = call(8, 0)?;
                    if result < 0 { call(9, result)?; call(1, 0)?; }
                }
                Some(0)
            }
            2 => {
                call(0, 0)?;
                let mut result = call(1, 0)?;
                if (call(2, 0)? != 0 || call(3, 0)? != 0) && call(4, 0)? != 0 {
                    result = call(5, 0)?;
                    if result < 0 { call(6, result)?; }
                }
                if call(7, 0)? != 0 && call(8, 0)? != 0 && call(9, 0)? != 0 && call(10, 0)? != 0 {
                    call(11, 0)?;
                    result = call(12, 0)?;
                    if result >= 0 { result = call(13, 0)?; } else { call(14, result)?; }
                }
                if result < 0 {
                    if call(10, 0)? != 0 { call(15, 0)?; } else { call(16, 0)?; }
                }
                call(17, 0)?;
                Some(0)
            }
            3 => {
                if call(0, 0)? != 0 || call(1, 0)? != 0 {
                    call(2, 0)?; call(3, 0)?; call(4, 0)?;
                } else { call(5, 0)?; }
                Some(0)
            }
            4 => { for op in 0..5 { call(op, 0)?; } Some(0) }
            5 => {
                call(0, 0)?;
                let mut compatible = true;
                for index in [2, 90, 88, 12, 14] {
                    let first = call(1, index)?;
                    let second = call(2, index)?;
                    if first != second { compatible = false; break; }
                }
                call(3, 0)?;
                Some(isize::from(compatible))
            }
            _ => None,
        }
    };
    run().unwrap_or(0)
}
