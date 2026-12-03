use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    io,
    os::windows::ffi::OsStrExt,
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        Foundation::{ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM},
        Graphics::Gdi::{
            COLOR_WINDOW, DEFAULT_GUI_FONT, GetDC, GetMonitorInfoW, GetStockObject,
            GetTextExtentPoint32W, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
            ReleaseDC, SelectObject,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{
                GetFocus, GetKeyState, SetFocus, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_F4,
                VK_LCONTROL, VK_LEFT, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_TAB, VK_UP,
            },
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

const CLASS: *const u16 = w!("notex.DocumentSwitcher");

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Target {
    pub pane: usize,
    pub buffer_id: usize,
}

pub struct Entry {
    pub target: Target,
    pub label: OsString,
}

pub enum Filter {
    Pass,
    Consumed,
    Activate(Target),
}

#[derive(Default)]
pub struct Switcher {
    recent: HashMap<usize, u64>,
    sequence: u64,
    popup: Option<Popup>,
}

struct Popup {
    window: HWND,
    list: HWND,
    previous_focus: HWND,
    entries: Vec<Target>,
}

impl Switcher {
    pub fn remember(&mut self, target: Target) {
        self.sequence += 1;
        self.recent.insert(target.buffer_id, self.sequence);
    }

    pub fn forget(&mut self, buffer_id: usize) {
        self.recent.remove(&buffer_id);
    }

    pub fn open(
        &mut self,
        owner: HWND,
        current: Target,
        mut entries: Vec<Entry>,
        reverse: bool,
    ) -> io::Result<()> {
        if let Some(popup) = self.popup.as_ref()
            && unsafe { IsWindowVisible(popup.window) } != 0
        {
            popup.step(reverse);
            return Ok(());
        }
        self.popup = None;
        if let Some(initial) = self.initial_index(current, &mut entries, reverse) {
            self.popup = Some(Popup::create(owner, entries, initial)?);
        }
        Ok(())
    }

    pub fn immediate_target(
        &mut self,
        current: Target,
        mut entries: Vec<Entry>,
        reverse: bool,
    ) -> Option<Target> {
        let initial = self.initial_index(current, &mut entries, reverse)?;
        Some(entries[initial].target)
    }

    fn initial_index(
        &mut self,
        current: Target,
        entries: &mut [Entry],
        reverse: bool,
    ) -> Option<usize> {
        let live: HashSet<usize> = entries.iter().map(|entry| entry.target.buffer_id).collect();
        self.recent.retain(|buffer, _| live.contains(buffer));
        if entries.len() < 2 {
            return None;
        }
        if !crate::preferences::extra::with_current(|settings| settings.switcher_mru) {
            let current = entries.iter().position(|entry| entry.target == current)?;
            return Some(if reverse { (current + entries.len() - 1) % entries.len() } else { (current + 1) % entries.len() });
        }
        entries.sort_by_key(|entry| {
            (
                entry.target != current,
                std::cmp::Reverse(
                    self.recent
                        .get(&entry.target.buffer_id)
                        .copied()
                        .unwrap_or(0),
                ),
            )
        });
        Some(if reverse { entries.len() - 1 } else { 1 })
    }

    pub fn filter(&mut self, message: &MSG) -> Filter {
        let Some(popup) = self.popup.as_ref() else {
            return Filter::Pass;
        };
        if unsafe { IsWindowVisible(popup.window) } == 0 {
            self.popup = None;
            return Filter::Pass;
        }
        let inside = message.hwnd == popup.window || message.hwnd == popup.list;
        let key = message.wParam as u16;
        match message.message {
            WM_KEYUP if matches!(key, VK_CONTROL | VK_LCONTROL | VK_RCONTROL) => {
                return self.finish(true);
            }
            WM_KEYUP if key == u16::from(b'W') && control_down() => return self.finish(false),
            WM_KEYDOWN => {
                match key {
                    VK_ESCAPE => return self.finish(false),
                    VK_RETURN => return self.finish(true),
                    VK_F4 if control_down() => return self.finish(false),
                    VK_TAB => popup.step(unsafe { GetKeyState(i32::from(VK_SHIFT)) } < 0),
                    VK_UP | VK_LEFT => popup.step(true),
                    VK_DOWN | VK_RIGHT => popup.step(false),
                    _ => {}
                }
                return Filter::Consumed;
            }
            WM_CHAR | WM_KEYUP if inside => return Filter::Consumed,
            WM_MOUSEWHEEL if inside => {
                popup.step((message.wParam >> 16) as i16 > 0);
                return Filter::Consumed;
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN if message.hwnd == popup.list => {
                popup.select_at(message.lParam);
                return Filter::Consumed;
            }
            WM_LBUTTONUP | WM_RBUTTONUP if message.hwnd == popup.list => {
                if popup.select_at(message.lParam) {
                    return self.finish(true);
                }
                return Filter::Consumed;
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_NCLBUTTONDOWN if !inside => {
                self.finish(false);
            }
            _ => {}
        }
        Filter::Pass
    }

    fn finish(&mut self, activate: bool) -> Filter {
        let Some(popup) = self.popup.take() else {
            return Filter::Pass;
        };
        let target = activate.then(|| popup.selected()).flatten();
        let previous_focus = popup.previous_focus;
        drop(popup);
        if unsafe { IsWindow(previous_focus) } != 0 {
            unsafe { SetFocus(previous_focus) };
        }
        target.map_or(Filter::Consumed, Filter::Activate)
    }
}

impl Popup {
    fn create(owner: HWND, entries: Vec<Entry>, initial: usize) -> io::Result<Self> {
        let instance = unsafe { GetModuleHandleW(null()) };
        let class = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(popup_proc),
            hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
            hbrBackground: (COLOR_WINDOW as usize + 1) as _,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if unsafe { RegisterClassW(&class) } == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(ERROR_CLASS_ALREADY_EXISTS as i32) {
                return Err(error);
            }
        }
        let previous_focus = unsafe { GetFocus() };
        let window = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                w!("Switch Document"),
                WS_POPUP | WS_BORDER,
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
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        let mut popup = Self {
            window,
            list: null_mut(),
            previous_focus,
            entries: Vec::with_capacity(entries.len()),
        };
        popup.list = unsafe {
            CreateWindowExW(
                0,
                w!("LISTBOX"),
                null(),
                WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_HSCROLL | LBS_NOINTEGRALHEIGHT as u32,
                0,
                0,
                0,
                0,
                window,
                null_mut(),
                instance,
                null(),
            )
        };
        if popup.list.is_null() {
            return Err(io::Error::last_os_error());
        }
        crate::dark_mode::style_dialog(window);
        let font = unsafe { GetStockObject(DEFAULT_GUI_FONT) };
        send(popup.list, WM_SETFONT, font as usize, 0);
        let dc = unsafe { GetDC(popup.list) };
        let mut text_width = 0;
        let previous_font = if dc.is_null() {
            null_mut()
        } else {
            unsafe { SelectObject(dc, font) }
        };
        let entry_count = entries.len();
        for entry in entries {
            let mut text: Vec<u16> = entry.label.encode_wide().collect();
            let width = if dc.is_null() {
                0
            } else {
                let mut extent = SIZE::default();
                unsafe { GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut extent) };
                extent.cx
            };
            text_width = text_width.max(width);
            text.push(0);
            if send(popup.list, LB_ADDSTRING, 0, text.as_ptr() as isize) < 0 {
                break;
            }
            popup.entries.push(entry.target);
        }
        if !dc.is_null() {
            unsafe {
                SelectObject(dc, previous_font);
                ReleaseDC(popup.list, dc);
            }
        }
        if popup.entries.len() != entry_count {
            return Err(io::Error::other(
                "Could not populate the document switcher.",
            ));
        }
        popup.place(owner, text_width);
        popup.select(initial);
        unsafe {
            ShowWindow(window, SW_SHOW);
            SetFocus(popup.list);
        }
        Ok(popup)
    }

    fn place(&self, owner: HWND, text_width: i32) {
        let mut owner_rect = RECT::default();
        unsafe { GetWindowRect(owner, &mut owner_rect) };
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            rcWork: owner_rect,
            ..Default::default()
        };
        unsafe {
            GetMonitorInfoW(
                MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST),
                &mut monitor,
            )
        };
        let available = monitor.rcWork;
        let width = (text_width + unsafe { GetSystemMetrics(SM_CXVSCROLL) } + 22)
            .max(240)
            .min((available.right - available.left).max(1));
        let item_height = send(self.list, LB_GETITEMHEIGHT, 0, 0).max(1) as i32;
        let height = (item_height * self.entries.len().min(16) as i32 + 4)
            .min((available.bottom - available.top).max(1));
        let x = ((owner_rect.left + owner_rect.right - width) / 2).clamp(
            available.left,
            (available.right - width).max(available.left),
        );
        let y = ((owner_rect.top + owner_rect.bottom - height) / 2).clamp(
            available.top,
            (available.bottom - height).max(available.top),
        );
        unsafe {
            SetWindowPos(
                self.window,
                null_mut(),
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
        send(
            self.list,
            LB_SETHORIZONTALEXTENT,
            (text_width + 12) as usize,
            0,
        );
    }

    fn selected(&self) -> Option<Target> {
        let index = usize::try_from(send(self.list, LB_GETCURSEL, 0, 0)).ok()?;
        self.entries.get(index).copied()
    }

    fn select(&self, index: usize) {
        send(self.list, LB_SETCURSEL, index, 0);
    }

    fn select_at(&self, point: LPARAM) -> bool {
        let result = send(self.list, LB_ITEMFROMPOINT, 0, point) as u32;
        let index = (result & 0xffff) as usize;
        if result >> 16 != 0 || index >= self.entries.len() {
            return false;
        }
        let mut rect = RECT::default();
        let y = i32::from((point >> 16) as i16);
        if send(self.list, LB_GETITEMRECT, index, &raw mut rect as isize) < 0
            || !(rect.top..rect.bottom).contains(&y)
        {
            return false;
        }
        self.select(index);
        true
    }

    fn step(&self, reverse: bool) {
        let count = self.entries.len();
        let index = send(self.list, LB_GETCURSEL, 0, 0).max(0) as usize;
        let offset = if reverse { count - 1 } else { 1 };
        self.select((index + offset) % count);
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.window) };
    }
}

fn control_down() -> bool {
    unsafe { GetKeyState(i32::from(VK_CONTROL)) < 0 }
}

fn send(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}

unsafe extern "system" fn popup_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_SIZE => {
            let list = unsafe { GetWindow(window, GW_CHILD) };
            if !list.is_null() {
                let width = (lparam & 0xffff) as i32;
                let height = ((lparam >> 16) & 0xffff) as i32;
                unsafe { MoveWindow(list, 0, 0, width, height, 1) };
            }
        }
        WM_ACTIVATE if wparam & 0xffff == 0 && unsafe { IsWindowVisible(window) } != 0 => {
            unsafe { ShowWindow(window, SW_HIDE) };
        }
        WM_CLOSE => {
            unsafe { ShowWindow(window, SW_HIDE) };
            return 0;
        }
        _ => {}
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
