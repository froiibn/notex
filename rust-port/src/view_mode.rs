use std::fs::File;
use std::io::{self, Read};
use std::mem::size_of;
use std::path::PathBuf;
use std::ptr::{null, null_mut};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, MonitorFromWindow,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

pub const FULL_SCREEN: u16 = 44032;
pub const POST_IT: u16 = 44009;
pub const DISTRACTION_FREE: u16 = 44011;
pub const LEAVE_SPECIAL_VIEW: u16 = 44980;
const PLACEMENT_LIMIT: u64 = 1024;

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Bars {
    pub hide_toolbar: bool,
    pub hide_status: bool,
    pub hide_menu: bool,
}

#[derive(Deserialize, Serialize)]
struct SavedPlacement {
    bounds: [i32; 4],
    maximized: bool,
}

fn placement_path() -> Option<PathBuf> {
    crate::identity::profile_dir().map(|profile| profile.join("window-placement.json"))
}

fn load_placement() -> Option<SavedPlacement> {
    let path = placement_path()?;
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return legacy_placement(path.parent()?);
        }
        Err(_) => return None,
    };
    let mut contents = Vec::new();
    file.take(PLACEMENT_LIMIT + 1)
        .read_to_end(&mut contents)
        .ok()?;
    if contents.len() as u64 > PLACEMENT_LIMIT {
        return None;
    }
    let placement: SavedPlacement = serde_json::from_slice(&contents).ok()?;
    let [left, top, right, bottom] = placement.bounds;
    ((1..=u16::MAX.into()).contains(&right.checked_sub(left)?)
        && (1..=u16::MAX.into()).contains(&bottom.checked_sub(top)?))
    .then_some(placement)
}

fn legacy_placement(profile: &std::path::Path) -> Option<SavedPlacement> {
    crate::shortcuts_xml::read_profile(profile, "config.xml", |root| {
        for entry in root
            .children("GUIConfigs")
            .flat_map(|configs| configs.children("GUIConfig"))
        {
            if entry.attribute("name")?.as_deref() != Some("AppPosition") {
                continue;
            }
            let [Some(x), Some(y), Some(width), Some(height)] = [
                entry.number::<i32>("x")?,
                entry.number::<i32>("y")?,
                entry.number::<i32>("width")?,
                entry.number::<i32>("height")?,
            ] else {
                return Ok(None);
            };
            if !(1..=i32::from(u16::MAX)).contains(&width)
                || !(1..=i32::from(u16::MAX)).contains(&height)
            {
                return Ok(None);
            }
            let (Some(right), Some(bottom)) = (x.checked_add(width), y.checked_add(height)) else {
                return Ok(None);
            };
            return Ok(Some(SavedPlacement {
                bounds: [x, y, right, bottom],
                maximized: entry.attribute("isMaximized")?.as_deref() == Some("yes"),
            }));
        }
        Ok(None)
    })
    .ok()
    .flatten()
}

