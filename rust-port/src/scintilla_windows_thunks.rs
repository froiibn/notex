//! Windows object association and call-tip dispatch, including catch/suppression scopes.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, op, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_thunk(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    message: u32,
) -> isize {
    macro_rules! apply {
        ($op:expr) => {
            match unsafe { call(owner, native, $op) } {
                Some(value) => value,
                None => return 0,
            }
        };
    }
    match kind {
        0 => {
            if apply!(0) == 0 {
                if message == 1 {
                    let attempt = || unsafe {
                        call(owner, native, 1)?;
                        call(owner, native, 2)?;
                        call(owner, native, 3)?;
                        call(owner, native, 4)
                    };
                    if let Some(result) = attempt() {
                        return result;
                    }
                    apply!(5);
                }
                return apply!(6);
            }
            if message == 0x82 {
                if unsafe { call(owner, native, 7) }.is_some() {
                    unsafe { call(owner, native, 8) };
                }
                apply!(5);
                apply!(9);
                return apply!(6);
            }
            apply!(4)
        }
        1 => {
            if apply!(0) == 0 {
                if message == 1 {
                    apply!(10);
                    0
                } else {
                    apply!(6)
                }
            } else {
                apply!(11)
            }
        }
        2 => {
            let result = (|| -> Option<Option<isize>> {
                match message {
                    0x82 => {
                        unsafe { call(owner, native, 9) }?;
                    }
                    0xf => {
                        unsafe { call(owner, native, 13) }?;
                        return Some(Some(0));
                    }
                    0xa1 | 0xa3 => {
                        unsafe { call(owner, native, 14) }?;
                        unsafe { call(owner, native, 15) }?;
                        unsafe { call(owner, native, 16) }?;
                        return Some(Some(0));
                    }
                    0x201 => {
                        unsafe { call(owner, native, 17) }?;
                        unsafe { call(owner, native, 16) }?;
                        return Some(Some(0));
                    }
                    0x20 => {
                        unsafe { call(owner, native, 18) }?;
                        return Some(Some(0));
                    }
                    0x84 => return Some(Some(2)),
                    _ => {}
                }
                Some(None)
            })();
            match result {
                Some(Some(value)) => return value,
                None => {
                    apply!(19);
                    apply!(5);
                }
                Some(None) => {}
            }
            apply!(6)
        }
        _ => 0,
    }
}
