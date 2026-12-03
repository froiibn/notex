use std::cell::Cell;
use std::fs::{self, File};
use std::io::{self, Read};
use std::ptr::{null, null_mut};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, MapWindowPoints, PAINTSTRUCT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use crate::{divider, workbench};

pub const MESSAGE: u32 = WM_APP + 23;
pub const LAYOUT: WPARAM = 0;
pub const HIDE: WPARAM = 1;
pub const RESIZE: WPARAM = 2;
pub const SAVE_SIZE: WPARAM = 3;
pub const PREVIEW_SIZE: WPARAM = 8;
pub const CANCEL_SIZE: WPARAM = 9;

const SPLITTER_CLASS: *const u16 = w!("notex.SearchResultsSplitter");
const SETTINGS_FILE: &str = "search-results-dock.json";
const MAX_SETTINGS_BYTES: u64 = 256;
const MIN_EDITOR: i32 = 100;
const MIN_PANEL: i32 = 90;
const MAX_PANEL: i32 = 4_096;
const DEFAULT_HEIGHT: i32 = 200;
const SPLITTER: i32 = 6;

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub(super) content: RECT,
    pub(super) panel: RECT,
    splitter: RECT,
    min_panel: i32,
    max_panel: i32,
    dpi: u32,
}

impl Layout {
    fn new(content: RECT, status: i32, dpi: u32, requested: i32) -> Option<Self> {
        let scale = |pixels| crate::dpi::scale(pixels, dpi);
        let divider = scale(SPLITTER).max(1);
        let min_panel = scale(MIN_PANEL);
        let bottom = content.bottom - status;
        let max_panel = (bottom - content.top - divider - scale(MIN_EDITOR)).min(scale(MAX_PANEL));
        if content.right - content.left < scale(100) || max_panel < min_panel {
            return None;
        }
        let height = scale(requested).clamp(min_panel, max_panel);
        let panel = RECT {
            top: bottom - height,
            bottom,
            ..content
        };
        let splitter = RECT {
            top: panel.top - divider,
            bottom: panel.top,
            ..content
        };
        Some(Self {
            content: RECT {
                bottom: splitter.top + status,
                ..content
            },
            panel,
            splitter,
            min_panel,
            max_panel,
            dpi,
        })
    }

    fn height_at(self, divider_top: i32) -> i32 {
        let divider = self.splitter.bottom - self.splitter.top;
        let physical = self
            .panel
            .bottom
            .saturating_sub(divider_top)
            .saturating_sub(divider)
            .clamp(self.min_panel, self.max_panel);
        let dpi = i64::from(self.dpi);
        ((i64::from(physical) * i64::from(crate::dpi::BASE_DPI) + dpi / 2) / dpi) as i32
    }
}

pub(super) struct Dock {
    splitter: HWND,
    requested: Cell<i32>,
    preview: Cell<Option<i32>>,
    geometry: Cell<Option<Layout>>,
    changed: Cell<bool>,
}

impl Dock {
    pub(super) fn create(owner: HWND) -> io::Result<Self> {
        let instance = unsafe { GetModuleHandleW(null()) };
        let class = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(splitter_proc),
            lpszClassName: SPLITTER_CLASS,
            hCursor: unsafe { LoadCursorW(null_mut(), IDC_SIZENS) },
            ..Default::default()
        };
        if unsafe { RegisterClassW(&class) } == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(ERROR_CLASS_ALREADY_EXISTS as i32) {
                return Err(error);
            }
        }
        let splitter = unsafe {
            CreateWindowExW(
                0,
                SPLITTER_CLASS,
                w!("Search Results divider"),
                WS_CHILD | WS_CLIPSIBLINGS,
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
        if splitter.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            splitter,
            requested: Cell::new(load_height().unwrap_or(DEFAULT_HEIGHT)),
            preview: Cell::new(None),
            geometry: Cell::new(None),
            changed: Cell::new(false),
        })
    }

    pub(super) fn layout(
        &self,
        content: RECT,
        status: i32,
        dpi: u32,
        visible: bool,
    ) -> Option<Layout> {
        let geometry = visible
            .then(|| {
                Layout::new(
                    content,
                    status,
                    dpi,
                    self.preview.get().unwrap_or(self.requested.get()),
                )
            })
            .flatten();
        self.geometry.set(geometry);
        if let Some(geometry) = geometry {
            place(self.splitter, geometry.splitter);
        } else {
            self.preview.set(None);
            unsafe {
                if GetCapture() == self.splitter {
                    ReleaseCapture();
                }
                ShowWindow(self.splitter, SW_HIDE);
            }
        }
        geometry
    }

    pub(super) fn resize(&self, divider_top: i32) -> bool {
        let relayout = self.preview(divider_top);
        if let Some(height) = self.preview.take()
            && self.requested.replace(height) != height
        {
            self.changed.set(true);
        }
        relayout
    }

    pub(super) fn preview(&self, divider_top: i32) -> bool {
        let Some(layout) = self.geometry.get() else {
            return false;
        };
        if divider_top == layout.splitter.top {
            return false;
        }
        let height = layout.height_at(divider_top);
        let original = self.requested.get();
        self.preview
            .replace((height != original).then_some(height))
            .unwrap_or(original)
            != height
    }

    pub(super) fn cancel_resize(&self) -> bool {
        self.preview.take().is_some()
    }

    pub(super) fn save(&self) -> io::Result<()> {
        if !self.changed.get() {
            return Ok(());
        }
        if let Some(profile) = crate::identity::profile_dir() {
            fs::create_dir_all(&profile)?;
            let data = serde_json::to_string(&Settings {
                height_at_96: self.requested.get(),
            })?;
            crate::document::save(
                &profile.join(SETTINGS_FILE),
                &data,
                crate::document::Encoding::Utf8,
            )?;
        }
        self.changed.set(false);
        Ok(())
    }
}

