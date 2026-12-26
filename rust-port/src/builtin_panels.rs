//! Tab groups for built-in panels. Their HWND parents and notifications stay intact.
pub use crate::builtin_panels_model::{Panel, Region};
use crate::{builtin_panels_model::Layout, panel_state_file::StateFile};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    io,
    path::Path,
    ptr::{null, null_mut},
    rc::{Rc, Weak},
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{ClientToScreen, ScreenToClient},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::*,
            Input::KeyboardAndMouse::{
                GetCapture, GetFocus, ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE,
            },
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};
pub const CHANGED: u32 = WM_APP + 62;
const FIRST_TAB: usize = 32305;
const SUBCLASS: usize = 0x4e425450;
const LIMIT: usize = 64 * 1024;

#[derive(Clone, Copy)]
struct Drag {
    panel: Panel,
    origin: POINT,
    started: bool,
    focus: HWND,
}
struct State {
    owner: HWND,
    tabs: Cell<[HWND; 3]>,
    bounds: Cell<[RECT; 3]>,
    available: Cell<[bool; 10]>,
    layout: RefCell<Layout>,
    file: RefCell<StateFile>,
    preserve_visibility: bool,
    restored_visibility: bool,
    initial_stored: Option<Layout>,
    stored: RefCell<Option<Layout>>,
    rebuilding: Cell<bool>,
    drag: RefCell<Option<Drag>>,
}
pub struct BuiltinPanels(Rc<State>);
impl BuiltinPanels {
    pub fn create(
        owner: HWND,
        initial: &[(Panel, bool)],
        restore_visibility: bool,
    ) -> io::Result<Self> {
        let profile = crate::identity::profile_dir();
        Self::create_in(owner, profile.as_deref(), initial, restore_visibility)
    }
    pub fn create_in(
        owner: HWND,
        profile: Option<&Path>,
        initial: &[(Panel, bool)],
        restore_visibility: bool,
    ) -> io::Result<Self> {
        let (file, bytes) = StateFile::load(profile, "builtin-panel-groups.json", LIMIT)?;
        let stored = bytes.as_deref().map(decode).transpose()?;
        let mut layout = stored.clone().unwrap_or_default();
        if stored.is_none() || !restore_visibility {
            layout.open = [false; 10];
            layout.selected = [None; 3];
            for &(panel, open) in initial {
                layout.set_open(panel, open);
            }
        }
        layout.validate()?;
        let state = Rc::new(State {
            owner,
            tabs: Cell::new([null_mut(); 3]),
            bounds: Cell::new([RECT::default(); 3]),
            available: Cell::new([true; 10]),
            layout: RefCell::new(layout),
            file: RefCell::new(file),
            preserve_visibility: !restore_visibility,
            restored_visibility: restore_visibility && stored.is_some(),
            initial_stored: stored.clone(),
            stored: RefCell::new(stored),
            rebuilding: Cell::new(false),
            drag: RefCell::new(None),
        });
        let classes = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_TAB_CLASSES,
        };
        if unsafe { InitCommonControlsEx(&classes) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut tabs: [HWND; 3] = [null_mut(); 3];
        for region in Region::ALL {
            let title = wide(&crate::ui_text::tr(region.title()));
            let tab = unsafe {
                CreateWindowExW(
                    0,
                    WC_TABCONTROLW,
                    title.as_ptr(),
                    WS_CHILD | WS_CLIPSIBLINGS | WS_TABSTOP | TCS_FOCUSNEVER,
                    0,
                    0,
                    0,
                    0,
                    owner,
                    (FIRST_TAB + region.index()) as HMENU,
                    GetModuleHandleW(null()),
                    null(),
                )
            };
            if tab.is_null() {
                for old in tabs {
                    if !old.is_null() {
                        unsafe { DestroyWindow(old) };
                    }
                }
                return Err(io::Error::last_os_error());
            }
            let weak = Box::into_raw(Box::new(Rc::downgrade(&state)));
            if unsafe { SetWindowSubclass(tab, Some(tab_proc), SUBCLASS, weak as usize) } == 0 {
                unsafe {
                    drop(Box::from_raw(weak));
                    DestroyWindow(tab);
                }
                for old in tabs {
                    if !old.is_null() {
                        unsafe { DestroyWindow(old) };
                    }
                }
                return Err(io::Error::last_os_error());
            }
            tabs[region.index()] = tab;
        }
        state.tabs.set(tabs);
        state.rebuild();
        Ok(Self(state))
    }
    pub fn is_open(&self, panel: Panel) -> bool {
        self.0.layout.borrow().is_open(panel)
    }

