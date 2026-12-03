//! Stream scheduling and accumulation for aligned Scintilla document counts.
//! Native code only copies each requested storage range into the Rust window.
use std::ffi::{c_int, c_void};

#[repr(C)]
struct Counts {
    consumed: usize,
    characters: usize,
    utf16: usize,
}

unsafe extern "C" {
    fn notex_document_count(
        page: c_int,
        bytes: *const u8,
        available: usize,
        limit: usize,
    ) -> Counts;
}

type Read = unsafe extern "C" fn(*const c_void, *mut u8, isize, isize);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_document_count_stream(
    context: *const c_void,
    page: c_int,
    mut start: isize,
    end: isize,
    length: isize,
    utf16: bool,
    read: Read,
) -> isize {
    if start >= end {
        return 0;
    }
    if page == 0 {
        return end - start;
    }
    const CHUNK: isize = 4096;
    const LOOKAHEAD: isize = 3;
    let mut bytes = [0; (CHUNK + LOOKAHEAD) as usize];
    let mut count = 0;
    while start < end {
        let limit = (end - start).min(CHUNK);
        let available = (length - start).min(limit + LOOKAHEAD);
        unsafe { read(context, bytes.as_mut_ptr(), start, available) };
        let result = unsafe {
            notex_document_count(page, bytes.as_ptr(), available as usize, limit as usize)
        };
        start += result.consumed as isize;
        count += if utf16 {
            result.utf16
        } else {
            result.characters
        } as isize;
    }
    count
}
