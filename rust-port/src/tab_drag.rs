use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    io,
    ptr::null,
    rc::Rc,
};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        COLOR_HIGHLIGHT, DC_BRUSH, DEFAULT_GUI_FONT, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE,
        DT_VCENTER, DrawTextW, FillRect, GetDC, GetStockObject, GetSysColorBrush, HDC,
        InvalidateRect, MapWindowPoints, ReleaseDC, SelectObject, SetBkMode, SetDCBrushColor,
        SetTextColor, TRANSPARENT,
    },
    UI::{
        Controls::*,
        Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture, VK_DELETE, VK_ESCAPE},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};
use windows_sys::core::w;

use crate::{
    tab_colors::{self, Decorations, FileIcon},
    tooltips::Tooltips,
    workbench::{self, Palette},
};

pub const REORDER_NOTIFY: u32 = TCN_FIRST.wrapping_sub(10);
pub const CLICK_NOTIFY: u32 = TCN_FIRST.wrapping_sub(11);
pub const PIN_NOTIFY: u32 = TCN_FIRST.wrapping_sub(12);
pub const SELECT_NOTIFY: u32 = TCN_FIRST.wrapping_sub(13);
pub const HOVER_NOTIFY:u32=TCN_FIRST.wrapping_sub(14);
pub const EMPTY_STRIP: usize = usize::MAX;
const LIST_STYLE: u32 = WS_CHILD
    | WS_VISIBLE
    | WS_TABSTOP
    | WS_CLIPSIBLINGS
    | LVS_REPORT
    | LVS_SINGLESEL
    | LVS_SHOWSELALWAYS
    | LVS_OWNERDRAWFIXED
    | LVS_NOSORTHEADER
    | LVS_SHAREIMAGELISTS;

#[repr(C)]
pub struct ReorderNotification {
    pub header: NMHDR,
    pub from: usize,
    pub to: usize,
}

#[repr(C)]
pub struct ClickNotification {
    pub header: NMHDR,
    pub index: usize,
}

const SUBCLASS_ID: usize = 1;
const DRAG_PROPERTY: *const u16 = w!("notex.TabDrag");
const LEFT_BUTTON: usize = 1;
const SHIFT_OR_CONTROL: usize = 4 | 8;
const HEADER_BACKGROUND: *const u16 = w!("notex.HeaderBackground");
const HEADER_TEXT: *const u16 = w!("notex.HeaderText");
/// The name of a group of documents, with the space above that sets the group apart.
const GROUP_HEIGHT: i32 = 36;
const GROUP_LABEL_HEIGHT: i32 = 24;

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Buttons {
    pub close: bool,
    pub pin: bool,
    pub inactive: bool,
    pub pinned_only: bool,
}

impl Default for Buttons {
    fn default() -> Self {
        Self {
            close: true,
            pin: true,
            inactive: false,
            pinned_only: false,
        }
    }
}

impl Buttons {
    pub fn shows_close(self, highlighted: bool) -> bool {
        self.close && (highlighted || self.inactive)
    }

    pub fn shows_pin(self, highlighted: bool, pinned: bool) -> bool {
        self.pin && (highlighted || self.inactive) && (!self.pinned_only || pinned)
    }
}