    /// Whether startup loaded authoritative visibility, independent of later saves.
    pub fn had_restored_visibility(&self) -> bool {
        self.0.restored_visibility
    }
    /// Apply only the no-session categories explicitly retained by the user.
    /// Runtime visibility changes here never replace saved session visibility.
    pub fn restore_retained_visibility(&self, retained: &[Panel]) -> bool {
        let Some(saved) = self.0.initial_stored.as_ref() else {
            return false;
        };
        restore_retained(&mut self.0.layout.borrow_mut(), saved, retained);
        self.0.rebuild();
        true
    }
    pub fn set_open(&self, panel: Panel, open: bool) -> io::Result<bool> {
        self.0.apply(|layout| Ok(layout.set_open(panel, open)))
    }
    /// Brings the Markdown preview to the front beside the document, where it can take
    /// the document area.
    pub fn show_beside_document(&self, panel: Panel) -> io::Result<bool> {
        self.0.apply(|layout| {
            let moved = layout.region(panel) != Region::Preview && layout.move_panel(panel, Region::Preview, None)?;
            Ok(layout.select(panel) || moved)
        })
    }
    pub fn set_available(&self, panel: Panel, available: bool) {
        let mut values = self.0.available.get();
        if values[panel.index()] != available {
            values[panel.index()] = available;
            self.0.available.set(values);
            self.0.rebuild();
        }
    }
    pub fn has_tabs(&self, region: Region) -> bool {
        self.0
            .layout
            .borrow()
            .active(region, &self.0.available.get())
            .is_some()
    }
    pub fn selected(&self, region: Region) -> Option<Panel> {
        self.0
            .layout
            .borrow()
            .active(region, &self.0.available.get())
    }
    pub fn region(&self, panel: Panel) -> Region {
        self.0.layout.borrow().region(panel)
    }
    pub fn visible(&self, panel: Panel) -> bool {
        self.selected(self.region(panel)) == Some(panel)
    }
    pub fn tabs(&self) -> [HWND; 3] {
        self.0.tabs.get()
    }
    pub fn layout_group(
        &self,
        region: Region,
        bounds: RECT,
        dpi: u32,
        allowed: bool,
    ) -> Option<(Panel, RECT)> {
        let selected = allowed.then(|| self.selected(region)).flatten();
        let tab = self.0.tabs.get()[region.index()];
        let visible =
            selected.is_some() && bounds.right > bounds.left && bounds.bottom > bounds.top;
        let mut regions = self.0.bounds.get();
        regions[region.index()] = if visible { bounds } else { RECT::default() };
        self.0.bounds.set(regions);
        unsafe { ShowWindow(tab, if visible { SW_SHOWNA } else { SW_HIDE }) };
        if !visible {
            return None;
        }
        let height = crate::dpi::scale(28, dpi)
            .min(bounds.bottom - bounds.top)
            .max(0);
        crate::workbench::move_child(
            tab,
            bounds.left,
            bounds.top,
            bounds.right - bounds.left,
            height,
        );
        Some((
            selected.unwrap(),
            RECT {
                top: bounds.top + height,
                ..bounds
            },
        ))
    }
    pub fn handle_notify(&self, notification: &NMHDR) -> io::Result<bool> {
        let Some(index) = self
            .0
            .tabs
            .get()
            .iter()
            .position(|&tab| tab == notification.hwndFrom)
        else {
            return Ok(false);
        };
        if notification.code == TCN_SELCHANGE && !self.0.rebuilding.get() {
            let current = send(notification.hwndFrom, TCM_GETCURSEL, 0, 0);
            if let Some(panel) = self
                .0
                .open_tabs(Region::ALL[index])
                .get(current as usize)
                .copied()
            {
                self.0.apply(|layout| Ok(layout.select(panel)))?;
            }
        }
        Ok(true)
    }
}
fn restore_retained(layout: &mut Layout, saved: &Layout, retained: &[Panel]) {
    for &panel in retained {
        layout.set_open(panel, saved.is_open(panel));
    }
    for region in Region::ALL {
        if let Some(panel) = saved.selected[region.index()].filter(|panel| {
            retained.contains(panel) && layout.is_open(*panel) && layout.region(*panel) == region
        }) {
            layout.selected[region.index()] = Some(panel);
        }
    }
}
impl Drop for BuiltinPanels {
    fn drop(&mut self) {
        self.0.cancel_drag();
        for tab in self.0.tabs.get() {
            if unsafe { IsWindow(tab) } != 0 {
                unsafe { DestroyWindow(tab) };
            }
        }
    }
}
impl State {
    fn open_tabs(&self, region: Region) -> Vec<Panel> {
        let layout = self.layout.borrow();
        let available = self.available.get();
        layout.groups[region.index()]
            .iter()
            .copied()
            .filter(|&panel| layout.is_open(panel) && available[panel.index()])
            .collect()
    }
    fn persist(&self, next: &Layout) -> io::Result<()> {
        let mut saved = next.clone();
        if self.preserve_visibility
            && let Some(old) = self.stored.borrow().as_ref() {
                saved.open = old.open;
                for region in Region::ALL {
                    saved.selected[region.index()] = old.selected[region.index()]
                        .filter(|panel| {
                            saved.groups[region.index()].contains(panel) && saved.is_open(*panel)
                        })
                        .or_else(|| {
                            saved.groups[region.index()]
                                .iter()
                                .copied()
                                .find(|&panel| saved.is_open(panel))
                        });
                }
            }
        self.file.borrow_mut().save(&encode(&saved)?)?;
        self.stored.replace(Some(saved));
        Ok(())
    }
    fn apply(&self, edit: impl FnOnce(&mut Layout) -> io::Result<bool>) -> io::Result<bool> {
        let mut next = self.layout.borrow().clone();
        if !edit(&mut next)? {
            return Ok(false);
        }
        next.validate()?;
        if let Err(error) = self.persist(&next) {
            self.rebuild();
            return Err(error);
        }
        self.layout.replace(next);
        self.rebuild();
        unsafe { PostMessageW(self.owner, CHANGED, 0, 0) };
        Ok(true)
    }
    fn rebuild(&self) {
        if self.rebuilding.replace(true) {
            return;
        }
        for region in Region::ALL {
            let tab = self.tabs.get()[region.index()];
            if tab.is_null() {
                continue;
            }
            send(tab, TCM_DELETEALLITEMS, 0, 0);
            let panels = self.open_tabs(region);
            let selected = self.layout.borrow().active(region, &self.available.get());
            for (index, panel) in panels.iter().enumerate() {
                let mut text = wide(&crate::ui_text::tr(panel.title()));
                let item = TCITEMW {
                    mask: TCIF_TEXT | TCIF_PARAM,
                    pszText: text.as_mut_ptr(),
                    lParam: panel.index() as isize,
                    ..Default::default()
                };
                send(tab, TCM_INSERTITEMW, index, &raw const item as isize);
            }
            if let Some(index) =
                selected.and_then(|panel| panels.iter().position(|&value| value == panel))
            {
                send(tab, TCM_SETCURSEL, index, 0);
            }
        }
        self.rebuilding.set(false);
    }
    fn panel_at(&self, tab: HWND, point: POINT) -> Option<Panel> {
        let region = Region::ALL[self.tabs.get().iter().position(|&value| value == tab)?];
        let mut hit = TCHITTESTINFO {
            pt: point,
            ..Default::default()
        };
        let index = send(tab, TCM_HITTEST, 0, &raw mut hit as isize);
        (index >= 0)
            .then(|| self.open_tabs(region).get(index as usize).copied())
            .flatten()
    }
    fn target(&self, point: POINT) -> Option<(Region, Option<Panel>)> {
        let mut client = point;
        unsafe { ScreenToClient(self.owner, &mut client) };
        for region in Region::ALL {
            let bounds = self.bounds.get()[region.index()];
            if contains(bounds, client) {
                let tab = self.tabs.get()[region.index()];
                let mut tab_point = point;
                unsafe { ScreenToClient(tab, &mut tab_point) };
                return Some((region, self.panel_at(tab, tab_point)));
            }
        }
        let mut rect = RECT::default();
        if unsafe { GetClientRect(self.owner, &mut rect) } == 0 || !contains(rect, client) {
            return None;
        }
        Some((
            if client.x < (rect.left + rect.right) / 2 {
                Region::Left
            } else {
                Region::Right
            },
            None,
        ))
    }
    fn cancel_drag(&self) {
        let Some(drag) = self.drag.borrow_mut().take() else {
            return;
        };
        if self.tabs.get().contains(&unsafe { GetCapture() }) {
            unsafe { ReleaseCapture() };
        }
        if self.tabs.get().contains(&unsafe { GetFocus() })
            && !drag.focus.is_null()
            && unsafe { IsWindow(drag.focus) } != 0
        {
            unsafe { SetFocus(drag.focus) };
        }
    }
    fn error(&self, error: io::Error) {
        let message = wide(&error.to_string());
        unsafe {
            crate::confirmation::message_box(
                self.owner,
                message.as_ptr(),
                w!("Built-in Panels"),
                MB_OK | MB_ICONERROR,
            )
        };
    }
    fn context(&self, tab: HWND, point: POINT) -> io::Result<()> {
        let mut local = point;
        unsafe { ScreenToClient(tab, &mut local) };
        let Some(panel) = self.panel_at(tab, local) else {
            return Ok(());
        };
        let menu = crate::dark_mode::create_popup_menu();
        if menu.is_null() {
            return Err(io::Error::last_os_error());
        }
        unsafe {
            AppendMenuW(menu, MF_STRING, 1, w!("Close Panel"));
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
        }
        for region in Region::ALL {
            let label = wide(&crate::ui_text::tr(&format!("Move to {}", region.title())));
            unsafe { AppendMenuW(menu, MF_STRING, 10 + region.index(), label.as_ptr()) };
        }
        crate::ui_text::translate_menu(menu);
        let choice = unsafe {
            TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                self.owner,
                null(),
            )
        };
        unsafe { DestroyMenu(menu) };
        match choice {
            1 => {
                self.apply(|layout| Ok(layout.set_open(panel, false)))?;
            }
            10..=12 => {
                self.apply(|layout| {
                    layout.move_panel(panel, Region::ALL[choice as usize - 10], None)
                })?;
            }
            _ => {}
        }
        Ok(())
    }
}
unsafe extern "system" fn tab_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    let weak = unsafe { &*(data as *const Weak<State>) };
    let state = weak.upgrade();
    if message == WM_NCDESTROY {
        unsafe {
            RemoveWindowSubclass(window, Some(tab_proc), subclass);
            drop(Box::from_raw(data as *mut Weak<State>));
        }
        return unsafe { DefSubclassProc(window, message, wparam, lparam) };
    }
    let Some(state) = state else {
        return unsafe { DefSubclassProc(window, message, wparam, lparam) };
    };
    match message {
        WM_LBUTTONDOWN => {
            let local = mouse(lparam);
            let panel = state.panel_at(window, local);
            let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
            if let Some(panel) = panel {
                let mut origin = local;
                unsafe { ClientToScreen(window, &mut origin) };
                state.drag.replace(Some(Drag {
                    panel,
                    origin,
                    started: false,
                    focus: unsafe { GetFocus() },
                }));
            }
            return result;
        }
        WM_MOUSEMOVE => {
            let drag = *state.drag.borrow();
            if let Some(mut drag) = drag {
                let mut point = POINT::default();
                unsafe { GetCursorPos(&mut point) };
                if !drag.started
                    && ((point.x - drag.origin.x).abs() >= unsafe { GetSystemMetrics(SM_CXDRAG) }
                        || (point.y - drag.origin.y).abs()
                            >= unsafe { GetSystemMetrics(SM_CYDRAG) })
                {
                    drag.started = true;
                    state.drag.replace(Some(drag));
                    unsafe {
                        SetCapture(window);
                        SetFocus(window)
                    };
                }
                if drag.started {
                    return 0;
                }
            }
        }
        WM_LBUTTONUP => {
            let drag = *state.drag.borrow();
            if let Some(drag) = drag {
                let mut point = POINT::default();
                unsafe { GetCursorPos(&mut point) };
                let target = drag.started.then(|| state.target(point)).flatten();
                state.cancel_drag();
                if let Some((region, before)) = target {
                    if let Err(error) =
                        state.apply(|layout| layout.move_panel(drag.panel, region, before))
                    {
                        state.error(error);
                    }
                    return 0;
                }
            }
        }
        WM_KEYDOWN if wparam == usize::from(VK_ESCAPE) && state.drag.borrow().is_some() => {
            state.cancel_drag();
            return 0;
        }
        WM_CANCELMODE | WM_CAPTURECHANGED => state.cancel_drag(),
        WM_RBUTTONUP => {
            state.cancel_drag();
            let mut point = mouse(lparam);
            unsafe { ClientToScreen(window, &mut point) };
            if let Err(error) = state.context(window, point) {
                state.error(error);
            }
            return 0;
        }
        WM_MBUTTONUP => {
            if let Some(panel) = state.panel_at(window, mouse(lparam))
                && let Err(error) = state.apply(|layout| Ok(layout.set_open(panel, false))) {
                    state.error(error);
                }
            return 0;
        }
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}
/// Whether these are the tabs of the panels in the document column.
pub fn beside_documents(tab: HWND) -> bool {
    unsafe { GetDlgCtrlID(tab) as usize == FIRST_TAB + Region::Left.index() }
}

