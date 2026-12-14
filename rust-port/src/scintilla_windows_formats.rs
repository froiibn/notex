//! Clipboard/drag FORMATETC validation, enumeration and drag completion policy.
pub(crate) extern "C" fn notex_windows_drag_continue(escape: i32, keys: u32) -> i32 {
    if escape != 0 {
        0x40101
    } else if keys & 1 == 0 {
        0x40100
    } else {
        0
    }
}
