//! Windows pointer, context-menu and mouse configuration decisions.
pub(crate) extern "C" fn notex_windows_mouse_modifiers(flags: usize, alt: bool) -> i32 {
    i32::from(flags & 4 != 0) | (i32::from(flags & 8 != 0) << 1) | (i32::from(alt) << 2)
}
