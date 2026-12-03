//! Native buffer-window traversal for the already migrated column scalar scan.
use std::ffi::c_void;
#[repr(C)]
struct Scan {
    consumed: usize,
    column: isize,
}
unsafe extern "C" {
    fn notex_document_columns(
        page: i32,
        pointer: *const u8,
        available: usize,
        limit: usize,
        remaining: usize,
        column: isize,
        tab_size: isize,
        goal: isize,
    ) -> Scan;
}
type Read = unsafe extern "C" fn(*const c_void, *mut u8, isize, isize);
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_column_line(
    owner: *const c_void,
    read: Read,
    page: i32,
    mut start: isize,
    end: isize,
    length: isize,
    tab_size: isize,
    goal: isize,
) -> isize {
    let measuring = goal == -1;
    let mut column = 0;
    let mut bytes = std::mem::MaybeUninit::<[u8; 4099]>::uninit();
    while start < end && (measuring || column < goal) {
        let remaining = end.wrapping_sub(start);
        let limit = remaining.min(4096);
        let available = length.wrapping_sub(start).min(limit.wrapping_add(3));
        unsafe { read(owner, bytes.as_mut_ptr().cast(), start, available) };
        let scanned = unsafe {
            notex_document_columns(
                page,
                bytes.as_ptr().cast(),
                available as usize,
                limit as usize,
                remaining as usize,
                column,
                tab_size,
                goal,
            )
        };
        start = start.wrapping_add(scanned.consumed as isize);
        column = scanned.column;
        if scanned.consumed < (limit as usize) {
            break;
        }
    }
    if measuring { column } else { start }
}