pub fn restore_placement(window: HWND, location: Option<(i32, i32)>) -> i32 {
    let mut show = SW_SHOW;
    if let Some(saved) = load_placement() {
        let [left, top, right, bottom] = saved.bounds;
        let placement = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            showCmd: SW_HIDE as u32,
            ptMinPosition: POINT { x: -1, y: -1 },
            ptMaxPosition: POINT { x: -1, y: -1 },
            rcNormalPosition: RECT {
                left,
                top,
                right,
                bottom,
            },
            ..Default::default()
        };
        if unsafe { SetWindowPlacement(window, &placement) } != 0 && saved.maximized {
            show = SW_SHOWMAXIMIZED;
        }
    }
    if let Some((x, y)) = location {
        unsafe {
            SetWindowPos(
                window,
                null_mut(),
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        show = SW_SHOW;
    }
    show
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
struct Mode {
    full_screen: bool,
    post_it: bool,
    distraction_free: bool,
}

impl Mode {
    fn special(self) -> bool {
        self.full_screen || self.post_it
    }
}

pub struct WindowView {
    owner: HWND,
    button: HWND,
    menu: HMENU,
    menu_hidden: bool,
    mode: Mode,
    normal_style: i32,
    normal_topmost: bool,
    previous_placement: Option<WINDOWPLACEMENT>,
}

impl WindowView {
    pub fn new(owner: HWND, instance: HINSTANCE) -> io::Result<Self> {
        let menu = unsafe { GetMenu(owner) };
        let button = unsafe {
            CreateWindowExW(
                0,
                w!("BUTTON"),
                w!("Restore View"),
                WS_CHILD,
                0,
                0,
                0,
                0,
                owner,
                usize::from(LEAVE_SPECIAL_VIEW) as HMENU,
                instance,
                null(),
            )
        };
        if button.is_null() {
            return Err(io::Error::last_os_error());
        }
        if unsafe { SetMenu(owner, null_mut()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            owner,
            button,
            menu,
            menu_hidden: false,
            mode: Mode::default(),
            normal_style: 0,
            normal_topmost: false,
            previous_placement: None,
        })
    }

    pub fn menu(&self) -> HMENU {
        self.menu
    }

    pub fn menu_hidden(&self) -> bool {
        self.menu_hidden || self.mode.special()
    }

    pub fn menu_preference_hidden(&self) -> bool {
        self.menu_hidden
    }

    pub fn set_menu_hidden(&mut self, hidden: bool) {
        self.menu_hidden = hidden;
    }

    pub fn post_it(&self) -> bool {
        self.mode.post_it
    }

    pub fn distraction_free(&self) -> bool {
        self.mode.distraction_free
    }

    pub fn hides_toolbar(&self) -> bool {
        self.mode.special()
    }

    pub fn save_placement(&self, hidden_maximized: bool) -> io::Result<()> {
        let Some(path) = placement_path() else {
            return Ok(());
        };
        let placement = match self.previous_placement {
            Some(previous) => previous,
            None => window_placement(self.owner)?,
        };
        let rect = placement.rcNormalPosition;
        let saved = SavedPlacement {
            bounds: [rect.left, rect.top, rect.right, rect.bottom],
            maximized: hidden_maximized
                || placement.showCmd == SW_SHOWMAXIMIZED as u32
                || placement.flags & WPF_RESTORETOMAXIMIZED != 0,
        };
        let profile = path.parent().expect("placement path contains the profile");
        std::fs::create_dir_all(profile)?;
        let contents = serde_json::to_string(&saved)?;
        crate::document::save(&path, &contents, crate::document::Encoding::Utf8)
    }

    pub fn toggle(&mut self, command: u16) -> io::Result<()> {
        let next = match command {
            FULL_SCREEN if !self.mode.distraction_free => Mode {
                full_screen: !self.mode.full_screen,
                ..self.mode
            },
            POST_IT if !self.mode.distraction_free => Mode {
                post_it: !self.mode.post_it,
                ..self.mode
            },
            DISTRACTION_FREE if self.mode.distraction_free => Mode::default(),
            DISTRACTION_FREE if !self.mode.special() => Mode {
                full_screen: true,
                post_it: true,
                distraction_free: true,
            },
            LEAVE_SPECIAL_VIEW => Mode::default(),
            _ => return Ok(()),
        };
        if next == self.mode {
            return Ok(());
        }

        let monitor = if next.full_screen && !self.mode.full_screen {
            let monitor = unsafe { MonitorFromWindow(self.owner, MONITOR_DEFAULTTONEAREST) };
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
                return Err(io::Error::last_os_error());
            }
            let placement = window_placement(self.owner)?;
            self.previous_placement = Some(placement);
            if placement.showCmd == SW_SHOWMAXIMIZED as u32 {
                unsafe { ShowWindow(self.owner, SW_RESTORE) };
            }
            Some(info.rcMonitor)
        } else {
            None
        };

        let old = self.mode;
        self.mode = next;
        unsafe {
            if !old.special() && next.special() {
                let style = GetWindowLongW(self.owner, GWL_STYLE);
                self.normal_style = style;
                let frameless = (style as u32 & !WS_OVERLAPPEDWINDOW) | WS_POPUP;
                SetWindowLongW(self.owner, GWL_STYLE, frameless as i32);
            } else if old.special() && !next.special() {
                let live = GetWindowLongW(self.owner, GWL_STYLE) as u32;
                let transient = WS_MAXIMIZE | WS_MINIMIZE | WS_VISIBLE;
                let normal = (self.normal_style as u32 & !transient) | (live & transient);
                SetWindowLongW(self.owner, GWL_STYLE, normal as i32);
            }
            let order = if next.post_it != old.post_it {
                if next.post_it {
                    self.normal_topmost =
                        GetWindowLongW(self.owner, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
                }
                if next.post_it || self.normal_topmost {
                    HWND_TOPMOST
                } else {
                    HWND_NOTOPMOST
                }
            } else {
                null_mut()
            };
            let no_zorder = if order.is_null() { SWP_NOZORDER } else { 0 };
            if let Some(rect) = monitor {
                SetWindowPos(
                    self.owner,
                    order,
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    no_zorder | SWP_FRAMECHANGED,
                );
            } else {
                SetWindowPos(
                    self.owner,
                    order,
                    0,
                    0,
                    0,
                    0,
                    no_zorder | SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED,
                );
                if !next.full_screen
                    && let Some(placement) = self.previous_placement.take()
                {
                    SetWindowPlacement(self.owner, &placement);
                }
            }
            ShowWindow(
                self.button,
                if next.special() { SW_SHOWNA } else { SW_HIDE },
            );
        }
        Ok(())
    }

    pub fn layout(&self, client: RECT, dpi: u32) {
        if self.mode.special() {
            let width = crate::dpi::scale(110, dpi);
            let right = crate::dpi::scale(6, dpi);
            let top = crate::dpi::scale(3, dpi);
            let height = crate::dpi::scale(23, dpi);
            unsafe {
                SetWindowPos(
                    self.button,
                    HWND_TOP,
                    (client.right - width - right).max(0),
                    top,
                    width,
                    height,
                    SWP_NOACTIVATE,
                )
            };
        }
    }

    pub fn restore_button(&self) -> HWND {
        self.button
    }
}

pub fn fit_maximized_window(window: HWND, position: &mut WINDOWPOS) {
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32;
    if style & (WS_MAXIMIZE | WS_THICKFRAME | WS_POPUP) != (WS_MAXIMIZE | WS_THICKFRAME)
        || position.flags & SWP_NOSIZE != 0
    {
        return;
    }
    let mut proposed = RECT::default();
    let monitor = unsafe {
        if position.flags & SWP_NOMOVE != 0 && GetWindowRect(window, &mut proposed) == 0 {
            return;
        }
        if position.flags & SWP_NOMOVE == 0 {
            proposed.left = position.x;
            proposed.top = position.y;
        }
        proposed.right = proposed.left + position.cx;
        proposed.bottom = proposed.top + position.cy;
        MonitorFromRect(&proposed, MONITOR_DEFAULTTONEAREST)
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return;
    }
    // The maximized client fills the work area. Only the invisible resize frame
    // may extend past it, as it does for an ordinary maximized Windows window.
    let mut outer = info.rcWork;
    if crate::dpi::adjust_window_frame(
        &mut outer,
        style,
        unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32,
        crate::dpi::window_dpi(window),
    ) {
        position.flags &= !SWP_NOMOVE;
        position.x = outer.left;
        position.y = outer.top;
        position.cx = outer.right - outer.left;
        position.cy = outer.bottom - outer.top;
    }
}

fn window_placement(window: HWND) -> io::Result<WINDOWPLACEMENT> {
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    if unsafe { GetWindowPlacement(window, &mut placement) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(placement)
    }
}

impl Drop for WindowView {
    fn drop(&mut self) {
        unsafe { DestroyMenu(self.menu) };
    }
}
