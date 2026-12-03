use std::sync::atomic::{AtomicU64, Ordering};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetDlgItem, MSG};

use crate::search::result_listbox;

pub const FOCUS: u16 = 43045;
pub const NEXT: u16 = 43046;
pub const PREVIOUS: u16 = 43047;

static ORDER: AtomicU64 = AtomicU64::new(1);

pub fn next_order() -> u64 {
    ORDER.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy)]
pub struct List {
    control: HWND,
    pub order: u64,
}

impl List {
    pub fn new(dialog: HWND, control: u16, order: u64) -> Option<Self> {
        if order == 0 || dialog.is_null() {
            return None;
        }
        let control = unsafe { GetDlgItem(dialog, i32::from(control)) };
        (!control.is_null()).then_some(Self { control, order })
    }

    pub fn select_all(self) {
        result_listbox::select_all(self.control);
    }

    pub fn owns_control(self, window: HWND) -> bool {
        self.control == window
    }

    pub fn shortcut(self, message: &MSG) -> Option<u16> {
        result_listbox::shortcut(message, self.control)
    }
}
