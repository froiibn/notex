use windows_sys::{
    Win32::{
        Foundation::{HWND, RECT},
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

use crate::{dark_mode::Theme, workbench::Palette};

const APPEARANCE: *const u16 = w!("notex.ResizeDividerAppearance");

pub fn set_appearance(owner: HWND, theme: &Theme) {
    let mode = 4 | usize::from(theme.dark()) | (usize::from(theme.high_contrast()) << 1);
    unsafe { SetPropW(owner, APPEARANCE, mode as _) };
}

pub fn clear_appearance(owner: HWND) {
    unsafe { RemovePropW(owner, APPEARANCE) };
}

pub fn appearance(owner: HWND) -> Palette {
    let mode = unsafe { GetPropW(owner, APPEARANCE) } as usize;
    Palette::appearance(mode & 1 != 0, mode & 2 != 0)
}

pub fn line(mut bounds: RECT, horizontal: bool) -> RECT {
    if horizontal && bounds.bottom > bounds.top {
        bounds.top += (bounds.bottom - bounds.top) / 2;
        bounds.bottom = bounds.top + 1;
    } else if !horizontal && bounds.right > bounds.left {
        bounds.left += (bounds.right - bounds.left) / 2;
        bounds.right = bounds.left + 1;
    }
    bounds
}
