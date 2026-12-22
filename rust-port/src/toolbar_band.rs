use std::io;
use std::mem::size_of;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, POINT, SIZE};
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy)]
pub struct ToolbarBand {
    window: HWND,
    toolbar: HWND,
}

impl ToolbarBand {
    pub fn create(
        owner: HWND,
        instance: HINSTANCE,
        toolbar: HWND,
        height: i32,
    ) -> io::Result<Self> {
        let window = unsafe {
            CreateWindowExW(
                0,
                REBARCLASSNAMEW,
                null(),
                WS_CHILD
                    | WS_CLIPCHILDREN
                    | WS_CLIPSIBLINGS
                    | CCS_NOPARENTALIGN as u32
                    | CCS_NORESIZE as u32
                    | RBS_VARHEIGHT,
                0,
                0,
                0,
                height,
                owner,
                null_mut(),
                instance,
                null(),
            )
        };
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        let band = Self { window, toolbar };
        let width = band.ideal_size().cx.max(0) as u32;
        let info = REBARBANDINFOW {
            cbSize: size_of::<REBARBANDINFOW>() as u32,
            fMask: RBBIM_STYLE | RBBIM_CHILD | RBBIM_CHILDSIZE | RBBIM_IDEALSIZE | RBBIM_SIZE,
            fStyle: RBBS_NOGRIPPER | RBBS_USECHEVRON,
            hwndChild: toolbar,
            cxMinChild: 0,
            cyMinChild: height as u32,
            cx: width,
            cxIdeal: width,
            ..Default::default()
        };
        if band.send(RB_INSERTBANDW, usize::MAX, &info) == 0 {
            unsafe { DestroyWindow(window) };
            return Err(io::Error::other("Could not add the toolbar to its rebar"));
        }
        Ok(band)
    }

    pub fn hwnd(&self) -> HWND {
        self.window
    }

    fn ideal_size(&self) -> SIZE {
        let mut size = SIZE::default();
        self.query(TB_GETMAXSIZE, 0, std::ptr::from_mut(&mut size) as isize);
        size
    }

    pub fn commands(&self, owner: HWND, point: POINT) -> Option<u16> {
        let menu = crate::dark_mode::create_popup_menu();
        if menu.is_null() {
            return None;
        }
        let mut added = false;
        let mut separator = false;
        for index in 0..self.query(TB_BUTTONCOUNT, 0, 0).max(0) as usize {
            let mut button = TBBUTTON::default();
            if self.query(
                TB_GETBUTTON,
                index,
                std::ptr::from_mut(&mut button) as isize,
            ) == 0
                || button.fsState & TBSTATE_HIDDEN as u8 != 0
            {
                continue;
            }
            if button.fsStyle & BTNS_SEP as u8 != 0 {
                separator = added;
                continue;
            }
            let command = button.idCommand as usize;
            let length = self.query(TB_GETBUTTONTEXTW, command, 0);
            if length <= 0 {
                continue;
            }
            let mut label = vec![0_u16; length as usize + 1];
            if self.query(TB_GETBUTTONTEXTW, command, label.as_mut_ptr() as isize) != length {
                continue;
            }
            let mut flags = MF_STRING;
            if button.fsState & TBSTATE_ENABLED as u8 == 0 {
                flags |= MF_GRAYED;
            }
            if button.fsState & TBSTATE_CHECKED as u8 != 0 {
                flags |= MF_CHECKED;
            }
            if separator {
                unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, null()) };
            }
            separator = false;
            added |= unsafe { AppendMenuW(menu, flags, command, label.as_ptr()) } != 0;
        }
        let chosen = if added {
            crate::ui_text::translate_menu(menu);
            unsafe {
                TrackPopupMenuEx(
                    menu,
                    TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                    point.x,
                    point.y,
                    owner,
                    null(),
                )
            }
        } else {
            0
        };
        unsafe { DestroyMenu(menu) };
        u16::try_from(chosen).ok().filter(|&command| command != 0)
    }

    fn send(&self, message: u32, wparam: usize, info: &REBARBANDINFOW) -> isize {
        unsafe {
            SendMessageW(
                self.window,
                message,
                wparam,
                std::ptr::from_ref(info) as isize,
            )
        }
    }

    fn query(&self, message: u32, wparam: usize, lparam: isize) -> isize {
        unsafe { SendMessageW(self.toolbar, message, wparam, lparam) }
    }
}