pub fn button_bounds(tab: RECT, dpi: u32, slot: i32) -> RECT {
    let scale = |pixels| crate::dpi::scale(pixels, dpi);
    let edge = tab.right - scale(10 + slot * 17);
    let middle = tab.top + (tab.bottom - tab.top) / 2;
    let half = scale(7);
    RECT {
        left: (edge - half * 2).max(tab.left),
        top: (middle - half).max(tab.top),
        right: edge,
        bottom: (middle + half).min(tab.bottom),
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct ButtonTarget {
    index: usize,
    identity: isize,
    notification: u32,
    slot: i32,
}

#[derive(Clone, Copy)]
struct Press {
    from: usize,
    count: usize,
    identity: isize,
    point: POINT,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Target {
    index: usize,
    y: i32,
    left: i32,
    right: i32,
}

#[derive(Clone, Copy, Default)]
enum Gesture {
    #[default]
    Idle,
    Pressed(Press),
    Dragging(Press, Option<Target>),
}

#[derive(Clone)]
pub struct PaintRow {
    pub label: Rc<[u16]>,
    pub color: Option<u8>,
    pub modified: bool,
    pub pinned: bool,
    pub file: FileIcon,
}

#[derive(Clone, Copy, Default)]
pub struct PaintStyle {
    pub dark: bool,
    pub high_contrast: bool,
    pub focused: bool,
    pub colors: [u32; tab_colors::COUNT as usize],
}

struct State {
    background: Cell<Option<u32>>,
    caption: Cell<*const u16>,
    gesture: Cell<Gesture>,
    drag_enabled: Cell<bool>,
    double_click_closes: Cell<bool>,
    buttons: Cell<Buttons>,
    button_pressed: Cell<Option<ButtonTarget>>,
    rows: RefCell<HashMap<usize, PaintRow>>,
    paint: Cell<PaintStyle>,
    dpi: Cell<u32>,
    row_images: Cell<HIMAGELIST>,
    hovered: Cell<Option<usize>>,
    tooltip: Tooltips,
    tooltip_target: Cell<Option<ButtonTarget>>,
}

pub fn write_item(
    window: HWND,
    message: u32,
    index: usize,
    id: usize,
    mut text: Vec<u16>,
    row: PaintRow,
) -> io::Result<()> {
    let state = unsafe { GetPropW(window, DRAG_PROPERTY).cast::<State>().as_ref() }
        .ok_or_else(|| io::Error::other("Could not find the document sidebar"))?;
    // Updating the native item can repaint it synchronously.
    let previous = state.rows.borrow_mut().insert(id, row);
    let mut item = LVITEMW {
        mask: LVIF_TEXT | LVIF_PARAM,
        iItem: index as i32,
        pszText: text.as_mut_ptr(),
        lParam: id as isize,
        ..Default::default()
    };
    let result = send(window, message, 0, (&raw mut item) as isize);
    if (message == LVM_INSERTITEMW && result == -1) || (message == LVM_SETITEMW && result == 0) {
        let mut rows = state.rows.borrow_mut();
        if let Some(previous) = previous {
            rows.insert(id, previous);
        } else {
            rows.remove(&id);
        }
        return Err(io::Error::other("Could not update the tab"));
    }
    invalidate(window);
    Ok(())
}

pub fn delete_item(window: HWND, index: usize, id: usize) -> io::Result<()> {
    if send(window, LVM_DELETEITEM, index, 0) == 0 {
        return Err(io::Error::other("Could not remove the tab"));
    }
    if let Some(state) = unsafe { GetPropW(window, DRAG_PROPERTY).cast::<State>().as_ref() } {
        state.rows.borrow_mut().remove(&id);
    }
    Ok(())
}

pub fn set_paint_style(window: HWND, style: PaintStyle) {
    if let Some(state) = unsafe { GetPropW(window, DRAG_PROPERTY).cast::<State>().as_ref() } {
        state.paint.set(style);
        invalidate(window);
    }
}

pub fn draw_item(item: &DRAWITEMSTRUCT) -> bool {
    if item.CtlType != ODT_LISTVIEW {
        return false;
    }
    let state = unsafe {
        GetPropW(item.hwndItem, DRAG_PROPERTY)
            .cast::<State>()
            .as_ref()
    };
    let Some(state) = state else {
        return false;
    };
    let row = state.rows.borrow().get(&item.itemData).cloned();
    let Some(row) = row else {
        return false;
    };
    let style = state.paint.get();
    let selected = item.itemState & ODS_SELECTED != 0;
    let highlighted = selected || state.hovered.get() == Some(item.itemID as usize);
    let buttons = state.buttons.get();
    tab_colors::draw(
        item,
        &row.label,
        style.dark,
        style.high_contrast,
        row.color
            .filter(|_| !style.high_contrast)
            .and_then(|color| style.colors.get(usize::from(color)).copied()),
        Decorations {
            selected,
            focused: style.focused,
            modified: row.modified,
            pinned: row.pinned,
            file: row.file,
            close: buttons.shows_close(highlighted),
            pin: buttons
                .shows_pin(highlighted, row.pinned)
                .then_some(row.pinned),
        },
        state.dpi.get(),
    );
    true
}

pub fn create(
    owner: HWND,
    instance: windows_sys::Win32::Foundation::HINSTANCE,
) -> io::Result<HWND> {
    let list = unsafe {
        CreateWindowExW(
            0,
            WC_LISTVIEWW,
            w!("Open Editors"),
            LIST_STYLE,
            0,
            0,
            0,
            0,
            owner,
            std::ptr::null_mut(),
            instance,
            null(),
        )
    };
    if list.is_null() {
        return Err(io::Error::last_os_error());
    }
    let column = LVCOLUMNW {
        mask: LVCF_TEXT | LVCF_WIDTH,
        pszText: crate::ui_text::tr_w(w!("Open Editors")).cast_mut(),
        ..Default::default()
    };
    send(
        list,
        LVM_SETEXTENDEDLISTVIEWSTYLE,
        0,
        (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_LABELTIP) as isize,
    );
    if send(list, LVM_INSERTCOLUMNW, 0, &raw const column as isize) < 0 {
        unsafe { DestroyWindow(list) };
        return Err(io::Error::other(
            "Could not create the document sidebar column.",
        ));
    }
    let header = send(list, LVM_GETHEADER, 0, 0) as HWND;
    if !header.is_null() {
        unsafe { SetWindowSubclass(header, Some(header_proc), SUBCLASS_ID, 0) };
    }
    if let Err(error) = attach(list, instance) {
        unsafe { DestroyWindow(list) };
        return Err(error);
    }
    Ok(list)
}

pub fn fit_column(window: HWND, title: *const u16) {
    let state = unsafe { GetPropW(window, DRAG_PROPERTY) }.cast::<State>();
    let title_changed = unsafe { state.as_ref() }.is_none_or(|state| state.caption.get() != title);
    if title_changed {
        let column = LVCOLUMNW {
            mask: LVCF_TEXT,
            pszText: title.cast_mut(),
            ..Default::default()
        };
        if send(window, LVM_SETCOLUMNW, 0, &raw const column as isize) != 0
            && let Some(state) = unsafe { state.as_ref() }
        {
            state.caption.set(title);
        }
    }
    let mut client = RECT::default();
    unsafe { GetClientRect(window, &mut client) };
    let width = client.right.max(0) as isize;
    let width_changed = send(window, LVM_GETCOLUMNWIDTH, 0, 0) != width;
    if width_changed {
        send(window, LVM_SETCOLUMNWIDTH, 0, width);
    }
    if title_changed || width_changed {
        // The new width affects the custom row background and its right-aligned buttons.
        invalidate(window);
        let header = send(window, LVM_GETHEADER, 0, 0) as HWND;
        if !header.is_null() {
            invalidate(header);
        }
    }
}

pub fn preferred_height(window: HWND, rows: usize, dpi: u32) -> i32 {
    let header = send(window, LVM_GETHEADER, 0, 0) as HWND;
    let mut bounds = RECT::default();
    unsafe { GetWindowRect(header, &mut bounds) };
    let header_height = (bounds.bottom - bounds.top).max(crate::dpi::scale(GROUP_HEIGHT, dpi));
    let row_height = item_rect(window, 0).map_or_else(
        || crate::dpi::scale(crate::ui_design::SIDEBAR_ROW, dpi),
        |bounds| bounds.bottom - bounds.top,
    );
    header_height + row_height * rows.min(6) as i32 + crate::dpi::scale(4, dpi)
}

pub fn set_background(window: HWND, background: u32, text: u32) {
    let state = unsafe { GetPropW(window, DRAG_PROPERTY) }.cast::<State>();
    if let Some(state) = unsafe { state.as_ref() } {
        state.background.set(Some(background));
    }
    send(window, LVM_SETBKCOLOR, 0, background as isize);
    let header = send(window, LVM_GETHEADER, 0, 0) as HWND;
    unsafe {
        SetPropW(header, HEADER_BACKGROUND, (background as usize + 1) as _);
        SetPropW(header, HEADER_TEXT, (text as usize + 1) as _);
    }
    invalidate(header);
    invalidate(window);
}

pub fn draw_empty_background(draw: &NMCUSTOMDRAW) -> Option<LRESULT> {
    let window = draw.hdr.hwndFrom;
    let state = unsafe { GetPropW(window, DRAG_PROPERTY) }.cast::<State>();
    let background = unsafe { state.as_ref() }?.background.get()?;
    match draw.dwDrawStage {
        CDDS_PREPAINT => Some(CDRF_NOTIFYPOSTPAINT as LRESULT),
        CDDS_POSTPAINT if !draw.hdc.is_null() => {
            let mut blank = RECT::default();
            if unsafe { GetClientRect(window, &mut blank) } != 0 {
                let start = if let Some(last) = item_count(window).checked_sub(1) {
                    item_rect(window, last).map_or(blank.bottom, |row| row.bottom)
                } else {
                    let header = send(window, LVM_GETHEADER, 0, 0) as HWND;
                    let mut bounds = RECT::default();
                    if !header.is_null() && unsafe { GetWindowRect(header, &mut bounds) } != 0 {
                        unsafe {
                            MapWindowPoints(
                                std::ptr::null_mut(),
                                window,
                                (&raw mut bounds).cast(),
                                2,
                            )
                        };
                    }
                    bounds.bottom
                };
                // Use the same background as the owner-drawn file rows. The
                // themed ListView can paint an edge below its last item.
                blank.top = start.clamp(blank.top, blank.bottom);
                if blank.top < blank.bottom {
                    workbench::fill(draw.hdc, blank, background);
                }
            }
            Some(CDRF_DODEFAULT as LRESULT)
        }
        _ => Some(CDRF_DODEFAULT as LRESULT),
    }
}

/// Paints the header of a document group. Other headers answer false.
pub fn draw_group(header: HWND, dc: HDC, bounds: RECT, font: windows_sys::Win32::Graphics::Gdi::HFONT, dpi: u32) -> bool {
    let [background, foreground] = [HEADER_BACKGROUND, HEADER_TEXT].map(|name| unsafe { GetPropW(header, name) } as usize);
    if background == 0 || foreground == 0 {
        return false;
    }
    let mut text = [0u16; 64];
    let mut item = HDITEMW { mask: HDI_TEXT, pszText: text.as_mut_ptr(), cchTextMax: text.len() as i32, ..Default::default() };
    send(header, HDM_GETITEMW, 0, &raw mut item as isize);
    let length = text.iter().position(|&unit| unit == 0).unwrap_or(text.len());
    let scale = |pixels| crate::dpi::scale(pixels, dpi);
    workbench::fill(dc, bounds, (background - 1) as u32);
    let label = RECT {
        left: bounds.left + scale(crate::ui_design::SIDEBAR_LABEL),
        right: bounds.right - scale(crate::ui_design::SIDEBAR_INSET),
        top: (bounds.bottom - scale(GROUP_LABEL_HEIGHT)).max(bounds.top),
        ..bounds
    };
    workbench::sidebar_label(dc, font, &text[..length], label, (foreground - 1) as u32);
    true
}

/// Gives the list's header the height of a group label.
unsafe extern "system" fn header_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    _: usize,
) -> LRESULT {
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    if message == HDM_LAYOUT && lparam != 0 && result != 0 {
        let layout = unsafe { &*(lparam as *const HDLAYOUT) };
        if !layout.prc.is_null() && !layout.pwpos.is_null() {
            let (area, place) = unsafe { (&mut *layout.prc, &mut *layout.pwpos) };
            let height = crate::dpi::scale(GROUP_HEIGHT, crate::dpi::window_dpi(window));
            area.top += height - place.cy;
            place.cy = height;
        }
    } else if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(window, Some(header_proc), subclass) };
    }
    result
}

