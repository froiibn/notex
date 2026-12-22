use std::ptr::null_mut;

use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, WPARAM},
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETVERSION,
                NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, NOTIFYICONDATAW_0,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

pub const CALLBACK_MESSAGE: u32 = WM_APP + 4;

const ICON_ID: u16 = 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    None,
    Minimize,
    Close,
    MinimizeAndClose,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Action {
    Restore = 1,
    New = 2,
    NewAndPaste = 3,
    Open = 4,
    FindInFiles = 5,
    CloseIcon = 6,
}

pub struct Tray {
    window: HWND,
    mode: Mode,
    prelaunch: bool,
    hidden: bool,
    startup_show: Option<i32>,
    added: bool,
    version_4: bool,
    taskbar_created: u32,
}

impl Tray {
    pub fn new(window: HWND, prelaunch: bool, mode: Mode) -> Self {
        Self {
            window,
            mode,
            prelaunch,
            hidden: false,
            startup_show: None,
            added: false,
            version_4: false,
            taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
        }
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    pub fn start(&mut self, show: i32) -> bool {
        if self.prelaunch && self.hide() {
            self.startup_show = Some(show);
            true
        } else {
            false
        }
    }

    pub fn startup_maximized(&self) -> bool {
        self.startup_show == Some(SW_SHOWMAXIMIZED)
    }

    pub fn system_command(&mut self, command: WPARAM) -> bool {
        let hide = match (command & 0xfff0) as u32 {
            SC_MINIMIZE => {
                self.prelaunch || matches!(self.mode, Mode::Minimize | Mode::MinimizeAndClose)
            }
            SC_CLOSE => matches!(self.mode, Mode::Close | Mode::MinimizeAndClose),
            _ => false,
        };
        hide && self.hide()
    }

    pub fn close_requested(&mut self) -> bool {
        self.prelaunch && self.hide()
    }

    pub fn restore(&mut self) -> bool {
        if !self.hidden {
            return false;
        }
        self.hidden = false;
        unsafe {
            ShowWindow(
                self.window,
                self.startup_show.take().unwrap_or_else(|| {
                    if IsIconic(self.window) != 0 {
                        SW_RESTORE
                    } else {
                        SW_SHOW
                    }
                }),
            );
            ShowOwnedPopups(self.window, 1);
            SetForegroundWindow(self.window);
        }
        if !self.prelaunch {
            self.remove();
        }
        true
    }

    pub fn close_icon(&mut self) -> bool {
        self.prelaunch = false;
        self.remove();
        // A real close can be canceled at an unsaved-document prompt. Make
        // the editor available before closing its only notification icon.
        self.restore()
    }

    pub fn shell_message(&mut self, message: u32) -> bool {
        if self.taskbar_created == 0 || message != self.taskbar_created {
            return false;
        }
        if self.added {
            self.remove();
            if !self.add() {
                self.restore();
            }
        }
        true
    }

    pub fn callback(&self, wparam: WPARAM, lparam: LPARAM) -> Option<Action> {
        if !self.added {
            return None;
        }
        let (id, event) = if self.version_4 {
            ((lparam as u32) >> 16, lparam as u32 & 0xffff)
        } else {
            (wparam as u32, lparam as u32)
        };
        if id != u32::from(ICON_ID) {
            return None;
        }
        match event {
            NIN_SELECT | NIN_KEYSELECT | WM_LBUTTONUP => Some(Action::Restore),
            WM_MBUTTONUP => Some(Action::NewAndPaste),
            WM_CONTEXTMENU if self.version_4 => {
                let point = POINT {
                    x: i32::from(wparam as i16),
                    y: i32::from((wparam >> 16) as i16),
                };
                self.popup(Some(point))
            }
            WM_RBUTTONUP if !self.version_4 => self.popup(None),
            _ => None,
        }
    }

    pub fn remove(&mut self) {
        if self.added {
            unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data()) };
            self.added = false;
        }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: u32::from(ICON_ID),
            ..Default::default()
        }
    }

    fn add(&mut self) -> bool {
        if self.added {
            return true;
        }
        let mut data = self.data();
        let mut tip = [0; 128];
        for (slot, unit) in tip.iter_mut().zip("NoteX".encode_utf16()) {
            *slot = unit;
        }
        let icon = crate::svg_icons::brand_handle(crate::dpi::scale(16, crate::dpi::window_dpi(self.window)));
        data.hIcon = if icon.is_null() {
            unsafe { LoadIconW(null_mut(), IDI_APPLICATION) }
        } else {
            icon
        };
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = CALLBACK_MESSAGE;
        data.szTip = tip;
        if unsafe { Shell_NotifyIconW(NIM_ADD, &data) } == 0 {
            return false;
        }
        self.added = true;
        data.Anonymous = NOTIFYICONDATAW_0 {
            uVersion: NOTIFYICON_VERSION_4,
        };
        self.version_4 = unsafe { Shell_NotifyIconW(NIM_SETVERSION, &data) } != 0;
        true
    }

    fn hide(&mut self) -> bool {
        if self.hidden {
            return true;
        }
        if !self.add() {
            return false;
        }
        self.hidden = true;
        unsafe {
            ShowOwnedPopups(self.window, 0);
            ShowWindow(self.window, SW_HIDE);
        }
        true
    }

    fn popup(&self, point: Option<POINT>) -> Option<Action> {
        let mut point = point.unwrap_or(POINT { x: -1, y: -1 });
        if point.x == -1 && point.y == -1 && unsafe { GetCursorPos(&mut point) } == 0 {
            return None;
        }
        let menu = crate::dark_mode::create_popup_menu();
        if menu.is_null() {
            return None;
        }
        let command = unsafe {
            AppendMenuW(menu, MF_STRING, Action::Restore as usize, w!("Activate"));
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(menu, MF_STRING, Action::New as usize, w!("New"));
            AppendMenuW(
                menu,
                MF_STRING,
                Action::NewAndPaste as usize,
                w!("New and Paste"),
            );
            AppendMenuW(menu, MF_STRING, Action::Open as usize, w!("Open..."));
            AppendMenuW(
                menu,
                MF_STRING,
                Action::FindInFiles as usize,
                w!("Find in Files..."),
            );
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(
                menu,
                MF_STRING,
                Action::CloseIcon as usize,
                w!("Close Tray Icon"),
            );
            SetMenuDefaultItem(menu, Action::Restore as u32, 0);
            SetForegroundWindow(self.window);
            crate::ui_text::translate_menu(menu);
            let command = TrackPopupMenuEx(
                menu,
                TPM_LEFTALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                point.x,
                point.y,
                self.window,
                null_mut(),
            );
            PostMessageW(self.window, WM_NULL, 0, 0);
            DestroyMenu(menu);
            command as u32
        };
        match command {
            id if id == Action::Restore as u32 => Some(Action::Restore),
            id if id == Action::New as u32 => Some(Action::New),
            id if id == Action::NewAndPaste as u32 => Some(Action::NewAndPaste),
            id if id == Action::Open as u32 => Some(Action::Open),
            id if id == Action::FindInFiles as u32 => Some(Action::FindInFiles),
            id if id == Action::CloseIcon as u32 => Some(Action::CloseIcon),
            _ => None,
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.remove();
    }
}
