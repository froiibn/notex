use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, Read},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    rc::Rc,
};

use serde::{Deserialize, Serialize};
use windows_sys::{
    Win32::{
        Foundation::{GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, SetLastError, WPARAM},
        Globalization::{CSTR_EQUAL, CompareStringOrdinal},
        Graphics::Gdi::{
            BeginPaint, DC_BRUSH, DEFAULT_GUI_FONT, EndPaint, FillRect, GetMonitorInfoW,
            GetStockObject, HDC, MONITOR_DEFAULTTONEAREST, MONITORINFO, MapWindowPoints,
            MonitorFromPoint, MonitorFromWindow, PAINTSTRUCT, RDW_ALLCHILDREN, RDW_ERASE,
            RDW_INVALIDATE, RedrawWindow, SetBkColor, SetDCBrushColor, SetTextColor,
        },
        System::{
            LibraryLoader::GetModuleHandleW,
            Memory::{
                MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery,
            },
        },
        UI::{
            Controls::*,
            Input::KeyboardAndMouse::{
                GetCapture, GetFocus, GetKeyState, ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE,
                VK_SHIFT,
            },
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

use crate::dark_mode;
use crate::dpi::{scale, window_dpi};

const GROUP_SUBCLASS: usize = 0x4e_44;
const CLIENT_SUBCLASS: usize = 0x4e_43;
const SPLITTER_SUBCLASS: usize = 0x4e_47;
const CAPTION_SUBCLASS: usize = 0x4e_54;
const TAB_SUBCLASS: usize = 0x4e_55;
const SS_NOTIFY: u32 = 0x0100;
const SPLITTER_ID: usize = 2;
const CLOSE: usize = 1;
const DISPATCH: u32 = WM_APP + 1;
const CLIENT_GONE: u32 = WM_APP + 2;
const DMN_CLOSE: u32 = 1051;
const DMN_DOCK: u32 = 1052;
const DMN_FLOAT: u32 = 1053;
const DMN_SWITCHIN: u32 = 1054;
const DMN_SWITCHOFF: u32 = 1055;
const DMN_FLOATDROPPED: u32 = 1056;
const MAX_PANELS: usize = 256;
const MAX_SIZE_DIP: i32 = 8192;
const PROFILE_LIMIT: u64 = 128 * 1024;
pub const MOVE_REQUEST: u32 = WM_APP + 22;
const EDGE_PROPERTY: *const u16 = w!("notex.PluginDockEdge");
const CONTAINER_PROPERTY: *const u16 = w!("notex.PluginDockContainer");

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    pub fn from_mask(mask: u32) -> Option<Self> {
        Self::from_container(((mask >> 28) & 7) as u16)
    }

    fn from_container(container: u16) -> Option<Self> {
        match container {
            0 => Some(Self::Left),
            1 => Some(Self::Right),
            2 => Some(Self::Top),
            3 => Some(Self::Bottom),
            _ => None,
        }
    }

    pub fn layout_order(self) -> u8 {
        match self {
            Self::Top => 0,
            Self::Bottom => 1,
            Self::Left => 2,
            Self::Right => 3,
        }
    }

    pub fn opposite(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::Left, Self::Right)
                | (Self::Right, Self::Left)
                | (Self::Top, Self::Bottom)
                | (Self::Bottom, Self::Top)
        )
    }

    fn vertical_splitter(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    fn pointer_axis(self, point: POINT) -> i32 {
        if self.vertical_splitter() {
            point.x
        } else {
            point.y
        }
    }

    fn resize_delta(self, delta: i32) -> i32 {
        if matches!(self, Self::Right | Self::Bottom) {
            -delta
        } else {
            delta
        }
    }

    fn take(self, rect: &mut RECT, thickness: i32) -> RECT {
        let mut area = *rect;
        match self {
            Self::Left => {
                rect.left += thickness;
                area.right = rect.left;
            }
            Self::Right => {
                rect.right -= thickness;
                area.left = rect.right;
            }
            Self::Top => {
                rect.top += thickness;
                area.bottom = rect.top;
            }
            Self::Bottom => {
                rect.bottom -= thickness;
                area.top = rect.bottom;
            }
        }
        area
    }
}

pub struct Region {
    area: RECT,
    thickness: i32,
    minimum: i32,
    maximum: i32,
}

#[derive(Clone, Copy)]
struct Drag {
    origin: i32,
    thickness: i32,
    original: Option<i32>,
    target: Option<i32>,
    focus: HWND,
}

#[derive(Clone, Copy)]
struct CaptionDrag {
    origin: POINT,
    client: HWND,
    focus: HWND,
}

#[derive(Clone, Copy)]
pub enum MoveTarget {
    Dock(Edge),
    Float(Option<POINT>),
    Container(u16),
}

#[derive(Clone, Copy)]
pub struct MoveRequest {
    pub client: HWND,
    pub target: MoveTarget,
    pub whole_group: bool,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SavedPlacement {
    Docked { edge: Edge },
    Floating { bounds: FloatingBounds },
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SavedPanel {
    pub module: String,
    pub id: i32,
    pub container: u16,
    pub open: bool,
    #[serde(default)]
    active: bool,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub struct FloatingBounds {
    x: i32,
    y: i32,
    width_dip: i32,
    height_dip: i32,
}

impl FloatingBounds {
    fn valid(self) -> bool {
        self.x.unsigned_abs() <= 100_000
            && self.y.unsigned_abs() <= 100_000
            && (1..=MAX_SIZE_DIP).contains(&self.width_dip)
            && (1..=MAX_SIZE_DIP).contains(&self.height_dip)
    }
}

#[derive(Clone)]
pub struct Registration {
    pub client: HWND,
    pub name: String,
    pub module: String,
    pub dialog_id: i32,
    pub extra: Option<String>,
    pub icon: HICON,
    pub own_dark: bool,
}

pub struct Group(Rc<State>);

struct Panel {
    id: usize,
    client: HWND,
    name: String,
    module: String,
    dialog_id: i32,
    title: String,
    extra: Option<String>,
    image: i32,
    own_dark: bool,
    tracked: bool,
}

#[derive(Default)]
struct Inner {
    panels: Vec<Panel>,
    order: Vec<usize>,
    selected: Option<usize>,
    next_id: usize,
    free_images: Vec<i32>,
}

impl Inner {
    fn panel(&self, id: usize) -> Option<&Panel> {
        self.panels
            .iter()
            .find(|panel| panel.id == id && live(panel.client))
    }

    fn purge(&mut self) {
        self.panels.retain(|panel| {
            if live(panel.client) {
                true
            } else {
                if panel.image >= 0 {
                    self.free_images.push(panel.image);
                }
                false
            }
        });
        self.order
            .retain(|id| self.panels.iter().any(|panel| panel.id == *id));
        if self.selected.is_none_or(|id| !self.order.contains(&id)) {
            self.selected = self.order.first().copied();
        }
    }

    fn forget_client(&mut self, client: HWND) {
        if let Some(index) = self.panels.iter().position(|panel| panel.client == client) {
            let panel = self.panels.remove(index);
            if panel.image >= 0 {
                self.free_images.push(panel.image);
            }
            self.order.retain(|&id| id != panel.id);
            if self.selected == Some(panel.id) {
                self.selected = None;
            }
        }
    }
}

struct State {
    owner: HWND,
    frame: HWND,
    caption: HWND,
    tabs: HWND,
    close: HWND,
    tooltip: crate::tooltips::Tooltips,
    splitter: HWND,
    images: HIMAGELIST,
    edge: Edge,
    floating_id: Option<u16>,
    dpi: Cell<u32>,
    preferred: Cell<Option<i32>>,
    current: Cell<(i32, i32, i32)>,
    drag: Cell<Option<Drag>>,
    resize_queued: Cell<bool>,
    caption_drag: Cell<Option<CaptionDrag>>,
    tab_drag: Cell<Option<CaptionDrag>>,
    native_moving: Cell<bool>,
    move_origin: Cell<Option<RECT>>,
    move_request: Cell<Option<MoveRequest>>,
    allowed: Cell<bool>,
    rebuilding: Cell<bool>,
    laying_out: Cell<bool>,
    relayout: Cell<bool>,
    dark: Cell<bool>,
    inner: RefCell<Inner>,
    pending: RefCell<Vec<(usize, u32)>>,
    posted: Cell<bool>,
}

impl Group {
    pub fn create(owner: HWND, edge: Edge) -> Option<Self> {
        Self::create_group(owner, edge, None, None, None)
    }

    pub fn create_floating(owner: HWND, edge: Edge, floating_id: u16) -> Option<Self> {
        Self::create_group(owner, edge, Some(floating_id), None, None)
    }

    pub fn create_restored_floating(
        owner: HWND,
        edge: Edge,
        floating_id: u16,
        bounds: FloatingBounds,
    ) -> Option<Self> {
        Self::create_group(owner, edge, Some(floating_id), None, Some(bounds))
    }

    pub fn create_floating_at(
        owner: HWND,
        edge: Edge,
        floating_id: u16,
        point: POINT,
    ) -> Option<Self> {
        Self::create_group(owner, edge, Some(floating_id), Some(point), None)
    }

    fn create_group(
        owner: HWND,
        edge: Edge,
        floating_id: Option<u16>,
        point: Option<POINT>,
        restored: Option<FloatingBounds>,
    ) -> Option<Self> {
        let frame = if floating_id.is_some() {
            create_floating_frame(owner, point, restored)
        } else {
            create_child(owner, w!("STATIC"), null(), 0, WS_BORDER | WS_CLIPCHILDREN)
        };
        if frame.is_null() {
            return None;
        }
        if floating_id.is_none() {
            unsafe { SetPropW(frame, EDGE_PROPERTY, (edge as usize + 1) as _) };
        }
        let caption = create_child(frame, w!("STATIC"), null(), 0, WS_VISIBLE | SS_NOTIFY);
        let tabs = create_child(frame, WC_TABCONTROLW, null(), 0, WS_TABSTOP | TCS_BOTTOM);
        let close = create_child(
            frame,
            w!("BUTTON"),
            w!("Close Panel"),
            CLOSE,
            WS_VISIBLE | WS_TABSTOP | BS_ICON as u32,
        );
        let splitter = create_child(
            frame,
            w!("STATIC"),
            w!("Dock splitter"),
            SPLITTER_ID,
            WS_VISIBLE,
        );
        if [caption, tabs, close, splitter]
            .iter()
            .any(|window| window.is_null())
        {
            unsafe { DestroyWindow(frame) };
            return None;
        }
        let font = unsafe { GetStockObject(DEFAULT_GUI_FONT) };
        crate::svg_icons::close_button(close);
        for window in [caption, tabs, close] {
            send(window, WM_SETFONT, font as usize, 0);
        }
        let images = unsafe { ImageList_Create(16, 16, ILC_COLOR32 | ILC_MASK, 4, 4) };
        if images != 0 {
            send(tabs, TCM_SETIMAGELIST, 0, images);
        }
        let tooltip = crate::tooltips::Tooltips::new(frame, unsafe { GetModuleHandleW(null()) });
        tooltip.add_button(close, w!("Close panel"));
        let state = Rc::new(State {
            owner,
            frame,
            caption,
            tabs,
            close,
            tooltip,
            splitter,
            images,
            edge,
            floating_id,
            dpi: Cell::new(window_dpi(frame)),
            preferred: Cell::new(if floating_id.is_some() {
                None
            } else {
                load_sizes().ok().and_then(|sizes| sizes.get(edge))
            }),
            current: Cell::new((0, 0, 0)),
            drag: Cell::new(None),
            resize_queued: Cell::new(false),
            caption_drag: Cell::new(None),
            tab_drag: Cell::new(None),
            native_moving: Cell::new(false),
            move_origin: Cell::new(None),
            move_request: Cell::new(None),
            allowed: Cell::new(true),
            rebuilding: Cell::new(false),
            laying_out: Cell::new(false),
            relayout: Cell::new(false),
            dark: Cell::new(false),
            inner: RefCell::new(Inner::default()),
            pending: RefCell::new(Vec::new()),
            posted: Cell::new(false),
        });
        let data = Rc::into_raw(Rc::clone(&state));
        if unsafe { SetWindowSubclass(frame, Some(frame_proc), GROUP_SUBCLASS, data as usize) } == 0
        {
            unsafe {
                drop(Rc::from_raw(data));
                DestroyWindow(frame);
            }
            return None;
        }
        let grip_data = Rc::into_raw(Rc::clone(&state));
        if unsafe {
            SetWindowSubclass(
                splitter,
                Some(splitter_proc),
                SPLITTER_SUBCLASS,
                grip_data as usize,
            )
        } == 0
        {
            unsafe {
                drop(Rc::from_raw(grip_data));
                DestroyWindow(frame);
            }
            return None;
        }
        let caption_data = Rc::into_raw(Rc::clone(&state));
        if unsafe {
            SetWindowSubclass(
                caption,
                Some(caption_proc),
                CAPTION_SUBCLASS,
                caption_data as usize,
            )
        } == 0
        {
            unsafe {
                drop(Rc::from_raw(caption_data));
                DestroyWindow(frame);
            }
            return None;
        }
        let tab_data = Rc::into_raw(Rc::clone(&state));
        if unsafe { SetWindowSubclass(tabs, Some(tab_proc), TAB_SUBCLASS, tab_data as usize) } == 0 {
            unsafe { drop(Rc::from_raw(tab_data)); DestroyWindow(frame); }
            return None;
        }
        unsafe { SetPropW(frame, CONTAINER_PROPERTY, (usize::from(floating_id.unwrap_or(edge as u16)) + 1) as _) };
        Some(Self(state))
    }

    pub fn edge(&self) -> Edge {
        self.0.edge
    }

    pub fn floating(&self) -> bool {
        self.0.floating_id.is_some()
    }

    pub fn container(&self) -> u16 {
        self.0.floating_id.unwrap_or(self.0.edge as u16)
    }

    pub fn has_clients(&self) -> bool {
        self.0
            .inner
            .borrow()
            .panels
            .iter()
            .any(|panel| live(panel.client))
    }

    pub fn reserve(&self, rect: &mut RECT, dpi: u32, room_for_opposite: bool) -> Region {
        let edge = self.0.edge;
        let (available, default_dip) = if edge.vertical_splitter() {
            ((rect.right - rect.left).max(0), 300)
        } else {
            ((rect.bottom - rect.top).max(0), 225)
        };
        let center = scale(160, dpi).min(available / 2);
        let opposite = if room_for_opposite {
            scale(80, dpi).min((available - center) / 2)
        } else {
            0
        };
        let maximum = (available - center - opposite).min(scale(MAX_SIZE_DIP, dpi));
        let minimum = scale(80, dpi).min(maximum);
        let preferred = self
            .0
            .drag
            .get()
            .map_or_else(|| self.0.preferred.get(), |drag| drag.target);
        let requested = preferred.map_or_else(
            || (available / 3).min(scale(default_dip, dpi)),
            |size| scale(size, dpi),
        );
        let thickness = requested.clamp(minimum, maximum);
        Region {
            area: edge.take(rect, thickness),
            thickness,
            minimum,
            maximum,
        }
    }

    pub fn add(&self, registration: Registration) -> bool {
        let style = unsafe { GetWindowLongW(registration.client, GWL_STYLE) } as u32;
        self.add_panel(registration, None, style & WS_VISIBLE != 0)
    }

    fn add_panel(&self, registration: Registration, title: Option<String>, open: bool) -> bool {
        let state = &self.0;
        {
            let mut inner = state.inner.borrow_mut();
            inner.purge();
            if inner.panels.len() >= MAX_PANELS || inner.next_id == usize::MAX {
                return false;
            }
        }
        let style = unsafe { GetWindowLongW(registration.client, GWL_STYLE) } as u32;
        if !attach(registration.client, state.frame, style) {
            return false;
        }
        let tracked = self.track_client(registration.client);
        let image = if registration.icon.is_null() || state.images == 0 {
            -1
        } else {
            let slot = state.inner.borrow_mut().free_images.pop().unwrap_or(-1);
            let result = unsafe { ImageList_ReplaceIcon(state.images, slot, registration.icon) };
            if result < 0 && slot >= 0 {
                state.inner.borrow_mut().free_images.push(slot);
            }
            result
        };
        let (id, previous) = {
            let mut inner = state.inner.borrow_mut();
            inner.next_id += 1;
            let id = inner.next_id;
            let previous = inner.selected;
            let title = title.unwrap_or_else(|| registration.name.clone());
            inner.panels.push(Panel {
                id,
                client: registration.client,
                name: registration.name,
                module: registration.module,
                dialog_id: registration.dialog_id,
                title,
                extra: registration.extra,
                image,
                own_dark: registration.own_dark,
                tracked,
            });
            if open {
                inner.order.push(id);
                inner.selected = Some(id);
            }
            (id, previous)
        };
        let placement = state.floating_id.map_or_else(
            || DMN_DOCK | ((state.edge as u32) << 16),
            |container| DMN_FLOAT | (u32::from(container) << 16),
        );
        state.queue(id, placement);
        state.rebuild();
        if open {
            state.switch(previous, Some(id), false);
        }
        true
    }

    fn track_client(&self, client: HWND) -> bool {
        let data = Rc::into_raw(Rc::clone(&self.0));
        if unsafe { SetWindowSubclass(client, Some(client_proc), CLIENT_SUBCLASS, data as usize) }
            != 0
        {
            true
        } else {
            unsafe { drop(Rc::from_raw(data)) };
            false
        }
    }

    pub fn take_move(&self) -> Option<MoveRequest> {
        self.0.move_request.take()
    }

    pub fn transfer_request(&self, target: &Self, request: MoveRequest) -> bool {
        if request.whole_group { return self.transfer_tabs(target, request.client) }
        if !self.transfer_to(target, request.client) { return false }
        target.show(request.client, true);
        target.0.save_placements(&[request.client]);
        true
    }

    fn saved_tabs(&self) -> Vec<SavedPanel> {
        self.0.saved_tabs()
    }

    pub fn registered(&self, module: &str, dialog: i32) -> bool {
        self.0.inner.borrow().panels.iter().any(|panel| {
            live(panel.client) && panel.dialog_id == dialog && same_name(&panel.module, module)
        })
    }

    pub fn restore_tabs(&self, saved: &[SavedPanel]) {
        let (previous, selected) = {
            let mut inner = self.0.inner.borrow_mut();
            inner.purge();
            let previous = inner.selected;
            let mut order = Vec::new();
            let mut selected = None;
            let mut matched = Vec::new();
            for saved in saved.iter().filter(|saved| {
                saved.container == self.container()
                    || (saved.container == u16::MAX && self.floating())
            }) {
                let Some(panel) = inner.panels.iter().find(|panel| {
                    panel.dialog_id == saved.id && same_name(&panel.module, &saved.module)
                }) else {
                    continue;
                };
                let id = panel.id;
                if matched.contains(&id) {
                    continue;
                }
                matched.push(id);
                if saved.open {
                    order.push(id);
                    if saved.active {
                        selected = Some(id);
                    }
                }
            }
            order.extend(
                inner
                    .order
                    .iter()
                    .copied()
                    .filter(|id| !matched.contains(id)),
            );
            inner.selected = selected
                .or(previous.filter(|id| order.contains(id)))
                .or_else(|| order.first().copied());
            inner.order = order;
            (previous, inner.selected)
        };
        self.0.rebuild();
        self.0.switch(previous, selected, false);
    }

    pub fn transfer_tabs(&self, target: &Self, active: HWND) -> bool {
        if self.0.frame == target.0.frame || self.active_client() != Some(active) {
            return false;
        }
        let clients: Vec<_> = {
            let inner = self.0.inner.borrow();
            inner
                .order
                .iter()
                .filter_map(|&id| inner.panel(id).map(|panel| panel.client))
                .collect()
        };
        if target.0.inner.borrow().panels.len() + clients.len() > MAX_PANELS {
            return false;
        }
        let moved: Vec<_> = clients
            .into_iter()
            .filter(|&client| self.transfer_to(target, client))
            .collect();
        if moved.contains(&active) {
            target.show(active, true);
        }
        target.0.save_placements(&moved);
        !moved.is_empty()
    }

    fn transfer_to(&self, target: &Self, client: HWND) -> bool {
        if self.0.frame == target.0.frame || target.contains(client) {
            return false;
        }
        let (registration, title, tracked) = {
            let inner = self.0.inner.borrow();
            let Some(panel) = inner
                .panels
                .iter()
                .find(|panel| panel.client == client && live(client))
            else {
                return false;
            };
            let icon = if panel.image >= 0 && self.0.images != 0 {
                unsafe { ImageList_GetIcon(self.0.images, panel.image, ILD_NORMAL) }
            } else {
                null_mut()
            };
            (
                Registration {
                    client,
                    name: panel.name.clone(),
                    module: panel.module.clone(),
                    dialog_id: panel.dialog_id,
                    extra: panel.extra.clone(),
                    icon,
                    own_dark: panel.own_dark,
                },
                panel.title.clone(),
                panel.tracked,
            )
        };
        let icon = registration.icon;
        if tracked
            && unsafe { RemoveWindowSubclass(client, Some(client_proc), CLIENT_SUBCLASS) } == 0
        {
            if !icon.is_null() {
                unsafe { DestroyIcon(icon) };
            }
            return false;
        }
        if tracked {
            unsafe { drop(Rc::from_raw(Rc::as_ptr(&self.0))) };
        }
        let moved = target.add_panel(registration, Some(title), true);
        if !icon.is_null() {
            unsafe { DestroyIcon(icon) };
        }
        if moved {
            self.0.inner.borrow_mut().forget_client(client);
            self.0.rebuild();
        } else if tracked && live(client) {
            let tracked = self.track_client(client);
            if let Some(panel) = self
                .0
                .inner
                .borrow_mut()
                .panels
                .iter_mut()
                .find(|panel| panel.client == client)
            {
                panel.tracked = tracked;
            }
        }
        moved
    }

    pub fn contains(&self, client: HWND) -> bool {
        live(client)
            && self
                .0
                .inner
                .borrow()
                .panels
                .iter()
                .any(|panel| panel.client == client)
    }

    pub fn find(&self, name: Option<&str>, module: Option<&str>) -> Option<HWND> {
        self.0
            .inner
            .borrow()
            .panels
            .iter()
            .find(|panel| {
                live(panel.client)
                    && match module {
                        Some(module) => {
                            same_name(&panel.module, module)
                                && name.is_none_or(|name| same_name(&panel.name, name))
                        }
                        None => name.is_none_or(|name| panel.name == name),
                    }
            })
            .map(|panel| panel.client)
    }

    pub fn show(&self, client: HWND, show: bool) -> bool {
        let id = self
            .0
            .inner
            .borrow()
            .panels
            .iter()
            .find(|panel| panel.client == client && live(client))
            .map(|panel| panel.id);
        id.is_some_and(|id| self.0.set_open(id, show))
    }

    pub fn redraw(&self, client: HWND) -> bool {
        let title = window_text(client);
        {
            let mut inner = self.0.inner.borrow_mut();
            let Some(panel) = inner
                .panels
                .iter_mut()
                .find(|panel| panel.client == client && live(client))
            else {
                return false;
            };
            panel.title = if title.is_empty() {
                panel.name.clone()
            } else {
                title
            };
        }
        self.0.rebuild();
        unsafe {
            RedrawWindow(
                self.0.frame,
                null(),
                null_mut(),
                RDW_ALLCHILDREN | RDW_ERASE | RDW_INVALIDATE,
            )
        };
        true
    }

    pub fn has_tabs(&self) -> bool {
        let inner = self.0.inner.borrow();
        inner.order.iter().any(|&id| inner.panel(id).is_some())
    }

    pub fn active_client(&self) -> Option<HWND> {
        self.0.active_client()
    }

    pub fn layout(&self, region: Option<Region>, dpi: u32) {
        let state = &self.0;
        if state.dpi.replace(dpi) != dpi {
            state.finish_drag(false);
        }
        state.allowed.set(region.is_some());
        state.resize_queued.set(false);
        if state
            .inner
            .borrow()
            .panels
            .iter()
            .any(|panel| !live(panel.client))
        {
            state.rebuild();
        }
        if let Some(region) = region {
            state
                .current
                .set((region.thickness, region.minimum, region.maximum));
            let area = region.area;
            move_window(
                state.frame,
                area.left,
                area.top,
                area.right - area.left,
                area.bottom - area.top,
            );
            state.layout_children();
        } else {
            state.current.set((0, 0, 0));
            state.finish_drag(false);
            show_window(state.frame, false);
        }
    }

    pub fn layout_floating(&self, visible: bool) {
        let state = &self.0;
        state.dpi.set(window_dpi(state.frame));
        state.allowed.set(visible);
        state.layout_children();
    }

    pub fn apply_theme(&self, theme: &dark_mode::Theme) {
        let state = &self.0;
        state.dark.set(theme.dark());
        state
            .tooltip
            .appearance(crate::workbench::Palette::new(theme));
        if self.floating() {
            theme.apply_plugin_theme(state.frame, 8);
        }
        for control in [state.tabs, state.close] {
            theme.apply_plugin_theme(control, 16);
        }
        let clients: Vec<_> = state
            .inner
            .borrow()
            .panels
            .iter()
            .filter(|panel| !panel.own_dark && live(panel.client))
            .map(|panel| panel.client)
            .collect();
        for client in clients {
            theme.apply_plugin_theme(client, 4);
        }
        unsafe {
            RedrawWindow(
                state.frame,
                null(),
                null_mut(),
                RDW_ALLCHILDREN | RDW_INVALIDATE | RDW_ERASE,
            )
        };
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        if live(self.0.frame) {
            unsafe { DestroyWindow(self.0.frame) };
        }
    }
}

impl Drop for State {
    fn drop(&mut self) {
        if self.images != 0 {
            unsafe { ImageList_Destroy(self.images) };
        }
    }
}

impl State {
    fn tab_at(&self, mut point: POINT) -> Option<usize> {
        unsafe { MapWindowPoints(null_mut(), self.tabs, &mut point, 1) };
        let mut hit = TCHITTESTINFO { pt: point, flags: 0 };
        usize::try_from(send(self.tabs, TCM_HITTEST, 0, &raw mut hit as isize)).ok()
    }

    fn start_tab_drag(&self, lparam: LPARAM) {
        let Some(origin) = screen_point(self.tabs, lparam) else { return };
        let Some(index) = self.tab_at(origin) else { return };
        let client = {
            let inner = self.inner.borrow();
            inner.order.get(index).and_then(|&id| inner.panel(id)).map(|panel| panel.client)
        };
        if let Some(client) = client {
            let focus = unsafe { GetFocus() };
            unsafe { SetCapture(self.tabs) };
            if unsafe { GetCapture() } == self.tabs {
                self.tab_drag.set(Some(CaptionDrag { origin, client, focus }));
                unsafe { SetFocus(self.tabs) };
            }
        }
    }

    fn finish_tab_drag(&self, position: Option<POINT>) {
        let Some(drag) = self.tab_drag.take() else { return };
        if unsafe { GetCapture() } == self.tabs { unsafe { ReleaseCapture() }; }
        if live(drag.focus) && unsafe { GetFocus() } == self.tabs { unsafe { SetFocus(drag.focus) }; }
        let Some(position) = position else { return };
        let threshold_x = unsafe { GetSystemMetrics(SM_CXDRAG) }.max(2) as u32 / 2;
        let threshold_y = unsafe { GetSystemMetrics(SM_CYDRAG) }.max(2) as u32 / 2;
        if position.x.abs_diff(drag.origin.x) < threshold_x && position.y.abs_diff(drag.origin.y) < threshold_y { return }
        let container = container_at(self.owner, position);
        if container == Some(self.floating_id.unwrap_or(self.edge as u16)) {
            if let Some(target) = self.tab_at(position) {
                let mut inner = self.inner.borrow_mut();
                if let Some(source) = inner.order.iter().position(|&id| inner.panel(id).is_some_and(|panel| panel.client == drag.client)) {
                    let id = inner.order.remove(source);
                    let target = target.min(inner.order.len());
                    inner.order.insert(target, id);
                    drop(inner);
                    self.rebuild();
                    // Let the owner persist the full layout with the same
                    // --no-session policy used by normal shutdown.
                    unsafe { PostMessageW(self.owner, MOVE_REQUEST, 0, 0) };
                }
            }
            return;
        }
        let target = if let Some(container) = container {
            MoveTarget::Container(container)
        } else {
            docking_target(self.owner, position).map_or(MoveTarget::Float(Some(position)), MoveTarget::Dock)
        };
        self.move_request.set(Some(MoveRequest { client: drag.client, target, whole_group: false }));
        if unsafe { PostMessageW(self.owner, MOVE_REQUEST, 0, 0) } == 0 { self.move_request.set(None); }
    }

    fn saved_tabs(&self) -> Vec<SavedPanel> {
        let mut inner = self.inner.borrow_mut();
        inner.purge();
        let open = inner.order.iter().filter_map(|&id| inner.panel(id));
        let closed = inner.panels.iter().filter(|panel| !inner.order.contains(&panel.id));
        open.chain(closed)
            .filter(|panel| panel.dialog_id >= 0 && !panel.module.is_empty())
            .map(|panel| SavedPanel {
                module: panel.module.clone(),
                id: panel.dialog_id,
                container: self.floating_id.unwrap_or(self.edge as u16),
                open: inner.order.contains(&panel.id),
                active: inner.selected == Some(panel.id),
            }).collect()
    }

    fn active_client(&self) -> Option<HWND> {
        let inner = self.inner.borrow();
        inner
            .selected
            .and_then(|id| inner.panel(id))
            .map(|panel| panel.client)
    }

    fn start_caption_drag(&self, lparam: LPARAM) {
        if self.floating_id.is_some() || self.caption_drag.get().is_some() {
            return;
        }
        let (Some(client), Some(origin)) =
            (self.active_client(), screen_point(self.caption, lparam))
        else {
            return;
        };
        let focus = unsafe { GetFocus() };
        unsafe { SetCapture(self.caption) };
        if unsafe { GetCapture() } == self.caption {
            self.caption_drag.set(Some(CaptionDrag {
                origin,
                client,
                focus,
            }));
            unsafe { SetFocus(self.caption) };
        }
    }

    fn finish_caption_drag(&self, position: Option<POINT>) {
        let Some(drag) = self.caption_drag.take() else {
            return;
        };
        if unsafe { GetCapture() } == self.caption {
            unsafe { ReleaseCapture() };
        }
        if live(drag.focus) && unsafe { GetFocus() } == self.caption {
            unsafe { SetFocus(drag.focus) };
        }
        let Some(position) = position else { return };
        if self.active_client() != Some(drag.client) {
            return;
        }
        let threshold_x = unsafe { GetSystemMetrics(SM_CXDRAG) }.max(2) as u32 / 2;
        let threshold_y = unsafe { GetSystemMetrics(SM_CYDRAG) }.max(2) as u32 / 2;
        if position.x.abs_diff(drag.origin.x) < threshold_x
            && position.y.abs_diff(drag.origin.y) < threshold_y
        {
            unsafe { SetFocus(drag.client) };
            return;
        }
        let target = container_at(self.owner, position).map_or_else(
            || docking_target(self.owner, position).map_or(MoveTarget::Float(Some(position)), MoveTarget::Dock),
            MoveTarget::Container,
        );
        self.queue_move(drag.client, target);
    }

    fn toggle_container(&self) {
        if let Some(client) = self.active_client() {
            let target = if self.floating_id.is_some() {
                MoveTarget::Dock(self.edge)
            } else {
                MoveTarget::Float(None)
            };
            self.queue_move(client, target);
        }
    }

    fn finish_native_move(&self) {
        let moved = self.native_moving.replace(false);
        let Some(origin) = self.move_origin.take() else {
            return;
        };
        let mut current = RECT::default();
        if unsafe { GetWindowRect(self.frame, &mut current) } == 0
            || (current.left, current.top, current.right, current.bottom)
                == (origin.left, origin.top, origin.right, origin.bottom)
        {
            return;
        }
        let Some(client) = self.active_client() else {
            return;
        };
        let mut point = POINT::default();
        if moved
            && (current.left != origin.left || current.top != origin.top)
            && unsafe { GetCursorPos(&mut point) } != 0
        {
            let container = container_at(self.owner, point).filter(|container| Some(*container) != self.floating_id);
            if let Some(container) = container {
                self.queue_move(client, MoveTarget::Container(container));
            } else if let Some(edge) = docking_target(self.owner, point) {
                self.queue_move(client, MoveTarget::Dock(edge));
            } else {
                let clients: Vec<_> = self.inner.borrow().panels.iter().map(|panel| panel.client).collect();
                self.save_placements(&clients);
                for id in self.saved_open_ids() { self.queue(id, DMN_FLOATDROPPED); }
            }
        } else {
            let clients: Vec<_> = self
                .inner
                .borrow()
                .panels
                .iter()
                .map(|panel| panel.client)
                .collect();
            self.save_placements(&clients);
            for id in self.saved_open_ids() {
                self.queue(id, DMN_FLOATDROPPED);
            }
        }
    }

    fn saved_open_ids(&self) -> Vec<usize> {
        let mut inner = self.inner.borrow_mut();
        inner.purge();
        inner.order.clone()
    }

    fn save_placements(&self, clients: &[HWND]) {
        if clients.is_empty() {
            return;
        }
        let keys: Vec<_> = self
            .inner
            .borrow()
            .panels
            .iter()
            .filter(|panel| clients.contains(&panel.client) && live(panel.client))
            .map(|panel| placement_key(&panel.module, panel.dialog_id))
            .collect();
        let Some(placement) = self.current_placement() else {
            return;
        };
        if let Err(error) = save_layout(|sizes| {
            for key in keys {
                sizes.panels.insert(key, placement);
            }
        }) {
            self.show_settings_error("Could not save the panel position.", &error);
        }
    }

    fn current_placement(&self) -> Option<SavedPlacement> {
        if self.floating_id.is_some() {
            let mut rect = RECT::default();
            if unsafe { GetWindowRect(self.frame, &mut rect) } == 0 {
                return None;
            }
            let dpi = window_dpi(self.frame);
            let bounds = FloatingBounds {
                x: rect.left,
                y: rect.top,
                width_dip: pixels_to_dip(rect.right - rect.left, dpi),
                height_dip: pixels_to_dip(rect.bottom - rect.top, dpi),
            };
            bounds
                .valid()
                .then_some(SavedPlacement::Floating { bounds })
        } else {
            Some(SavedPlacement::Docked { edge: self.edge })
        }
    }

    fn queue_move(&self, client: HWND, target: MoveTarget) {
        self.move_request.set(Some(MoveRequest { client, target, whole_group: true }));
        if unsafe { PostMessageW(self.owner, MOVE_REQUEST, 0, 0) } == 0 {
            self.move_request.set(None);
        }
    }

    fn rebuild(&self) {
        if self.rebuilding.replace(true) {
            return;
        }
        let (tabs, previous, selected) = {
            let mut inner = self.inner.borrow_mut();
            let previous = inner.selected;
            inner.purge();
            let tabs = inner
                .order
                .iter()
                .filter_map(|&id| inner.panel(id))
                .map(|panel| (panel.id, panel.title.clone(), panel.image))
                .collect::<Vec<_>>();
            (tabs, previous, inner.selected)
        };
        send(self.tabs, WM_SETREDRAW, 0, 0);
        send(self.tabs, TCM_DELETEALLITEMS, 0, 0);
        for (index, (id, title, image)) in tabs.iter().enumerate() {
            let mut text: Vec<_> = title.encode_utf16().chain([0]).collect();
            let item = TCITEMW {
                mask: TCIF_TEXT | TCIF_PARAM | TCIF_IMAGE,
                pszText: text.as_mut_ptr(),
                iImage: *image,
                lParam: *id as isize,
                ..Default::default()
            };
            send(self.tabs, TCM_INSERTITEMW, index, &raw const item as isize);
        }
        if let Some(index) = tabs.iter().position(|(id, _, _)| selected == Some(*id)) {
            send(self.tabs, TCM_SETCURSEL, index, 0);
        }
        send(self.tabs, WM_SETREDRAW, 1, 0);
        self.rebuilding.set(false);
        self.layout_children();
        if previous != selected {
            self.switch(previous, selected, false);
        }
    }

    fn layout_children(&self) {
        if self.laying_out.replace(true) {
            self.relayout.set(true);
            return;
        }
        self.layout_once();
        self.laying_out.set(false);
        if self.relayout.replace(false) {
            unsafe { PostMessageW(self.frame, WM_SIZE, 0, 0) };
        }
    }

    fn layout_once(&self) {
        let (active, tabs, all) = {
            let inner = self.inner.borrow();
            let active = inner.selected.and_then(|id| inner.panel(id)).map(|panel| {
                let title = panel.extra.as_ref().map_or_else(
                    || panel.title.clone(),
                    |extra| format!("{} — {extra}", panel.title),
                );
                (panel.client, title)
            });
            let tabs = inner
                .order
                .iter()
                .filter(|&&id| inner.panel(id).is_some())
                .count();
            let all: Vec<_> = inner
                .panels
                .iter()
                .filter(|panel| live(panel.client))
                .map(|panel| panel.client)
                .collect();
            (active, tabs, all)
        };
        let floating = self.floating_id.is_some();
        if !self.allowed.get()
            || (floating
                && unsafe { IsWindowVisible(self.owner) == 0 || IsIconic(self.owner) != 0 })
        {
            show_window(self.frame, false);
            return;
        }
        let Some((active, title)) = active else {
            for client in all {
                show_window(client, false);
            }
            show_window(self.frame, false);
            return;
        };
        let title: Vec<_> = title.encode_utf16().chain([0]).collect();
        let mut rect = RECT::default();
        unsafe {
            SetWindowTextW(
                if floating { self.frame } else { self.caption },
                title.as_ptr(),
            );
            GetClientRect(self.frame, &mut rect);
        }
        let frame_width = rect.right.max(0);
        let frame_height = rect.bottom.max(0);
        let dpi = self.dpi.get();
        let grip = if floating {
            0
        } else {
            scale(4, dpi).max(3).min(if self.edge.vertical_splitter() {
                frame_width
            } else {
                frame_height
            })
        };
        show_window(self.splitter, grip != 0);
        let (x, y, width, height) = match self.edge {
            Edge::Left => (0, 0, frame_width - grip, frame_height),
            Edge::Right => (grip, 0, frame_width - grip, frame_height),
            Edge::Top => (0, 0, frame_width, frame_height - grip),
            Edge::Bottom => (0, grip, frame_width, frame_height - grip),
        };
        match self.edge {
            Edge::Left => move_window(self.splitter, width, 0, grip, frame_height),
            Edge::Right => move_window(self.splitter, 0, 0, grip, frame_height),
            Edge::Top => move_window(self.splitter, 0, height, frame_width, grip),
            Edge::Bottom => move_window(self.splitter, 0, 0, frame_width, grip),
        }
        let caption_height = if floating {
            0
        } else {
            scale(23, dpi).min(height)
        };
        show_window(self.caption, !floating);
        show_window(self.close, !floating);
        let close_width = caption_height.min(width);
        let tab_height = if tabs > 1 {
            scale(28, dpi).min(height - caption_height)
        } else {
            0
        };
        move_window(
            self.caption,
            x + 5,
            y + 2,
            width - close_width - 7,
            caption_height - 2,
        );
        move_window(
            self.close,
            x + width - close_width,
            y,
            close_width,
            caption_height,
        );
        move_window(self.tabs, x, y + height - tab_height, width, tab_height);
        show_window(self.tabs, tab_height != 0);
        for client in all {
            if client == active {
                move_window(
                    client,
                    x,
                    y + caption_height,
                    width,
                    height - caption_height - tab_height,
                );
            }
            show_window(client, client == active);
        }
        show_window(self.frame, true);
    }

    fn begin_drag(&self, lparam: LPARAM) {
        let (thickness, minimum, maximum) = self.current.get();
        if self.drag.get().is_some() || minimum >= maximum {
            return;
        }
        let Some(origin) = self.drag_position(lparam) else {
            return;
        };
        let focus = unsafe { GetFocus() };
        unsafe { SetCapture(self.splitter) };
        if unsafe { GetCapture() } != self.splitter {
            return;
        }
        let original = self.preferred.get();
        self.drag.set(Some(Drag {
            origin,
            thickness,
            original,
            target: original,
            focus,
        }));
        unsafe { SetFocus(self.splitter) };
    }

    fn drag_position(&self, lparam: LPARAM) -> Option<i32> {
        screen_point(self.splitter, lparam).map(|point| self.edge.pointer_axis(point))
    }

    fn update_drag(&self, lparam: LPARAM) {
        let (Some(mut drag), Some(point)) = (self.drag.get(), self.drag_position(lparam)) else {
            return;
        };
        let (_, minimum, maximum) = self.current.get();
        let rtl = unsafe { GetWindowLongW(self.owner, GWL_EXSTYLE) } as u32 & WS_EX_LAYOUTRTL != 0;
        let delta = if rtl && self.edge.vertical_splitter() {
            drag.origin - point
        } else {
            point - drag.origin
        };
        let delta = self.edge.resize_delta(delta);
        let thickness = (drag.thickness + delta).clamp(minimum, maximum);
        let preferred = if thickness == drag.thickness {
            drag.original
        } else {
            Some(pixels_to_dip(thickness, self.dpi.get()))
        };
        if drag.target != preferred {
            drag.target = preferred;
            self.drag.set(Some(drag));
            self.request_resize();
        }
    }

    fn finish_drag(&self, commit: bool) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        if unsafe { GetCapture() } == self.splitter {
            unsafe { ReleaseCapture() };
        }
        if live(drag.focus) && unsafe { GetFocus() } == self.splitter {
            unsafe { SetFocus(drag.focus) };
        }
        let chosen = drag.target;
        if chosen == drag.original {
            return;
        }
        if !commit {
            self.request_resize();
        } else if let Err(error) = save_size(self.edge, chosen) {
            self.request_resize();
            self.show_settings_error("Could not save the dock size.", &error);
        } else {
            self.preferred.set(chosen);
        }
    }

    fn show_settings_error(&self, message: &str, error: &io::Error) {
        let text: Vec<_> = format!("{message} {error}")
            .encode_utf16()
            .chain([0])
            .collect();
        unsafe { crate::confirmation::message_box(self.owner, text.as_ptr(), w!("NoteX"), MB_OK | MB_ICONERROR) };
    }

    fn request_resize(&self) {
        if !self.resize_queued.replace(true)
            && unsafe { PostMessageW(self.owner, WM_SIZE, 0, 0) } == 0
        {
            self.resize_queued.set(false);
        }
    }

    fn set_open(&self, id: usize, show: bool) -> bool {
        let (previous, next) = {
            let mut inner = self.inner.borrow_mut();
            let previous = inner.selected;
            inner.purge();
            if inner.panel(id).is_none() {
                return false;
            }
            if show {
                if !inner.order.contains(&id) {
                    inner.order.push(id);
                }
                inner.selected = Some(id);
            } else if let Some(index) = inner.order.iter().position(|&item| item == id) {
                inner.order.remove(index);
                inner.selected = inner
                    .order
                    .get(index.min(inner.order.len().saturating_sub(1)))
                    .copied();
            }
            (previous, inner.selected)
        };
        self.rebuild();
        self.switch(previous, next, show);
        if next.is_none() && self.floating_id.is_none() {
            unsafe { PostMessageW(self.owner, WM_SIZE, 0, 0) };
        }
        true
    }

    fn select_tab(&self) {
        if self.rebuilding.get() {
            return;
        }
        let index = send(self.tabs, TCM_GETCURSEL, 0, 0);
        if index < 0 {
            return;
        }
        let mut item = TCITEMW {
            mask: TCIF_PARAM,
            ..Default::default()
        };
        if send(
            self.tabs,
            TCM_GETITEMW,
            index as usize,
            &raw mut item as isize,
        ) == 0
        {
            return;
        }
        self.set_open(item.lParam as usize, true);
    }

    fn close_tabs(&self, all: bool) {
        let active = self.inner.borrow().selected;
        let mut ids = active.into_iter().collect::<Vec<_>>();
        if all {
            ids.extend(
                self.saved_open_ids()
                    .into_iter()
                    .filter(|id| Some(*id) != active),
            );
        }
        for id in ids {
            let client = {
                let inner = self.inner.borrow();
                inner
                    .order
                    .contains(&id)
                    .then(|| inner.panel(id))
                    .flatten()
                    .map(|panel| panel.client)
            };
            if let Some(client) = client
                && self.notify(client, DMN_CLOSE) == 0
            {
                self.set_open(id, false);
            }
        }
    }

    fn switch(&self, previous: Option<usize>, next: Option<usize>, explicit: bool) {
        if let Some(id) = next {
            let client = self.inner.borrow().panel(id).map(|panel| panel.client);
            if let Some(client) = client
                && unsafe { IsWindowVisible(client) } != 0
                && explicit
            {
                unsafe { SetFocus(client) };
            }
            if previous != next {
                self.queue(id, DMN_SWITCHIN);
            }
        }
        if let Some(id) = previous.filter(|&id| Some(id) != next) {
            self.queue(id, DMN_SWITCHOFF);
        }
    }

    fn queue(&self, id: usize, code: u32) {
        self.pending.borrow_mut().push((id, code));
        if !self.posted.replace(true) && unsafe { PostMessageW(self.frame, DISPATCH, 0, 0) } == 0 {
            self.posted.set(false);
        }
    }

    fn dispatch(&self) {
        self.posted.set(false);
        let pending = std::mem::take(&mut *self.pending.borrow_mut());
        for (id, code) in pending {
            let client = self.inner.borrow().panel(id).map(|panel| panel.client);
            if let Some(client) = client {
                self.notify(client, code);
            }
        }
    }

    fn notify(&self, client: HWND, code: u32) -> LRESULT {
        let header = NMHDR {
            hwndFrom: if matches!(code & 0xffff, DMN_CLOSE | DMN_DOCK | DMN_FLOAT) {
                self.owner
            } else {
                self.frame
            },
            idFrom: 0,
            code,
        };
        let mut class = [0; 16];
        const DIALOG_CLASS: &[u16] = &[
            b'#' as u16,
            b'3' as u16,
            b'2' as u16,
            b'7' as u16,
            b'7' as u16,
            b'0' as u16,
        ];
        let dialog = code == DMN_CLOSE
            && unsafe { GetClassNameW(client, class.as_mut_ptr(), class.len() as i32) } == 6
            && &class[..6] == DIALOG_CLASS;
        if dialog {
            unsafe { SetWindowLongPtrW(client, DWLP_MSGRESULT as i32, 0) };
        }
        let result = send(client, WM_NOTIFY, 0, &raw const header as isize);
        if dialog && live(client) {
            return unsafe { GetWindowLongPtrW(client, DWLP_MSGRESULT as i32) };
        }
        result
    }
}

unsafe extern "system" fn frame_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    let pointer = data as *const State;
    if message == WM_NCDESTROY {
        unsafe {
            RemovePropW(window, EDGE_PROPERTY);
            RemovePropW(window, CONTAINER_PROPERTY);
            RemoveWindowSubclass(window, Some(frame_proc), subclass);
        }
        let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
        unsafe { drop(Rc::from_raw(pointer)) };
        return result;
    }
    // A plugin can destroy its frame while processing a dock notification.
    unsafe { Rc::increment_strong_count(pointer) };
    let state = unsafe { Rc::from_raw(pointer) };
    match message {
        WM_SIZE => state.layout_children(),
        WM_CLOSE if state.floating_id.is_some() => {
            state.close_tabs(unsafe { GetKeyState(VK_SHIFT.into()) } < 0);
            return 0;
        }
        WM_NCLBUTTONDBLCLK if state.floating_id.is_some() && wparam == HTCAPTION as usize => {
            state.toggle_container();
            return 0;
        }
        WM_ENTERSIZEMOVE if state.floating_id.is_some() => {
            state.native_moving.set(false);
            let mut origin = RECT::default();
            let known = unsafe { GetWindowRect(window, &mut origin) } != 0;
            state.move_origin.set(known.then_some(origin));
        }
        WM_MOVING if state.floating_id.is_some() => state.native_moving.set(true),
        WM_EXITSIZEMOVE if state.floating_id.is_some() => state.finish_native_move(),
        WM_DPICHANGED
            if state.floating_id.is_some()
                && lparam != 0
                && unsafe { InSendMessageEx(null_mut()) == ISMEX_NOSEND } =>
        {
            state.dpi.set((wparam & 0xffff) as u32);
            if let Some(suggested) = dpi_rectangle(lparam) {
                move_window(
                    window,
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                );
            }
            state.layout_children();
            return 0;
        }
        WM_COMMAND if wparam & 0xffff == CLOSE && lparam as HWND == state.close => {
            state.close_tabs(unsafe { GetKeyState(VK_SHIFT.into()) } < 0);
            return 0;
        }
        WM_NOTIFY if lparam != 0 && unsafe { InSendMessageEx(null_mut()) == ISMEX_NOSEND } => {
            let header = unsafe { &*(lparam as *const NMHDR) };
            if header.hwndFrom == state.tabs && header.code == TCN_SELCHANGE {
                state.select_tab();
                return 0;
            }
        }
        DISPATCH => {
            state.dispatch();
            return 0;
        }
        CLIENT_GONE => {
            state.rebuild();
            unsafe { PostMessageW(state.owner, WM_SIZE, 0, 0) };
            return 0;
        }
        WM_CTLCOLORSTATIC if state.dark.get() && lparam as HWND == state.caption => {
            let dc = wparam as HDC;
            unsafe {
                SetBkColor(dc, 0x20_20_20);
                SetTextColor(dc, 0xe0_e0_e0);
                SetDCBrushColor(dc, 0x20_20_20);
                return GetStockObject(DC_BRUSH) as isize;
            }
        }
        WM_ERASEBKGND if state.dark.get() => {
            let dc = wparam as HDC;
            let mut rect = RECT::default();
            unsafe {
                GetClientRect(window, &mut rect);
                SetDCBrushColor(dc, 0x20_20_20);
                FillRect(dc, &rect, GetStockObject(DC_BRUSH));
            }
            return 1;
        }
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

unsafe extern "system" fn client_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    if message != WM_NCDESTROY {
        return unsafe { DefSubclassProc(window, message, wparam, lparam) };
    }
    unsafe { RemoveWindowSubclass(window, Some(client_proc), subclass) };
    let state = unsafe { Rc::from_raw(data as *const State) };
    state.inner.borrow_mut().forget_client(window);
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    unsafe { PostMessageW(state.frame, CLIENT_GONE, 0, 0) };
    result
}

unsafe extern "system" fn caption_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    let pointer = data as *const State;
    if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(window, Some(caption_proc), subclass) };
        let state = unsafe { Rc::from_raw(pointer) };
        state.finish_caption_drag(None);
        return unsafe { DefSubclassProc(window, message, wparam, lparam) };
    }
    unsafe { Rc::increment_strong_count(pointer) };
    let state = unsafe { Rc::from_raw(pointer) };
    match message {
        WM_NCHITTEST => return HTCLIENT as isize,
        WM_SETCURSOR => {
            unsafe { SetCursor(LoadCursorW(null_mut(), IDC_SIZEALL)) };
            return 1;
        }
        WM_LBUTTONDOWN => {
            state.start_caption_drag(lparam);
            return 0;
        }
        WM_LBUTTONUP => {
            state.finish_caption_drag(screen_point(window, lparam));
            return 0;
        }
        WM_LBUTTONDBLCLK => {
            state.finish_caption_drag(None);
            state.toggle_container();
            return 0;
        }
        WM_CANCELMODE | WM_CAPTURECHANGED => state.finish_caption_drag(None),
        WM_KEYDOWN if wparam == usize::from(VK_ESCAPE) => {
            state.finish_caption_drag(None);
            return 0;
        }
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

unsafe extern "system" fn tab_proc(
    window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM,
    subclass: usize, data: usize,
) -> LRESULT {
    let pointer = data as *const State;
    if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(window, Some(tab_proc), subclass) };
        let state = unsafe { Rc::from_raw(pointer) };
        state.finish_tab_drag(None);
        return unsafe { DefSubclassProc(window, message, wparam, lparam) };
    }
    unsafe { Rc::increment_strong_count(pointer) };
    let state = unsafe { Rc::from_raw(pointer) };
    match message {
        WM_LBUTTONDOWN => {
            let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
            if live(window) { state.start_tab_drag(lparam); }
            return result;
        }
        WM_LBUTTONUP if state.tab_drag.get().is_some() => {
            state.finish_tab_drag(screen_point(window, lparam));
        }
        WM_KEYDOWN if wparam == usize::from(VK_ESCAPE) => {
            state.finish_tab_drag(None);
            return 0;
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => state.finish_tab_drag(None),
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

unsafe extern "system" fn splitter_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    let pointer = data as *const State;
    if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(window, Some(splitter_proc), subclass) };
        let state = unsafe { Rc::from_raw(pointer) };
        state.finish_drag(false);
        return unsafe { DefSubclassProc(window, message, wparam, lparam) };
    }
    unsafe { Rc::increment_strong_count(pointer) };
    let state = unsafe { Rc::from_raw(pointer) };
    match message {
        WM_NCHITTEST => return HTCLIENT as isize,
        WM_SETCURSOR => {
            let cursor = if state.edge.vertical_splitter() {
                IDC_SIZEWE
            } else {
                IDC_SIZENS
            };
            unsafe { SetCursor(LoadCursorW(null_mut(), cursor)) };
            return 1;
        }
        WM_LBUTTONDOWN => {
            state.begin_drag(lparam);
            return 0;
        }
        WM_MOUSEMOVE if wparam & 1 != 0 => {
            state.update_drag(lparam);
            return 0;
        }
        WM_LBUTTONUP => {
            state.update_drag(lparam);
            state.finish_drag(true);
            return 0;
        }
        WM_CANCELMODE | WM_CAPTURECHANGED => state.finish_drag(false),
        WM_KEYDOWN if wparam == usize::from(VK_ESCAPE) => {
            state.finish_drag(false);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(window, &mut paint) };
            if !dc.is_null() {
                paint_splitter(&state, dc);
            }
            unsafe { EndPaint(window, &paint) };
            return 0;
        }
        WM_PRINTCLIENT if wparam != 0 => {
            paint_splitter(&state, wparam as HDC);
            return 0;
        }
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

fn paint_splitter(state: &State, dc: HDC) {
    let mut rect = RECT::default();
    unsafe { GetClientRect(state.splitter, &mut rect) };
    let palette = crate::divider::appearance(state.owner);
    crate::workbench::fill(dc, rect, palette.surface);
    crate::workbench::fill(
        dc,
        crate::divider::line(rect, !state.edge.vertical_splitter()),
        palette.border,
    );
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Sizes {
    left_width: Option<i32>,
    right_width: Option<i32>,
    top_height: Option<i32>,
    bottom_height: Option<i32>,
    panels: BTreeMap<String, SavedPlacement>,
    tabs: Vec<SavedPanel>,
    previous_edges: BTreeMap<String, Edge>,
    layout_version: u8,
}

impl Sizes {
    fn get(&self, edge: Edge) -> Option<i32> {
        match edge {
            Edge::Left => self.left_width,
            Edge::Right => self.right_width,
            Edge::Top => self.top_height,
            Edge::Bottom => self.bottom_height,
        }
        .filter(|size| (1..=MAX_SIZE_DIP).contains(size))
    }

    fn set(&mut self, edge: Edge, value: Option<i32>) {
        *match edge {
            Edge::Left => &mut self.left_width,
            Edge::Right => &mut self.right_width,
            Edge::Top => &mut self.top_height,
            Edge::Bottom => &mut self.bottom_height,
        } = value;
    }

    fn overlay(mut self, mut legacy: Self) -> Self {
        for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
            if self.get(edge).is_none() {
                self.set(edge, legacy.get(edge));
            }
        }
        if self.layout_version == 0 {
            // An older native layout may already have stored a moved panel.
            // Its position takes precedence over the original container.
            for tab in &mut legacy.tabs {
                if let Some(placement) = self.panels.get(&placement_key(&tab.module, tab.id)) {
                    match placement {
                        SavedPlacement::Docked { edge } => tab.container = *edge as u16,
                        SavedPlacement::Floating { .. } if tab.container < 4 => {
                            tab.container = u16::MAX;
                        }
                        _ => {}
                    }
                }
            }
            legacy.tabs.retain(|old| {
                !self
                    .tabs
                    .iter()
                    .any(|tab| tab.id == old.id && same_name(&tab.module, &old.module))
            });
            self.tabs.extend(legacy.tabs);
            legacy.panels.append(&mut self.panels);
            self.panels = legacy.panels;
            legacy.previous_edges.append(&mut self.previous_edges);
            self.previous_edges = legacy.previous_edges;
        }
        self
    }
}

fn size_path() -> Option<PathBuf> {
    crate::identity::profile_dir().map(|directory| directory.join("plugin-dock-layout.json"))
}

fn placement_key(module: &str, id: i32) -> String {
    format!("{}:{id}", module.to_lowercase())
}

pub fn same_name(left: &str, right: &str) -> bool {
    if left.is_ascii() && right.is_ascii() {
        return left.eq_ignore_ascii_case(right);
    }
    let left: Vec<_> = left.encode_utf16().collect();
    let right: Vec<_> = right.encode_utf16().collect();
    unsafe {
        CompareStringOrdinal(
            left.as_ptr(),
            left.len() as i32,
            right.as_ptr(),
            right.len() as i32,
            1,
        ) == CSTR_EQUAL
    }
}

#[derive(Default)]
pub struct RestoreLayout {
    sizes: Sizes,
    keep_no_session: bool,
}

impl RestoreLayout {
    pub fn load(profile: &Path) -> io::Result<Self> {
        let native = read_sizes(&profile.join("plugin-dock-layout.json"))?;
        let mut legacy = match read_legacy(profile) {
            Ok(legacy) => legacy,
            Err(_) if native.is_some() => Self::default(),
            Err(error) => return Err(error),
        };
        if let Some(native) = native {
            legacy.sizes = native.overlay(legacy.sizes);
        }
        if let Ok(extra)=crate::preferences::extra::Settings::read(profile){legacy.keep_no_session=extra.keep_panels_without_session[7];}
        Ok(legacy)
    }

    pub fn tabs(&self, no_session: bool) -> &[SavedPanel] {
        if no_session && !self.keep_no_session {
            &[]
        } else {
            &self.sizes.tabs
        }
    }

    pub fn placement(
        &self,
        module: &str,
        id: i32,
    ) -> (Option<SavedPlacement>, Option<u16>, Option<Edge>) {
        let key = placement_key(module, id);
        let mut placement = self.sizes.panels.get(&key).copied();
        if placement.is_none() && !module.is_ascii() {
            placement = self
                .sizes
                .panels
                .get(&format!("{}:{id}", module.to_ascii_lowercase()))
                .copied();
        }
        let tab = self
            .sizes
            .tabs
            .iter()
            .find(|tab| tab.id == id && same_name(&tab.module, module));
        let floating = tab.filter(|tab| tab.container >= 4 && tab.container < u16::MAX);
        let placement = placement.filter(|saved| match saved {
            SavedPlacement::Floating { bounds } => bounds.valid(),
            _ => true,
        });
        (
            placement,
            floating.map(|tab| tab.container),
            self.sizes.previous_edges.get(&key).copied(),
        )
    }

    pub fn reserves(&self, container: u16) -> bool {
        self.sizes.tabs.iter().any(|tab| tab.container == container)
    }

    pub fn save(&self, groups: &[Group], no_session: bool) -> io::Result<()> {
        if no_session && !self.keep_no_session {
            return Ok(());
        }
        let snapshot: Vec<_> = groups
            .iter()
            .filter_map(|group| {
                let tabs = group.saved_tabs();
                let placement = group.0.current_placement()?;
                (!tabs.is_empty()).then_some((tabs, placement, group.edge()))
            })
            .collect();
        if snapshot.is_empty() {
            return Ok(());
        }
        save_layout(|sizes| {
            sizes.layout_version = 1;
            for (tabs, placement, previous) in snapshot {
                let container = tabs[0].container;
                sizes.tabs.retain_mut(|old| {
                    if old.container == container && tabs.iter().any(|tab| tab.active) {
                        old.active = false;
                    }
                    !tabs
                        .iter()
                        .any(|tab| tab.id == old.id && same_name(&tab.module, &old.module))
                });
                for tab in &tabs {
                    let key = placement_key(&tab.module, tab.id);
                    sizes.panels.insert(key.clone(), placement);
                    if matches!(placement, SavedPlacement::Floating { .. }) {
                        sizes.previous_edges.insert(key, previous);
                    } else {
                        sizes.previous_edges.remove(&key);
                    }
                }
                sizes.tabs.extend(tabs);
            }
        })
    }
}

fn read_legacy(profile: &Path) -> io::Result<RestoreLayout> {
    use crate::shortcuts_xml::read_profile;
    read_profile(profile, "config.xml", |root| {
        let mut legacy = RestoreLayout::default();
        let Some(config) = root.children("GUIConfigs").next() else {
            return Ok(legacy);
        };
        for entry in config.children("GUIConfig") {
            match entry.attribute("name")?.as_deref() {
                Some("multiInst") => {
                    legacy.keep_no_session =
                        entry.attribute("pluginPanels")?.as_deref() == Some("yes");
                }
                Some("DockingManager") => {
                    for (edge, size) in [
                        (Edge::Left, "leftWidth"),
                        (Edge::Right, "rightWidth"),
                        (Edge::Top, "topHeight"),
                        (Edge::Bottom, "bottomHeight"),
                    ] {
                        legacy.sizes.set(edge, entry.number(size)?);
                    }
                    let mut floats = BTreeMap::new();
                    for element in entry.children("FloatingWindow") {
                        if let Some(id) = element
                            .number::<u16>("cont")?
                            .filter(|id| (4..50).contains(id))
                        {
                            let bounds = FloatingBounds {
                                x: element.number("x")?.unwrap_or(0),
                                y: element.number("y")?.unwrap_or(0),
                                width_dip: element.number("width")?.unwrap_or(100),
                                height_dip: element.number("height")?.unwrap_or(100),
                            };
                            if bounds.valid() {
                                floats.insert(id, bounds);
                            }
                        }
                    }
                    for element in entry.children("PluginDlg") {
                        let Some(module) = element
                            .attribute("pluginName")?
                            .filter(|name| !name.is_empty())
                        else {
                            continue;
                        };
                        let Some(id) = element.number::<i32>("id")?.filter(|id| *id >= 0) else {
                            continue;
                        };
                        let container = element.number::<u16>("curr")?.unwrap_or(0);
                        let placement = Edge::from_container(container)
                            .map(|edge| SavedPlacement::Docked { edge })
                            .or_else(|| {
                                floats
                                    .get(&container)
                                    .copied()
                                    .map(|bounds| SavedPlacement::Floating { bounds })
                            });
                        if container >= 50 || legacy.sizes.tabs.len() >= MAX_PANELS {
                            continue;
                        }
                        let key = placement_key(&module, id);
                        if let Some(placement) = placement {
                            legacy.sizes.panels.insert(key.clone(), placement);
                        }
                        if let Some(prev) = element.number("prev")?.and_then(Edge::from_container) {
                            legacy.sizes.previous_edges.insert(key, prev);
                        }
                        let open = element.attribute("isVisible")?.as_deref() == Some("yes");
                        legacy.sizes.tabs.push(SavedPanel {
                            module,
                            id,
                            container,
                            open,
                            active: false,
                        });
                    }
                    for element in entry.children("ActiveTabs") {
                        let Some(container) = element.number::<u16>("cont")? else {
                            continue;
                        };
                        let Some(index) = element.number::<usize>("activeTab")? else {
                            continue;
                        };
                        if let Some(tab) = legacy
                            .sizes
                            .tabs
                            .iter_mut()
                            .filter(|tab| tab.container == container && tab.open)
                            .nth(index)
                        {
                            tab.active = true;
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(legacy)
    })
}

fn load_sizes() -> io::Result<Sizes> {
    let Some(path) = size_path() else {
        return Ok(Sizes::default());
    };
    let profile = path
        .parent()
        .expect("dock layout path includes the profile");
    RestoreLayout::load(profile).map(|layout| layout.sizes)
}

fn read_sizes(path: &Path) -> io::Result<Option<Sizes>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(PROFILE_LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > PROFILE_LIMIT {
        return Err(io::Error::other("Dock settings exceed the profile limit."));
    }
    Ok(Some(serde_json::from_slice(&bytes)?))
}

fn save_size(edge: Edge, value: Option<i32>) -> io::Result<()> {
    save_layout(|sizes| sizes.set(edge, value))
}

fn save_layout(change: impl FnOnce(&mut Sizes)) -> io::Result<()> {
    let Some(path) = size_path() else {
        return Ok(());
    };
    let directory = path
        .parent()
        .expect("dock layout path includes the profile");
    fs::create_dir_all(directory)?;
    let _lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(directory.join("plugin-dock-layout.lock"))?;
    let mut sizes = load_sizes()?;
    change(&mut sizes);
    let data = serde_json::to_string_pretty(&sizes)?;
    if data.len() as u64 > PROFILE_LIMIT {
        return Err(io::Error::other("Dock settings exceed the profile limit."));
    }
    crate::document::save(&path, &data, crate::document::Encoding::Utf8)
}

fn create_floating_frame(
    owner: HWND,
    point: Option<POINT>,
    restored: Option<FloatingBounds>,
) -> HWND {
    let mut owner_rect = RECT::default();
    unsafe { GetWindowRect(owner, &mut owner_rect) };
    let mut monitor = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        rcWork: owner_rect,
        ..Default::default()
    };
    let anchor = restored
        .map(|bounds| POINT {
            x: bounds.x,
            y: bounds.y,
        })
        .or(point);
    let display = unsafe {
        if let Some(anchor) = anchor {
            MonitorFromPoint(anchor, MONITOR_DEFAULTTONEAREST)
        } else {
            MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST)
        }
    };
    unsafe { GetMonitorInfoW(display, &mut monitor) };
    let work = monitor.rcWork;
    let dpi = window_dpi(owner);
    let (x, y, width, height) = floating_box(owner_rect, work, point, restored, dpi);
    let frame = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("STATIC"),
            null(),
            (WS_OVERLAPPEDWINDOW & !WS_MINIMIZEBOX) | WS_CLIPCHILDREN,
            x,
            y,
            width,
            height,
            owner,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if !frame.is_null() && restored.is_some() && window_dpi(frame) != dpi {
        let (x, y, width, height) =
            floating_box(owner_rect, work, point, restored, window_dpi(frame));
        move_window(frame, x, y, width, height);
    }
    frame
}

fn floating_box(
    owner: RECT,
    work: RECT,
    point: Option<POINT>,
    restored: Option<FloatingBounds>,
    dpi: u32,
) -> (i32, i32, i32, i32) {
    let (width_dip, height_dip) =
        restored.map_or((420, 300), |bounds| (bounds.width_dip, bounds.height_dip));
    let width = scale(width_dip, dpi)
        .max(1)
        .min((work.right - work.left).max(1));
    let height = scale(height_dip, dpi)
        .max(1)
        .min((work.bottom - work.top).max(1));
    let (x, y) = if let Some(bounds) = restored {
        (bounds.x, bounds.y)
    } else if let Some(point) = point {
        (point.x - width / 2, point.y - scale(16, dpi))
    } else {
        (
            (owner.left + owner.right - width) / 2,
            (owner.top + owner.bottom - height) / 2,
        )
    };
    (
        x.clamp(work.left, (work.right - width).max(work.left)),
        y.clamp(work.top, (work.bottom - height).max(work.top)),
        width,
        height,
    )
}

fn pixels_to_dip(pixels: i32, dpi: u32) -> i32 {
    let dpi = i64::from(dpi.max(1));
    ((i64::from(pixels) * 96 + dpi / 2) / dpi) as i32
}

fn screen_point(window: HWND, lparam: LPARAM) -> Option<POINT> {
    let mut point = POINT {
        x: i32::from(lparam as i16),
        y: i32::from((lparam >> 16) as i16),
    };
    let mapped = unsafe {
        SetLastError(0);
        MapWindowPoints(window, null_mut(), &mut point, 1) != 0 || GetLastError() == 0
    };
    mapped.then_some(point)
}

fn container_at(owner: HWND, point: POINT) -> Option<u16> {
    // Floating frames/captions use STATIC. WindowFromPoint can deliberately
    // skip static controls and return the window underneath, so inspect the
    // owner's visible floating frames in z order before walking child hits.
    let mut floating = unsafe { GetTopWindow(null_mut()) };
    while !floating.is_null() {
        let tag = unsafe { GetPropW(floating, CONTAINER_PROPERTY) } as usize;
        if tag != 0 && unsafe { GetWindow(floating, GW_OWNER) } == owner
            && unsafe { IsWindowVisible(floating) } != 0
        {
            let mut bounds = RECT::default();
            if unsafe { GetWindowRect(floating, &mut bounds) } != 0 && point_in(bounds, point) {
                return u16::try_from(tag - 1).ok();
            }
        }
        floating = unsafe { GetWindow(floating, GW_HWNDNEXT) };
    }
    let mut window = unsafe { WindowFromPoint(point) };
    if window.is_null() || unsafe { GetAncestor(window, GA_ROOTOWNER) } != owner { return None }
    while !window.is_null() && window != owner {
        let tag = unsafe { GetPropW(window, CONTAINER_PROPERTY) } as usize;
        if tag != 0 { return u16::try_from(tag - 1).ok() }
        window = unsafe { GetParent(window) };
    }
    None
}

fn docking_target(owner: HWND, point: POINT) -> Option<Edge> {
    let mut bounds = RECT::default();
    if unsafe { IsWindowVisible(owner) == 0 || GetClientRect(owner, &mut bounds) == 0 } {
        return None;
    }
    unsafe { MapWindowPoints(owner, null_mut(), (&raw mut bounds).cast::<POINT>(), 2) };
    if !point_in(bounds, point) {
        return None;
    }
    let mut child = unsafe { GetWindow(owner, GW_CHILD) };
    while !child.is_null() {
        let tag = unsafe { GetPropW(child, EDGE_PROPERTY) } as usize;
        if (1..=4).contains(&tag) && unsafe { IsWindowVisible(child) } != 0 {
            let mut dock = RECT::default();
            if unsafe { GetWindowRect(child, &mut dock) } != 0 && point_in(dock, point) {
                return Edge::from_mask(((tag - 1) as u32) << 28);
            }
        }
        child = unsafe { GetWindow(child, GW_HWNDNEXT) };
    }
    let rtl = unsafe { GetWindowLongW(owner, GWL_EXSTYLE) } as u32 & WS_EX_LAYOUTRTL != 0;
    let horizontal = if rtl {
        [Edge::Right, Edge::Left]
    } else {
        [Edge::Left, Edge::Right]
    };
    let distances = [
        (point.x - bounds.left, horizontal[0]),
        (bounds.right - 1 - point.x, horizontal[1]),
        (point.y - bounds.top, Edge::Top),
        (bounds.bottom - 1 - point.y, Edge::Bottom),
    ];
    let threshold = scale(48, window_dpi(owner))
        .min((bounds.right - bounds.left).min(bounds.bottom - bounds.top) / 3);
    distances
        .into_iter()
        .min_by_key(|(distance, _)| *distance)
        .and_then(|(distance, edge)| (distance < threshold).then_some(edge))
}

fn point_in(rect: RECT, point: POINT) -> bool {
    (rect.left..rect.right).contains(&point.x) && (rect.top..rect.bottom).contains(&point.y)
}

fn dpi_rectangle(lparam: LPARAM) -> Option<RECT> {
    let pointer = lparam as *const RECT;
    if pointer.is_null() || !pointer.is_aligned() {
        return None;
    }
    let mut region = MEMORY_BASIC_INFORMATION::default();
    if unsafe {
        VirtualQuery(
            pointer.cast(),
            &mut region,
            size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    } == 0
        || region.State != MEM_COMMIT
        || region.Protect & (PAGE_GUARD | PAGE_NOACCESS) != 0
    {
        return None;
    }
    let end = (pointer as usize).checked_add(size_of::<RECT>())?;
    let limit = (region.BaseAddress as usize).checked_add(region.RegionSize)?;
    (end <= limit).then(|| unsafe { pointer.read() })
}

fn create_child(owner: HWND, class: *const u16, title: *const u16, id: usize, style: u32) -> HWND {
    unsafe {
        CreateWindowExW(
            0,
            class,
            title,
            WS_CHILD | style,
            0,
            0,
            0,
            0,
            owner,
            id as _,
            GetModuleHandleW(null()),
            null(),
        )
    }
}

fn attach(client: HWND, frame: HWND, style: u32) -> bool {
    let top_level =
        WS_POPUP | WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
    let child_style = (style & !top_level) | WS_CHILD;
    unsafe {
        SetLastError(0);
        if SetWindowLongW(client, GWL_STYLE, child_style as i32) == 0 && GetLastError() != 0 {
            return false;
        }
        SetLastError(0);
        if SetParent(client, frame).is_null() && GetLastError() != 0 {
            SetWindowLongW(client, GWL_STYLE, style as i32);
            return false;
        }
        SetWindowPos(
            client,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
    live(client)
}

fn window_text(window: HWND) -> String {
    let length = unsafe { GetWindowTextLengthW(window) }.max(0) + 1;
    let mut text = vec![0; length as usize];
    let used = unsafe { GetWindowTextW(window, text.as_mut_ptr(), length) }.max(0);
    String::from_utf16_lossy(&text[..used as usize])
}

fn move_window(window: HWND, x: i32, y: i32, width: i32, height: i32) {
    crate::workbench::move_child(window, x, y, width, height);
}

fn show_window(window: HWND, show: bool) {
    let visible = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32 & WS_VISIBLE != 0;
    if visible != show {
        unsafe { ShowWindow(window, if show { SW_SHOWNA } else { SW_HIDE }) };
    }
}

fn live(window: HWND) -> bool {
    !window.is_null() && unsafe { IsWindow(window) } != 0
}

fn send(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}