fn draw_header(notification: &NMCUSTOMDRAW) -> Option<LRESULT> {
    let header = notification.hdr.hwndFrom;
    let background = unsafe { GetPropW(header, HEADER_BACKGROUND) } as usize;
    if background == 0 {
        return None;
    }
    if notification.dwDrawStage == CDDS_PREPAINT {
        return Some(CDRF_NOTIFYITEMDRAW as isize);
    }
    if notification.dwDrawStage != CDDS_ITEMPREPAINT {
        return None;
    }
    let mut text = [0u16; 64];
    let mut item = HDITEMW {
        mask: HDI_TEXT,
        pszText: text.as_mut_ptr(),
        cchTextMax: text.len() as i32,
        ..Default::default()
    };
    send(
        header,
        HDM_GETITEMW,
        notification.dwItemSpec,
        &raw mut item as isize,
    );
    let dc = notification.hdc;
    let bounds = notification.rc;
    let mut label = RECT {
        left: bounds.left + crate::dpi::scale(14, crate::dpi::window_dpi(header)),
        ..bounds
    };
    let foreground = unsafe { GetPropW(header, HEADER_TEXT) } as usize;
    unsafe {
        let brush = SetDCBrushColor(dc, (background - 1) as u32);
        FillRect(dc, &bounds, GetStockObject(DC_BRUSH));
        SetDCBrushColor(dc, brush);
        let font = send(header, WM_GETFONT, 0, 0);
        let old_font = SelectObject(
            dc,
            if font == 0 {
                GetStockObject(DEFAULT_GUI_FONT)
            } else {
                font as _
            },
        );
        let old_mode = SetBkMode(dc, TRANSPARENT as i32);
        let old_color = SetTextColor(dc, foreground.saturating_sub(1) as u32);
        DrawTextW(
            dc,
            text.as_ptr(),
            -1,
            &mut label,
            DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        SetTextColor(dc, old_color);
        SetBkMode(dc, old_mode);
        SelectObject(dc, old_font);
    }
    Some(CDRF_SKIPDEFAULT as isize)
}

fn attach(tab_bar: HWND, instance: HINSTANCE) -> io::Result<()> {
    if !unsafe { GetPropW(tab_bar, DRAG_PROPERTY) }.is_null() {
        return Ok(());
    }
    let state = Box::new(State {
        background: Cell::new(None),
        caption: Cell::new(std::ptr::null()),
        gesture: Cell::new(Gesture::Idle),
        drag_enabled: Cell::new(true),
        double_click_closes: Cell::new(false),
        buttons: Cell::new(Buttons::default()),
        button_pressed: Cell::new(None),
        rows: RefCell::new(HashMap::new()),
        paint: Cell::new(PaintStyle::default()),
        dpi: Cell::new(0),
        row_images: Cell::new(0),
        hovered: Cell::new(None),
        tooltip: Tooltips::new(tab_bar, instance),
        tooltip_target: Cell::new(None),
    });
    let data = &raw const *state as usize;
    if unsafe { SetPropW(tab_bar, DRAG_PROPERTY, data as _) } == 0 {
        let error = io::Error::last_os_error();
        state.tooltip.destroy();
        return Err(error);
    }
    if unsafe { SetWindowSubclass(tab_bar, Some(tab_proc), SUBCLASS_ID, data) } == 0 {
        unsafe { RemovePropW(tab_bar, DRAG_PROPERTY) };
        state.tooltip.destroy();
        return Err(io::Error::other("Could not initialize tab dragging."));
    }
    let _ = Box::into_raw(state);
    Ok(())
}

pub fn configure(
    tab_bar: HWND,
    drag_enabled: bool,
    double_click_closes: bool,
    buttons: Buttons,
    dpi: u32,
) {
    let state = unsafe { GetPropW(tab_bar, DRAG_PROPERTY) }.cast::<State>();
    if let Some(state) = unsafe { state.as_ref() } {
        state.drag_enabled.set(drag_enabled);
        state.double_click_closes.set(double_click_closes);
        let buttons_changed = state.buttons.replace(buttons) != buttons;
        let dpi_changed = state.dpi.get() != dpi;
        if !drag_enabled || buttons_changed || dpi_changed {
            state.cancel(tab_bar);
        }
        {
            let compact=crate::preferences::extra::with_current(|s|s.tab_reduce);
            let images = unsafe {
                ImageList_Create(1, crate::dpi::scale(if compact{crate::ui_design::SIDEBAR_ROW}else{36}, dpi).max(1), ILC_COLOR32, 1, 1)
            };
            if images != 0 {
                unsafe { ImageList_SetImageCount(images, 1) };
                send(tab_bar, LVM_SETIMAGELIST, LVSIL_SMALL as usize, images);
                let old = state.row_images.replace(images);
                if old != 0 {
                    unsafe { ImageList_Destroy(old) };
                }
                state.dpi.set(dpi);
            }
        }
        invalidate(tab_bar);
    }
}

pub fn hovered(window: HWND, row: usize) -> bool {
    let state = unsafe { GetPropW(window, DRAG_PROPERTY) }.cast::<State>();
    unsafe { state.as_ref() }.is_some_and(|state| state.hovered.get() == Some(row))
}

pub fn tooltip_appearance(window: HWND, palette: Palette) {
    let state = unsafe { GetPropW(window, DRAG_PROPERTY) }.cast::<State>();
    if let Some(state) = unsafe { state.as_ref() } {
        state.tooltip.appearance(palette);
    }
}

impl State {
    fn is_pinned(&self, identity: isize) -> bool {
        self.rows
            .borrow()
            .get(&(identity as usize))
            .is_some_and(|row| row.pinned)
    }

    fn button_target(&self, window: HWND, point: POINT) -> Option<ButtonTarget> {
        let index = hit(window, point)?;
        let highlighted = selected(window) == Some(index) || self.hovered.get() == Some(index);
        let identity = item_identity(window, index);
        if identity == 0 {
            return None;
        }
        let rect = item_rect(window, index)?;
        let in_button = |slot| {
            let bounds = button_bounds(rect, self.dpi.get(), slot);
            (bounds.left..bounds.right).contains(&point.x)
                && (bounds.top..bounds.bottom).contains(&point.y)
        };
        let buttons = self.buttons.get();
        let close = buttons.shows_close(highlighted);
        let pinned = self.is_pinned(identity);
        let (notification, slot) = if close && in_button(0) {
            (CLICK_NOTIFY, 0)
        } else if buttons.shows_pin(highlighted, pinned) && in_button(i32::from(close)) {
            (PIN_NOTIFY, i32::from(close))
        } else {
            return None;
        };
        Some(ButtonTarget {
            index,
            identity,
            notification,
            slot,
        })
    }

    fn update_tooltip(&self, window: HWND, location: POINT, wparam: WPARAM, lparam: LPARAM) {
        let target = self.button_target(window, location);
        if target != self.tooltip_target.get() {
            self.clear_tooltip();
            if let Some(target) = target
                && let Some(row) = item_rect(window, target.index)
            {
                let label = if target.notification == CLICK_NOTIFY {
                    w!("Close document")
                } else if self.is_pinned(target.identity) {
                    w!("Unpin document")
                } else {
                    w!("Pin document")
                };
                self.tooltip
                    .add_region(1, button_bounds(row, self.dpi.get(), target.slot), crate::ui_text::tr_w(label));
                self.tooltip_target.set(Some(target));
            }
        }
        if self.tooltip_target.get().is_some() {
            self.tooltip.relay_motion(wparam, lparam, location);
        }
    }

    fn clear_tooltip(&self) {
        if self.tooltip_target.take().is_some() {
            self.tooltip.remove_region(1);
        }
    }

    fn begin(&self, window: HWND, point: POINT, modifiers: usize) {
        self.gesture.set(Gesture::Idle);
        if modifiers & SHIFT_OR_CONTROL != 0 {
            return;
        }
        let count = item_count(window);
        if count > 1
            && let Some(from) = hit(window, point).filter(|&index| index < count)
        {
            self.gesture.set(Gesture::Pressed(Press {
                from,
                count,
                identity: item_identity(window, from),
                point,
            }));
        }
    }

    fn motion(&self, window: HWND, point: POINT, modifiers: usize) -> bool {
        if modifiers & LEFT_BUTTON == 0 {
            self.cancel(window);
            return false;
        }
        let (press, old_target) = match self.gesture.get() {
            Gesture::Idle => return false,
            Gesture::Pressed(press) if !drag_threshold(press.point, point) => return false,
            Gesture::Pressed(press) => {
                unsafe { SetCapture(window) };
                if unsafe { GetCapture() } != window {
                    self.gesture.set(Gesture::Idle);
                    return false;
                }
                (press, None)
            }
            Gesture::Dragging(press, target) => (press, target),
        };
        if !same_source(window, press) {
            self.cancel(window);
            return true;
        }
        let target = target_at(window, point, press);
        self.gesture.set(Gesture::Dragging(press, target));
        if old_target != target {
            invalidate(window);
        }
        drag_cursor();
        true
    }

    fn finish(&self, window: HWND, point: POINT) -> Option<(usize, usize)> {
        let Gesture::Dragging(press, previous) = self.gesture.replace(Gesture::Idle) else {
            return None;
        };
        // Releasing capture can synchronously change the native tab strip's
        // selection or scroll position. Resolve the drop while it is captured.
        let destination = if same_source(window, press) {
            target_at(window, point, press).map(|target| (press.from, target.index))
        } else {
            None
        };
        if unsafe { GetCapture() } == window {
            unsafe { ReleaseCapture() };
        }
        if previous.is_some() {
            invalidate(window);
        }
        destination
    }

    fn cancel(&self, window: HWND) {
        if self.button_pressed.take().is_some() && unsafe { GetCapture() } == window {
            unsafe { ReleaseCapture() };
        }
        if let Gesture::Dragging(_, target) = self.gesture.replace(Gesture::Idle) {
            if unsafe { GetCapture() } == window {
                unsafe { ReleaseCapture() };
            }
            if target.is_some() {
                invalidate(window);
            }
        }
    }

    fn draw_target(&self, dc: HDC) {
        let Gesture::Dragging(_, Some(target)) = self.gesture.get() else {
            return;
        };
        if dc.is_null() {
            return;
        }
        let rect = RECT {
            left: target.left,
            right: target.right,
            top: (target.y - 1).max(0),
            bottom: target.y + 2,
        };
        unsafe { FillRect(dc, &rect, GetSysColorBrush(COLOR_HIGHLIGHT)) };
    }
}

fn item_count(window: HWND) -> usize {
    send(window, LVM_GETITEMCOUNT, 0, 0).max(0) as usize
}

pub fn selected(window: HWND) -> Option<usize> {
    usize::try_from(send(
        window,
        LVM_GETNEXTITEM,
        usize::MAX,
        LVNI_SELECTED as isize,
    ))
    .ok()
}

pub fn select(window: HWND, index: usize) {
    let mut item = LVITEMW {
        stateMask: LVIS_SELECTED | LVIS_FOCUSED,
        state: LVIS_SELECTED | LVIS_FOCUSED,
        ..Default::default()
    };
    send(window, LVM_SETITEMSTATE, index, &raw mut item as isize);
    send(window, LVM_ENSUREVISIBLE, index, 0);
}

fn item_identity(window: HWND, index: usize) -> isize {
    let mut item = LVITEMW {
        mask: LVIF_PARAM,
        iItem: index as i32,
        ..Default::default()
    };
    if send(window, LVM_GETITEMW, 0, &raw mut item as isize) == 0 {
        0
    } else {
        item.lParam
    }
}

fn same_source(window: HWND, press: Press) -> bool {
    item_count(window) == press.count
        && (press.identity == 0 || item_identity(window, press.from) == press.identity)
}

fn hit(window: HWND, point: POINT) -> Option<usize> {
    let mut hit = LVHITTESTINFO {
        pt: point,
        ..Default::default()
    };
    usize::try_from(send(window, LVM_SUBITEMHITTEST, 0, &raw mut hit as isize)).ok()
}

fn item_rect(window: HWND, index: usize) -> Option<RECT> {
    let mut rect = RECT {
        left: LVIR_BOUNDS as i32,
        ..Default::default()
    };
    (send(window, LVM_GETITEMRECT, index, &raw mut rect as isize) != 0).then_some(rect)
}

fn target_at(window: HWND, point: POINT, press: Press) -> Option<Target> {
    let mut client = RECT::default();
    if unsafe { GetClientRect(window, &mut client) } == 0
        || !(client.left..client.right).contains(&point.x)
        || !(client.top..client.bottom).contains(&point.y)
    {
        return None;
    }
    let index = if let Some(index) = hit(window, point) {
        index
    } else {
        let last = press.count - 1;
        let rect = item_rect(window, last)?;
        if point.y < rect.bottom || !(rect.left..rect.right).contains(&point.x) {
            return None;
        }
        last
    };
    if index >= press.count || index == press.from {
        return None;
    }
    let rect = item_rect(window, index)?;
    let y = if index < press.from {
        rect.top
    } else {
        rect.bottom
    };
    Some(Target {
        index,
        y: y.clamp(client.top, client.bottom - 1),
        left: rect.left.max(client.left) + 1,
        right: rect.right.min(client.right) - 1,
    })
}

fn drag_threshold(origin: POINT, current: POINT) -> bool {
    let x = (unsafe { GetSystemMetrics(SM_CXDRAG) }.max(2) / 2) as u32;
    let y = (unsafe { GetSystemMetrics(SM_CYDRAG) }.max(2) / 2) as u32;
    origin.x.abs_diff(current.x) >= x || origin.y.abs_diff(current.y) >= y
}

fn point(lparam: LPARAM) -> POINT {
    POINT {
        x: i32::from(lparam as i16),
        y: i32::from((lparam >> 16) as i16),
    }
}

fn drag_cursor() {
    unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_SIZENS)) };
}

