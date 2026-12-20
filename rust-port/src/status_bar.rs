use std::cell::Cell;
use std::io;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND};
use windows_sys::Win32::UI::Controls::{
    CCS_NOPARENTALIGN, CCS_NORESIZE, SB_SETPARTS, SB_SETTEXTW, SBARS_TOOLTIPS, STATUSCLASSNAMEW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, SendMessageW, WS_CHILD, WS_CLIPSIBLINGS, WS_VISIBLE,
};

pub const DOCUMENT_TYPE: usize = 0;
pub const DOCUMENT_SIZE: usize = 1;
pub const CARET_POSITION: usize = 2;
/// Word wrap on or off, which a click toggles. After the original's six parts, so
/// those keep their indexes.
pub const WORD_WRAP: usize = 6;
pub const PARTS: usize = 7;

pub struct StatusBar {
    hwnd: HWND,
    width: Cell<i32>,
    baseline: [String; PARTS],
}

impl StatusBar {
    pub fn create(owner: HWND, instance: HINSTANCE) -> io::Result<Self> {
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                STATUSCLASSNAMEW,
                null(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_CLIPSIBLINGS
                    | SBARS_TOOLTIPS
                    | CCS_NOPARENTALIGN as u32
                    | CCS_NORESIZE as u32,
                0,
                0,
                0,
                0,
                owner,
                null_mut(),
                instance,
                null(),
            )
        };
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }
        let bar = Self {
            hwnd,
            width: Cell::new(-1),
            baseline: Default::default(),
        };
        bar.size_parts(0);
        Ok(bar)
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn size_parts(&self, width: i32) {
        if self.width.replace(width) == width {
            return;
        }
        let edges = [14, 33, 51, 60, 73, 88, 100];
        let mut parts = edges.map(|edge| (i64::from(width) * edge / 100) as i32);
        parts[PARTS - 1] = -1;
        unsafe {
            SendMessageW(self.hwnd, SB_SETPARTS, PARTS, parts.as_ptr() as isize);
        }
    }

    pub fn update(&mut self, values: [String; PARTS]) {
        for (index, value) in values.into_iter().enumerate() {
            if self.baseline[index] != value {
                let text: Vec<_> = value.encode_utf16().chain([0]).collect();
                self.set_text(index, &text);
                self.baseline[index] = value;
            }
        }
    }

    pub fn set_text(&self, index: usize, text: &[u16]) -> bool {
        index < PARTS
            && text.last() == Some(&0)
            && unsafe { SendMessageW(self.hwnd, SB_SETTEXTW, index, text.as_ptr() as isize) } != 0
    }
}
