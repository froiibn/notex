//! Document watcher identity, registration and synchronous notification sequencing.
//! Native callbacks retain vector ownership and virtual-call ABI. No exclusive
//! Rust references survive a callback, including calls that reenter Document.
use std::ffi::c_void;
#[repr(C)]
struct Reply {
    count: usize,
    watcher: *mut c_void,
    user: *mut c_void,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, usize, i32, *mut Reply) -> bool;
unsafe fn call(
    owner: *mut c_void,
    native: Native,
    op: i32,
    index: usize,
    kind: i32,
) -> Option<Reply> {
    let mut reply = Reply {
        count: 0,
        watcher: std::ptr::null_mut(),
        user: std::ptr::null_mut(),
    };
    unsafe { native(owner, op, index, kind, &mut reply) }.then_some(reply)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_watch_change(
    owner: *mut c_void,
    native: Native,
    watcher: *mut c_void,
    user: *mut c_void,
    remove: bool,
) -> bool {
    let Some(size) = (unsafe { call(owner, native, 0, 0, 0) }) else {
        return false;
    };
    for index in 0..size.count {
        let Some(pair) = (unsafe { call(owner, native, 1, index, 0) }) else {
            return false;
        };
        if pair.watcher == watcher && pair.user == user {
            return remove && unsafe { call(owner, native, 3, index, 0) }.is_some();
        }
    }
    !remove && unsafe { call(owner, native, 2, 0, 0) }.is_some()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_watch_notify(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    insert: bool,
    delete: bool,
) {
    if kind == 3 {
        let op = if insert {
            4
        } else if delete {
            5
        } else {
            0
        };
        if op != 0 && unsafe { call(owner, native, op, 0, kind) }.is_none() {
            return;
        }
    }
    let Some(size) = (unsafe { call(owner, native, 0, 0, kind) }) else {
        return;
    };
    for index in 0..size.count {
        if unsafe { call(owner, native, 10, index, kind) }.is_none() {
            return;
        }
    }
}