fn contains(rect: RECT, point: POINT) -> bool {
    rect.right > rect.left
        && rect.bottom > rect.top
        && point.x >= rect.left
        && point.x < rect.right
        && point.y >= rect.top
        && point.y < rect.bottom
}
fn mouse(value: isize) -> POINT {
    POINT {
        x: i32::from(value as i16),
        y: i32::from((value >> 16) as i16),
    }
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}
fn send(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn encode(layout: &Layout) -> io::Result<Vec<u8>> {
    serde_json::to_vec(&json!({"version":1,"groups":layout.groups.iter().map(|group|group.iter().map(|panel|panel.name()).collect::<Vec<_>>()).collect::<Vec<_>>(),"selected":layout.selected.map(|panel|panel.map(Panel::name)),"open":Panel::ALL.into_iter().filter(|&panel|layout.is_open(panel)).map(Panel::name).collect::<Vec<_>>()})).map_err(io::Error::other)
}
fn decode(bytes: &[u8]) -> io::Result<Layout> {
    let value: Value = serde_json::from_slice(bytes).map_err(io::Error::other)?;
    if value["version"].as_u64() != Some(1) {
        return Err(invalid("Unsupported built-in panel layout version"));
    }
    let groups = value["groups"]
        .as_array()
        .filter(|groups| groups.len() == 3)
        .ok_or_else(|| invalid("Invalid built-in panel groups"))?;
    let mut layout = Layout::default();
    for (index, group) in groups.iter().enumerate() {
        layout.groups[index] = group
            .as_array()
            .ok_or_else(|| invalid("Invalid built-in panel group"))?
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .and_then(Panel::parse)
                    .ok_or_else(|| invalid("Unknown built-in panel"))
            })
            .collect::<io::Result<_>>()?;
    }
    let selected = value["selected"]
        .as_array()
        .filter(|values| values.len() == 3)
        .ok_or_else(|| invalid("Invalid selected built-in panels"))?;
    for (index, value) in selected.iter().enumerate() {
        layout.selected[index] = if value.is_null() {
            None
        } else {
            Some(
                value
                    .as_str()
                    .and_then(Panel::parse)
                    .ok_or_else(|| invalid("Unknown selected built-in panel"))?,
            )
        };
    }
    for value in value["open"]
        .as_array()
        .ok_or_else(|| invalid("Invalid open built-in panels"))?
    {
        let panel = value
            .as_str()
            .and_then(Panel::parse)
            .ok_or_else(|| invalid("Unknown open built-in panel"))?;
        if layout.open[panel.index()] {
            return Err(invalid("Duplicate open built-in panel"));
        }
        layout.open[panel.index()] = true;
    }
    layout.validate()?;
    Ok(layout)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_session_retains_only_requested_categories_without_mutating_saved_state() {
        let mut saved = Layout::default();
        for panel in Panel::ALL {
            saved.set_open(panel, true);
        }
        saved.select(Panel::Documents);
        saved.select(Panel::Clipboard);
        let original = saved.clone();
        let mut runtime = saved.clone();
        runtime.open = [false; 10];
        runtime.selected = [None; 3];
        restore_retained(
            &mut runtime,
            &saved,
            &[Panel::Documents, Panel::Clipboard, Panel::Functions],
        );
        assert_eq!(runtime.open.iter().filter(|&&open| open).count(), 3);
        assert_eq!(
            runtime.selected[Region::Left.index()],
            Some(Panel::Documents)
        );
        assert_eq!(
            runtime.selected[Region::Right.index()],
            Some(Panel::Clipboard)
        );
        assert!(!runtime.is_open(Panel::Markdown));
        assert_eq!(saved, original);
    }
    #[test]
    fn json_round_trip_preserves_moved_closed_and_selected_panels() -> io::Result<()> {
        let mut layout = Layout::default();
        layout.set_open(Panel::Functions, true);
        layout.move_panel(Panel::Functions, Region::Left, Some(Panel::Documents))?;
        layout.set_open(Panel::Markdown, true);
        layout.set_open(Panel::Markdown, false);
        assert_eq!(decode(&encode(&layout)?)?, layout);
        assert!(decode(br#"{"version":999}"#).is_err());
        Ok(())
    }
}