pub(super) fn place(window: HWND, rect: RECT) {
    workbench::move_child(
        window,
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
    );
    unsafe { ShowWindow(window, SW_SHOWNA) };
}

#[derive(Deserialize, Serialize)]
struct Settings {
    height_at_96: i32,
}

fn load_height() -> Option<i32> {
    let profile = crate::identity::profile_dir()?;
    let file = File::open(profile.join(SETTINGS_FILE)).ok()?;
    let mut data = Vec::new();
    file.take(MAX_SETTINGS_BYTES + 1)
        .read_to_end(&mut data)
        .ok()?;
    if data.len() as u64 > MAX_SETTINGS_BYTES {
        return None;
    }
    let settings: Settings = serde_json::from_slice(&data).ok()?;
    Some(settings.height_at_96.clamp(MIN_PANEL, MAX_PANEL))
}

unsafe extern "system" fn splitter_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_LBUTTONDOWN => {
            let offset = i32::from((lparam >> 16) as i16);
            unsafe {
                SetWindowLongPtrW(window, GWLP_USERDATA, (offset + 1) as _);
                SetCapture(window);
                if GetCapture() != window {
                    SetWindowLongPtrW(window, GWLP_USERDATA, 0);
                }
            }
            return 0;
        }
        WM_MOUSEMOVE | WM_LBUTTONUP
            if (message == WM_LBUTTONUP || wparam & 1 != 0)
                && unsafe { GetCapture() } == window =>
        {
            let owner = unsafe { GetParent(window) };
            let offset = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as i32 - 1;
            let mut point = POINT {
                x: i32::from(lparam as i16),
                y: i32::from((lparam >> 16) as i16),
            };
            unsafe {
                MapWindowPoints(window, owner, &mut point, 1);
                if message == WM_LBUTTONUP {
                    SetWindowLongPtrW(window, GWLP_USERDATA, 0);
                    ReleaseCapture();
                    SendMessageW(owner, MESSAGE, RESIZE, (point.y - offset) as LPARAM);
                    PostMessageW(owner, MESSAGE, SAVE_SIZE, 0);
                } else {
                    SendMessageW(owner, MESSAGE, PREVIEW_SIZE, (point.y - offset) as LPARAM);
                }
            }
            return 0;
        }
        WM_CAPTURECHANGED | WM_NCDESTROY => {
            if unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, 0) } != 0 {
                unsafe { PostMessageW(GetParent(window), MESSAGE, CANCEL_SIZE, 0) };
            }
        }
        WM_CANCELMODE if unsafe { GetCapture() } == window => {
            unsafe { ReleaseCapture() };
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let mut rect = RECT::default();
            unsafe {
                let dc = BeginPaint(window, &mut paint);
                if !dc.is_null() && GetClientRect(window, &mut rect) != 0 {
                    let palette = divider::appearance(GetParent(window));
                    workbench::fill(dc, rect, palette.surface);
                    workbench::fill(dc, divider::line(rect, true), palette.border);
                }
                EndPaint(window, &paint);
            }
            return 0;
        }
        _ => {}
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_preserves_status_and_clamps_to_available_editor_height() {
        let working = RECT {
            left: 23,
            top: 30,
            right: 800,
            bottom: 615,
        };
        let layout = Layout::new(working, 23, 96, 200).unwrap();
        assert_eq!(layout.panel.bottom, 592);
        assert_eq!(layout.panel.top, 392);
        assert_eq!(layout.content.bottom - 23, layout.splitter.top);
        assert_eq!(layout.height_at(layout.splitter.top), 200);
        assert_eq!(layout.height_at(i32::MAX), MIN_PANEL);
        assert_eq!(layout.height_at(i32::MIN), layout.max_panel);
        let scaled = Layout::new(working, 34, 144, 200).unwrap();
        assert_eq!(scaled.panel.bottom - scaled.panel.top, 300);
        assert_eq!(scaled.height_at(scaled.splitter.top), 200);
        assert!(
            Layout::new(
                RECT {
                    bottom: 170,
                    ..working
                },
                23,
                96,
                200
            )
            .is_none()
        );
    }
}