fn invalidate(window: HWND) {
    unsafe { InvalidateRect(window, null(), 0) };
}

fn notify(window: HWND, from: usize, to: usize) {
    let id = unsafe { GetDlgCtrlID(window) } as usize;
    let notice = ReorderNotification {
        header: NMHDR {
            hwndFrom: window,
            idFrom: id,
            code: REORDER_NOTIFY,
        },
        from,
        to,
    };
    // WM_NOTIFY is synchronous and the notice only lives for this call.
    send(
        unsafe { GetParent(window) },
        WM_NOTIFY,
        id,
        &raw const notice as isize,
    );
}

fn notify_click(window: HWND, index: usize, notification: u32) {
    let id = unsafe { GetDlgCtrlID(window) } as usize;
    let notice = ClickNotification {
        header: NMHDR {
            hwndFrom: window,
            idFrom: id,
            code: notification,
        },
        index,
    };
    send(
        unsafe { GetParent(window) },
        WM_NOTIFY,
        id,
        &raw const notice as isize,
    );
}

fn send(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}

unsafe extern "system" fn tab_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe {
            let header = send(window, LVM_GETHEADER, 0, 0) as HWND;
            if !header.is_null() {
                RemovePropW(header, HEADER_BACKGROUND);
                RemovePropW(header, HEADER_TEXT);
            }
            RemovePropW(window, DRAG_PROPERTY);
            RemoveWindowSubclass(window, Some(tab_proc), subclass);
        }
        let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
        let state = unsafe { Box::from_raw(data as *mut State) };
        state.tooltip.destroy();
        let images = state.row_images.get();
        if images != 0 {
            unsafe { ImageList_Destroy(images) };
        }
        return result;
    }
    let state = unsafe { &*(data as *const State) };
    match message {
        WM_NOTIFY if lparam != 0 => {
            let header = unsafe { &*(lparam as *const NMHDR) };
            if header.code == NM_CUSTOMDRAW
                && header.hwndFrom == send(window, LVM_GETHEADER, 0, 0) as HWND
                && let Some(result) = draw_header(unsafe { &*(lparam as *const NMCUSTOMDRAW) })
            {
                return result;
            }
        }
        WM_LBUTTONDOWN => {
            state.clear_tooltip();
            let location = point(lparam);
            if let Some(target) = state.button_target(window, location) {
                state.gesture.set(Gesture::Idle);
                unsafe { SetCapture(window) };
                if unsafe { GetCapture() } == window {
                    state.button_pressed.set(Some(target));
                    return 0;
                }
            }
            if state.drag_enabled.get() {
                state.begin(window, location, wparam);
            }
            if let Some(index) = hit(window, location) {
                select(window, index);
                notify_click(window, index, SELECT_NOTIFY);
                return 0;
            }
        }
        WM_MOUSEMOVE if state.button_pressed.get().is_some() => return 0,
        WM_MOUSEMOVE if state.motion(window, point(lparam), wparam) => return 0,
        WM_MOUSEMOVE => {
            let current = hit(window, point(lparam));
            if state.hovered.replace(current) != current {
                if crate::preferences::extra::with_current(|s|s.peek_tabs){notify_click(window,current.unwrap_or(EMPTY_STRIP),HOVER_NOTIFY);}
                invalidate(window);
            }
            state.update_tooltip(window, point(lparam), wparam, lparam);
            if current.is_some() {
                use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
                };
                let mut event = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                unsafe {
                    TrackMouseEvent(&mut event);
                }
            }
        }
        WM_MOUSELEAVE => {
            crate::preferences::extra::preview::hide();
            state.clear_tooltip();
            if state.hovered.take().is_some() {
                invalidate(window);
            }
        }
        WM_LBUTTONUP if state.button_pressed.get().is_some() => {
            let target = state.button_pressed.take();
            let released_on = state.button_target(window, point(lparam));
            if unsafe { GetCapture() } == window {
                unsafe { ReleaseCapture() };
            }
            if let Some(target) = target
                && released_on == Some(target)
            {
                notify_click(window, target.index, target.notification);
            }
            return 0;
        }
        WM_LBUTTONUP if matches!(state.gesture.get(), Gesture::Dragging(..)) => {
            if let Some((from, to)) = state.finish(window, point(lparam)) {
                notify(window, from, to);
            }
            return 0;
        }
        WM_LBUTTONUP => state.gesture.set(Gesture::Idle),
        WM_MBUTTONUP => {
            if let Some(index) = hit(window, point(lparam)) {
                notify_click(window, index, CLICK_NOTIFY);
            }
            return 0;
        }
        WM_LBUTTONDBLCLK => {
            let point = point(lparam);
            if let Some(index) = hit(window, point) {
                if state.double_click_closes.get() {
                    notify_click(window, index, CLICK_NOTIFY);
                }
            } else if item_rect(window, item_count(window).saturating_sub(1))
                .is_some_and(|rect| point.y >= rect.bottom)
            {
                notify_click(window, EMPTY_STRIP, CLICK_NOTIFY);
            }
            return 0;
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => state.cancel(window),
        WM_KEYDOWN if wparam == usize::from(VK_ESCAPE) => state.cancel(window),
        WM_KEYDOWN if wparam == usize::from(VK_DELETE) => {
            if let Some(index) = selected(window) {
                notify_click(window, index, CLICK_NOTIFY);
            }
            return 0;
        }
        WM_KEYDOWN
            if wparam
                == usize::from(windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_RETURN) =>
        {
            if let Some(index) = selected(window) {
                notify_click(window, index, SELECT_NOTIFY);
            }
            return 0;
        }
        WM_MOUSEWHEEL if matches!(state.gesture.get(), Gesture::Dragging(..)) => return 0,
        WM_MOUSEWHEEL | WM_VSCROLL | WM_HSCROLL | WM_SIZE | WM_RBUTTONDOWN => state.clear_tooltip(),
        WM_SETCURSOR if matches!(state.gesture.get(), Gesture::Dragging(..)) => {
            drag_cursor();
            return 1;
        }
        _ => {}
    }
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    if message == WM_PRINTCLIENT {
        state.draw_target(wparam as HDC);
    } else if message == WM_PAINT && matches!(state.gesture.get(), Gesture::Dragging(_, Some(_))) {
        let dc = unsafe { GetDC(window) };
        state.draw_target(dc);
        if !dc.is_null() {
            unsafe { ReleaseDC(window, dc) };
        }
    }
    result
}
