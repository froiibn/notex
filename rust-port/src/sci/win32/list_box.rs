//! The list box of ListBox.cxx (`ListBoxX`): a popup window around an owner drawn system
//! list box, used for completion lists.
//!
//! # Calls that come back
//!
//! The list box tells its delegate about a selection or a double click synchronously,
//! from inside a window procedure or `select`, and the delegate may fill, move, destroy
//! or drop the list box before it returns. Sending a message to either window, or moving
//! one, runs the window procedures here in the same way. Therefore:
//!
//! - The state is behind an `Rc` that the window only holds weakly. Each run of a window
//!   procedure takes a strong reference for its duration, and so do the methods that
//!   notify, so the state outlives the call even when the delegate drops the `ListBoxX`.
//! - All fields are `Cell`s and `RefCell`s. No borrow of a `RefCell` is alive while a
//!   message is sent, a window is created, moved, redrawn or destroyed, or the delegate is
//!   called. Only drawing and measuring keep borrows, across calls of the surface and of
//!   GDI, neither of which calls back (`SurfaceFactory`).
//! - Handles are read again after each call that can come back. `lb` is null once the
//!   window is destroyed, and messages to a null window do nothing.
//!
//! # Differences from the original
//!
//! - The window of the parent is remembered, not the parent's `Window` object.
//! - The window that a dropped `ListBoxX` leaves behind no longer answers; the original
//!   uses the freed object. Nothing in Scintilla drops one without destroying it first.
//! - Turning redrawing on again for a list box that was destroyed meanwhile does nothing.
//!   The original calls `RedrawWindow` without a window, which redraws the whole desktop.
//! - Without a window its rectangle is empty; the original reads one that nothing has set.
//! - A line height of 0 shows no item instead of dividing by zero.
//! - `Append` and `Find`, which do nothing, are left out (see `platform_window`).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::ptr;
use std::rc::{Rc, Weak};

use windows_sys::core::{w, PCWSTR};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, DeleteObject, MapWindowPoints, RedrawWindow, StretchBlt, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, HFONT,
    RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, SRCCOPY, SYS_COLOR_INDEX,
};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::UI::Controls::{SetWindowTheme, DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODA_DRAWENTIRE, ODA_SELECT, ODS_SELECTED, WC_LISTBOXW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, GetParent, GetWindowLongPtrW, GetWindowRect, LoadCursorW, RegisterClassExW,
    SendMessageW, SetWindowLongPtrW, SetWindowPos, UnregisterClassW, CREATESTRUCTW, CS_GLOBALCLASS, CS_HREDRAW, CS_VREDRAW, GWLP_HINSTANCE,
    GWLP_WNDPROC, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTERROR, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, IDC_ARROW, LBS_NODATA,
    LBS_NOINTEGRALHEIGHT, LBS_OWNERDRAWFIXED, LB_ADDSTRING, LB_GETCURSEL, LB_GETTOPINDEX, LB_INITSTORAGE, LB_ITEMFROMPOINT, LB_RESETCONTENT, LB_SETCURSEL,
    LB_SETTOPINDEX, MA_NOACTIVATE, MINMAXINFO, SM_CXVSCROLL, SM_CYMINTRACK, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, WM_CANCELMODE, WM_COMMAND, WM_CREATE,
    WM_DESTROY, WM_DRAWITEM, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MEASUREITEM,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_PAINT, WM_SETFONT, WM_SETREDRAW, WM_SIZE, WNDCLASSEXW, WNDPROC,
    WS_BORDER, WS_CHILD, WS_EX_WINDOWEDGE, WS_POPUP, WS_THICKFRAME, WS_VISIBLE, WS_VSCROLL,
};

use super::super::document::CP_UTF8;
use super::super::geometry::{cpp_clamp, trunc_i32, ColourRGBA, Fill, PRectangle, Point};
use super::super::platform_window::{Cursor, IListBoxDelegate, ListBox, ListBoxEvent, ListBoxEventType, ListOptions, Window};
use super::super::scintilla_types::{flag_set, AutoCompleteOption, Technology};
use super::super::surface::{Font, Surface, SurfaceMode, WindowId};
use super::super::xpm::{RgbaImage, RgbaImageSet, Xpm};
use super::bitmap::GdiBitMap;
use super::dpi::{adjust_window_rect_for_dpi, dpi_for_window, get_device_scale_factor_when_gdi_scaling_active, system_metrics_for_dpi};
use super::screen::cursor_pos;
use super::text::{code_page_from_char_set, CODE_PAGE_WINDOWS_LATIN};
use super::window::Win32Window;
use super::{
    colour_from_sys, font_win, hwnd_from_window_id, platform_instance, point_from_win_point, pointer_from_window, prectangle_from_rect,
    rect_from_prectangle, set_window_pointer, size_of_rect, win_point_from_point, DcTarget, MouseWheelDelta, Painter, PlatformFont, SurfaceFactory,
    DPI_DEFAULT, USER_DEFAULT_SCREEN_DPI,
};

/// The window class, whose name tools that look for Scintilla's completion list know.
pub const LIST_BOX_CLASS_NAME: PCWSTR = w!("ListBoxX");

// These are reasonable initial guesses that may be refined by measurement or calls.
const SIZE_LIST: SIZE = SIZE { cx: 150, cy: 80 };
const COMMON_LINE_HEIGHT: i32 = 10;
const COMMON_CHARACTER_WIDTH: u32 = 8;
const COMMON_ITEM_LENGTH: u32 = 12;
const DEFAULT_VISIBLE_ROWS: i32 = 9;

/// Padding around the whole item.
const ITEM_INSET_X: i32 = 0;
/// Padding around the text.
const TEXT_INSET_X: i32 = 2;
const TEXT_INSET_Y: i32 = 0;
/// Padding around the image.
const IMAGE_INSET_X: i32 = 1;
const IMAGE_INSET_Y: i32 = 0;

/// The items of a list (`LineToItem`): the text of all, and where each one's is.
#[derive(Default)]
pub(super) struct LineToItem {
    words: Vec<u8>,
    data: Vec<ListItemData>,
}

#[derive(Clone, Copy)]
struct ListItemData {
    start: usize,
    end: usize,
    pix_id: i32,
}

impl LineToItem {
    /// Split a list as `ListBoxX::SetList` does. `typesep` can occur more than once in an
    /// item; the last one starts the image number.
    pub fn parse(list: &[u8], separator: u8, typesep: u8) -> Self {
        // The original takes a C string.
        let list = list.iter().position(|&ch| ch == 0).map_or(list, |nul| &list[..nul]);
        let mut items = Self { words: list.to_vec(), data: Vec::new() };
        let mut start = 0;
        let mut number = None;
        for (i, &ch) in list.iter().enumerate() {
            if ch == separator {
                items.append(start, number, i);
                start = i + 1;
                number = None;
            } else if ch == typesep {
                number = Some(i);
            }
        }
        items.append(start, number, list.len());
        items
    }

    /// `AppendListItem`: `number` is where the type separator is, `end` where the item
    /// ends.
    fn append(&mut self, start: usize, number: Option<usize>, end: usize) {
        let pix_id = number.map_or(-1, |number| {
            // Any bytes are taken for digits, with their signed values. Overflow, which the
            // original leaves undefined, wraps around.
            self.words[number + 1..end]
                .iter()
                .fold(0i32, |pix_id, &ch| pix_id.wrapping_mul(10).wrapping_add(i32::from(ch as i8) - i32::from(b'0')))
        });
        self.data.push(ListItemData { start, end: number.unwrap_or(end), pix_id });
    }

    /// The text and image number of an item; no text and -1 when there is no such item.
    pub fn get(&self, index: usize) -> (&[u8], i32) {
        self.data.get(index).map_or((&[], -1), |item| (&self.words[item.start..item.end], item.pix_id))
    }

    pub fn count(&self) -> i32 {
        self.data.len() as i32
    }

    fn texts(&self) -> impl Iterator<Item = &[u8]> {
        self.data.iter().map(|item| &self.words[item.start..item.end])
    }
}

/// `LBGraphics`: the bitmap that an item is drawn on before it is copied to the window.
/// The surface comes first so that it is released before the bitmap.
#[derive(Default)]
struct Graphics {
    pixmap_line: Option<Box<dyn Surface>>,
    dc_target: Option<Box<dyn DcTarget>>,
    bm: GdiBitMap,
}

impl Graphics {
    fn release(&mut self) {
        self.pixmap_line = None;
        self.dc_target = None;
        self.bm.release();
    }
}

fn colour_element(colour: Option<ColourRGBA>, index: SYS_COLOR_INDEX) -> ColourRGBA {
    colour.map_or_else(|| colour_from_sys(index), |colour| colour.opaque())
}

/// Whether a list background is dark enough to need a dark frame and scroll bar.
fn dark_background(colour: ColourRGBA) -> bool {
    u32::from(colour.get_red()) * 299 + u32::from(colour.get_green()) * 587 + u32::from(colour.get_blue()) * 114 < 128_000
}

struct State {
    window: Win32Window,
    /// The state itself, for the window procedure.
    this: Weak<State>,
    surfaces: Rc<dyn SurfaceFactory>,
    line_height: Cell<i32>,
    /// The font of the system list box, owned here.
    font_copy: Cell<HFONT>,
    font: RefCell<Option<Rc<PlatformFont>>>,
    technology: Cell<Technology>,
    images: RefCell<RgbaImageSet>,
    items: RefCell<Rc<LineToItem>>,
    /// The system list box, null while there is no window.
    lb: Cell<HWND>,
    unicode_mode: Cell<bool>,
    code_page: Cell<i32>,
    desired_visible_rows: Cell<i32>,
    max_item_characters: Cell<i32>,
    ave_char_width: Cell<u32>,
    parent: Cell<HWND>,
    prev_wnd_proc: Cell<WNDPROC>,
    ctrl_id: Cell<i32>,
    dpi: Cell<u32>,
    delegate: RefCell<Option<Weak<dyn IListBoxDelegate>>>,
    max_char_width: Cell<u32>,
    /// The part of the frame that the mouse is moving, or 0.
    resize_hit: Cell<u32>,
    pre_size: Cell<PRectangle>,
    drag_offset: Cell<Point>,
    /// Caret location at which the list is opened.
    location: Cell<Point>,
    wheel_delta: Cell<MouseWheelDelta>,
    options: Cell<ListOptions>,
    frame_style: Cell<u32>,
    device_scale_factor: Cell<f32>,
    graphics: RefCell<Graphics>,
}

/// `ListBoxX`.
pub struct ListBoxX {
    state: Rc<State>,
}

impl ListBoxX {
    /// `ListBox::Allocate`: a list box without a window, drawn on the surfaces given.
    pub fn new(surfaces: Rc<dyn SurfaceFactory>) -> Self {
        let state = Rc::new_cyclic(|this| State {
            window: Win32Window::default(),
            this: this.clone(),
            surfaces,
            line_height: Cell::new(COMMON_LINE_HEIGHT),
            font_copy: Cell::new(ptr::null_mut()),
            font: RefCell::new(None),
            technology: Cell::new(Technology::Default),
            images: RefCell::default(),
            items: RefCell::default(),
            lb: Cell::new(ptr::null_mut()),
            unicode_mode: Cell::new(false),
            code_page: Cell::new(0),
            desired_visible_rows: Cell::new(DEFAULT_VISIBLE_ROWS),
            max_item_characters: Cell::new(0),
            ave_char_width: Cell::new(COMMON_CHARACTER_WIDTH),
            parent: Cell::new(ptr::null_mut()),
            prev_wnd_proc: Cell::new(None),
            ctrl_id: Cell::new(0),
            dpi: Cell::new(USER_DEFAULT_SCREEN_DPI),
            delegate: RefCell::new(None),
            max_char_width: Cell::new(1),
            resize_hit: Cell::new(0),
            pre_size: Cell::default(),
            drag_offset: Cell::default(),
            location: Cell::default(),
            wheel_delta: Cell::default(),
            options: Cell::default(),
            frame_style: Cell::new(WS_THICKFRAME),
            device_scale_factor: Cell::new(1.0),
            graphics: RefCell::default(),
        });
        Self { state }
    }
}

impl Drop for State {
    fn drop(&mut self) {
        let font_copy = self.font_copy.get();
        if !font_copy.is_null() {
            unsafe { DeleteObject(font_copy) };
        }
    }
}

/// `GetWindowInstance`.
fn window_instance(hwnd: HWND) -> *mut c_void {
    ptr::with_exposed_provenance_mut(unsafe { GetWindowLongPtrW(hwnd, GWLP_HINSTANCE) } as usize)
}

const fn low_word(value: isize) -> i32 {
    (value & 0xffff) as i32
}

const fn high_word(value: isize) -> i32 {
    ((value >> 16) & 0xffff) as i32
}

impl State {
    fn send(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        unsafe { SendMessageW(self.lb.get(), message, wparam, lparam) }
    }

    fn items(&self) -> Rc<LineToItem> {
        self.items.borrow().clone()
    }

    fn font(&self) -> Option<Rc<PlatformFont>> {
        self.font.borrow().clone()
    }

    fn length(&self) -> i32 {
        self.items.borrow().count()
    }

    fn get_selection(&self) -> i32 {
        self.send(LB_GETCURSEL, 0, 0) as i32
    }

    /// `GetFirstIntegralMultipleDeviceScaleFactor`.
    fn integral_device_scale_factor(&self) -> i32 {
        trunc_i32(f64::from(self.device_scale_factor.get()).ceil())
    }

    fn adjust_window_rect(&self, rc: PRectangle, dpi: u32) -> PRectangle {
        let mut rcw = rect_from_prectangle(rc);
        adjust_window_rect_for_dpi(&mut rcw, self.frame_style.get(), dpi);
        prectangle_from_rect(rcw)
    }

    fn item_height(&self) -> i32 {
        let item_height = self.line_height.get().wrapping_add(TEXT_INSET_Y * 2);
        let pix_height = self.images.borrow().get_height() + (IMAGE_INSET_Y * 2);
        item_height.max(pix_height)
    }

    fn min_client_width(&self) -> i32 {
        let width = self.ave_char_width.get();
        COMMON_ITEM_LENGTH.wrapping_mul(width.wrapping_add(width / 3)) as i32
    }

    fn text_offset(&self) -> i32 {
        let pix_width = self.images.borrow().get_width();
        if pix_width == 0 { ITEM_INSET_X } else { ITEM_INSET_X + pix_width + (IMAGE_INSET_X * 2) }
    }

    /// The size of the window around a client area.
    fn track_size(&self, width: i32, height: i32) -> POINT {
        let rc = self.adjust_window_rect(PRectangle::from_ints(0, 0, width, height), self.dpi.get());
        POINT { x: trunc_i32(rc.width()), y: trunc_i32(rc.height()) }
    }

    fn min_track_size(&self) -> POINT {
        self.track_size(self.min_client_width(), self.item_height())
    }

    fn max_track_size(&self) -> POINT {
        // Unsigned arithmetic in the original.
        let widest = self
            .max_char_width
            .get()
            .wrapping_mul(self.max_item_characters.get() as u32)
            .wrapping_add((TEXT_INSET_X * 2) as u32)
            .wrapping_add(self.text_offset() as u32)
            .wrapping_add(system_metrics_for_dpi(SM_CXVSCROLL, self.dpi.get()) as u32) as i32;
        self.track_size(self.min_client_width().max(widest), self.item_height().wrapping_mul(self.length()))
    }

    fn set_redraw(&self, on: bool) {
        self.send(WM_SETREDRAW, WPARAM::from(on), 0);
        let lb = self.lb.get();
        if on && !lb.is_null() {
            unsafe { RedrawWindow(lb, ptr::null(), ptr::null_mut(), RDW_ERASE | RDW_FRAME | RDW_INVALIDATE | RDW_ALLCHILDREN) };
        }
    }

    fn clear(&self) {
        self.send(LB_RESETCONTENT, 0, 0);
        self.max_item_characters.set(0);
        *self.items.borrow_mut() = Rc::default();
    }

    /// The size of the whole window, which the original calls its client extent.
    fn get_client_extent(&self) -> SIZE {
        let mut rc = RECT::default();
        unsafe { GetWindowRect(self.window.hwnd(), &mut rc) };
        size_of_rect(rc)
    }

    /// If below mid point, scroll up to centre, but with more items below if uneven.
    fn centre_item(&self, n: i32) {
        if n >= 0 {
            let extent = self.get_client_extent();
            let visible = extent.cy.checked_div(self.item_height()).unwrap_or(0);
            if visible < self.length() {
                let top = self.send(LB_GETTOPINDEX, 0, 0) as i32;
                let half = (visible - 1) / 2;
                if n > (top + half) {
                    self.send(LB_SETTOPINDEX, (n - half) as WPARAM, 0);
                }
            }
        }
    }

    fn notify(&self, event: ListBoxEventType) {
        let delegate = self.delegate.borrow().as_ref().and_then(Weak::upgrade);
        if let Some(delegate) = delegate {
            delegate.list_notify(ListBoxEvent { event });
        }
    }

    fn on_double_click(&self) {
        self.notify(ListBoxEventType::DoubleClick);
    }

    fn on_sel_change(&self) {
        self.notify(ListBoxEventType::SelectionChange);
    }

    /// Make the surface for one item. Does nothing more when there is no bitmap.
    fn allocate_bit_map(&self, graphics: &mut Graphics) {
        let scale = self.integral_device_scale_factor();
        let extent = SIZE { cx: self.get_client_extent().cx.wrapping_mul(scale), cy: self.item_height().wrapping_mul(scale) };

        graphics.bm.create(ptr::null_mut(), extent.cx, extent.cy.wrapping_neg());
        if !graphics.bm.is_valid() {
            return;
        }

        // Make a surface
        let technology = self.technology.get();
        let pixmap_line = graphics.pixmap_line.insert(self.surfaces.allocate(technology));
        pixmap_line.set_mode(SurfaceMode::new(self.code_page.get(), false));

        if technology == Technology::Default {
            pixmap_line.init_drawing(graphics.bm.dc(), self.window.get_id());
            return;
        }
        // Without a target the surface stays uninitialised and the items blank, as in the
        // original.
        graphics.dc_target = self.surfaces.create_dc_target(DPI_DEFAULT * scale as f32);
        if let Some(dc_target) = &graphics.dc_target {
            let rc_extent = RECT { left: 0, top: 0, right: extent.cx, bottom: extent.cy };
            if dc_target.bind_dc(graphics.bm.dc(), &rc_extent) {
                pixmap_line.init_drawing(dc_target.surface_id(), self.window.get_id());
            }
        }
    }

    fn draw(&self, draw_item: &DRAWITEMSTRUCT) {
        if draw_item.itemAction != ODA_SELECT && draw_item.itemAction != ODA_DRAWENTIRE {
            return;
        }
        let items = self.items();
        let font = self.font();
        let font = font.as_deref().map(|font| font as &dyn Font);
        let options = self.options.get();
        let mut graphics = self.graphics.borrow_mut();
        if graphics.pixmap_line.is_none() {
            self.allocate_bit_map(&mut graphics);
        }
        let Graphics { pixmap_line, dc_target, bm } = &mut *graphics;
        let Some(pixmap_line) = pixmap_line else {
            // Failed to allocate, so release fully and give up
            bm.release();
            return;
        };
        if let Some(dc_target) = dc_target {
            dc_target.begin_draw();
        }

        let item_base = prectangle_from_rect(draw_item.rcItem);
        let scale = self.integral_device_scale_factor();
        let rc_item = PRectangle::new(0.0, 0.0, item_base.width() * f64::from(scale), item_base.height() * f64::from(scale));
        let mut rc_box = rc_item;
        rc_box.left += f64::from(self.text_offset());
        let (colour_fore, colour_back);
        if draw_item.itemState & ODS_SELECTED != 0 {
            let mut rc_image = rc_item;
            rc_image.right = rc_box.left;
            // The image is not highlighted
            pixmap_line.fill_rectangle(rc_image, Fill::new(colour_element(options.back, COLOR_WINDOW)));
            colour_back = colour_element(options.back_selected, COLOR_HIGHLIGHT);
            pixmap_line.fill_rectangle(rc_box, Fill::new(colour_back));
            colour_fore = colour_element(options.fore_selected, COLOR_HIGHLIGHTTEXT);
        } else {
            colour_back = colour_element(options.back, COLOR_WINDOW);
            pixmap_line.fill_rectangle(rc_item, Fill::new(colour_back));
            colour_fore = colour_element(options.fore, COLOR_WINDOWTEXT);
        }

        let (text, pix_id) = items.get(draw_item.itemID as usize);
        let rc_text = rc_box.inset_point(Point::from_ints(TEXT_INSET_X, TEXT_INSET_Y));
        let ascent = pixmap_line.ascent(font);
        pixmap_line.draw_text_clipped(rc_text, font, rc_text.top + ascent, text, colour_fore, colour_back);

        // Draw the image, if any
        let images = self.images.borrow();
        if let Some(image) = images.get(pix_id) {
            let mut rc_image = rc_item;
            rc_image.left = rc_item.left + f64::from(ITEM_INSET_X + IMAGE_INSET_X);
            rc_image.right = rc_image.left + f64::from(images.get_width());
            rc_image.bottom = rc_image.top + item_base.height();
            pixmap_line.draw_rgba_image(rc_image, image.get_width(), image.get_height(), image.pixels());
        }

        if dc_target.as_ref().is_some_and(|dc_target| !dc_target.end_draw()) {
            return;
        }

        // Blit from hMemDC to hDC
        let RECT { left, top, .. } = draw_item.rcItem;
        let SIZE { cx, cy } = size_of_rect(draw_item.rcItem);
        unsafe {
            if scale == 1 {
                BitBlt(draw_item.hDC, left, top, cx, cy, bm.dc(), 0, 0, SRCCOPY);
            } else {
                StretchBlt(draw_item.hDC, left, top, cx, cy, bm.dc(), 0, 0, cx.wrapping_mul(scale), cy.wrapping_mul(scale), SRCCOPY);
            }
        }
    }

    fn start_resize(&self, hit_code: WPARAM) {
        let pre_size = self.window.get_position();
        self.pre_size.set(pre_size);
        let cursor = point_from_win_point(cursor_pos());

        let edge = match hit_code as u32 {
            HTRIGHT | HTBOTTOM | HTBOTTOMRIGHT => Point::new(pre_size.right, pre_size.bottom),
            HTTOPRIGHT => Point::new(pre_size.right, pre_size.top),
            // Note that the current hit test code prevents the left edge cases ever firing
            // as we don't want the left edge to be movable
            HTLEFT | HTTOP | HTTOPLEFT => Point::new(pre_size.left, pre_size.top),
            HTBOTTOMLEFT => Point::new(pre_size.left, pre_size.bottom),
            _ => return,
        };
        self.drag_offset.set(edge - cursor);

        unsafe { SetCapture(self.window.hwnd()) };
        self.resize_hit.set(hit_code as u32);
    }

    fn resize_to_cursor(&self) {
        let mut rc = self.window.get_position();
        let pt = point_from_win_point(cursor_pos()) + self.drag_offset.get();

        let hit = self.resize_hit.get();
        if matches!(hit, HTLEFT | HTTOPLEFT | HTBOTTOMLEFT) {
            rc.left = pt.x;
        }
        if matches!(hit, HTRIGHT | HTTOPRIGHT | HTBOTTOMRIGHT) {
            rc.right = pt.x;
        }
        if matches!(hit, HTTOP | HTTOPLEFT | HTTOPRIGHT) {
            rc.top = pt.y;
        }
        if matches!(hit, HTBOTTOM | HTBOTTOMLEFT | HTBOTTOMRIGHT) {
            rc.bottom = pt.y;
        }

        let pt_min = point_from_win_point(self.min_track_size());
        let pt_max = point_from_win_point(self.max_track_size());
        let pre_size = self.pre_size.get();
        // We don't allow the left edge to move at present, but just in case
        rc.left = cpp_clamp(rc.left, pre_size.right - pt_max.x, pre_size.right - pt_min.x);
        rc.top = cpp_clamp(rc.top, pre_size.bottom - pt_max.y, pre_size.bottom - pt_min.y);
        rc.right = cpp_clamp(rc.right, pre_size.left + pt_min.x, pre_size.left + pt_max.x);
        rc.bottom = cpp_clamp(rc.bottom, pre_size.top + pt_min.y, pre_size.top + pt_max.y);

        self.window.set_position(rc);
    }

    fn nc_hit_test(&self, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let rc = self.window.get_position();

        let mut hit = unsafe { DefWindowProcW(self.window.hwnd(), WM_NCHITTEST, wparam, lparam) } as i32;
        // There is an apparent bug in the DefWindowProc hit test code whereby it will
        // return HTTOPXXX if the window in question is shorter than the default
        // window caption height + frame, even if one is hovering over the bottom edge of
        // the frame, so workaround that here
        if (HTTOP as i32..=HTTOPRIGHT as i32).contains(&hit) {
            let min_height = system_metrics_for_dpi(SM_CYMINTRACK, self.dpi.get());
            let y_pos = f64::from(high_word(lparam) as u16 as i16);
            if rc.height() < f64::from(min_height) && y_pos > (rc.top + rc.bottom) / 2.0 {
                hit += (HTBOTTOM - HTTOP) as i32;
            }
        }

        // Never permit resizing that moves the left edge. Allow movement of top or bottom edge
        // depending on whether the list is above or below the caret
        let location = self.location.get();
        let forbidden = match u32::try_from(hit) {
            Ok(HTLEFT | HTTOPLEFT | HTBOTTOMLEFT) => true,
            // Valid only if caret below list
            Ok(HTTOP | HTTOPRIGHT) => location.y < rc.top,
            // Valid only if caret above list
            Ok(HTBOTTOM | HTBOTTOMRIGHT) => rc.bottom <= location.y,
            _ => false,
        };
        (if forbidden { HTERROR } else { hit }) as LRESULT
    }

    /// The procedure of the system list box inside (`ListProc`).
    fn list_proc(&self, hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match message {
            WM_ERASEBKGND => return 1,
            // This prevents the view activating when the scrollbar is clicked
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            WM_LBUTTONDOWN => {
                // We must take control of selection to prevent the ListBox activating
                // the popup
                let result = unsafe { SendMessageW(hwnd, LB_ITEMFROMPOINT, 0, lparam) };
                if high_word(result) == 0 {
                    unsafe { SendMessageW(hwnd, LB_SETCURSEL, low_word(result) as WPARAM, 0) };
                    self.on_sel_change();
                }
                return 0;
            }
            WM_LBUTTONUP => return 0,
            WM_LBUTTONDBLCLK => {
                self.on_double_click();
                return 0;
            }
            // disable the scroll wheel button click action
            WM_MBUTTONDOWN => return 0,
            _ => {}
        }
        call_window_proc(self.prev_wnd_proc.get(), hwnd, message, wparam, lparam)
    }

    /// Windows draws the resizing frame and the list's scroll bar in light colours
    /// unless asked for dark ones, which showed a white band above a dark list.
    fn follow_dark_background(&self, hwnd: HWND) {
        if !dark_background(colour_element(self.options.get().back, COLOR_WINDOW)) {
            return;
        }
        let dark: i32 = 1;
        unsafe {
            DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&raw const dark).cast(), size_of::<i32>() as u32);
            SetWindowTheme(self.lb.get(), w!("DarkMode_Explorer"), ptr::null());
        }
    }

    fn on_create(&self, hwnd: HWND) {
        // Note that LBS_NOINTEGRALHEIGHT is specified to fix cosmetic issue when resizing the list
        // but has useful side effect of speeding up list population significantly
        let style = WS_CHILD | WS_VSCROLL | WS_VISIBLE | (LBS_OWNERDRAWFIXED | LBS_NODATA | LBS_NOINTEGRALHEIGHT) as u32;
        unsafe {
            let lb = CreateWindowExW(
                0,
                WC_LISTBOXW,
                w!(""),
                style,
                0,
                0,
                SIZE_LIST.cx,
                SIZE_LIST.cy,
                hwnd,
                ptr::without_provenance_mut(self.ctrl_id.get() as isize as usize),
                window_instance(self.parent.get()),
                ptr::null(),
            );
            self.lb.set(lb);
            let previous = SetWindowLongPtrW(lb, GWLP_WNDPROC, control_wnd_proc as *const () as isize);
            self.prev_wnd_proc.set(wnd_proc_from(previous as usize));
        }
    }

    fn wnd_proc(&self, hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let def_window_proc = || unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        match message {
            WM_CREATE => self.on_create(hwnd),

            WM_SIZE => {
                let lb = self.lb.get();
                if !lb.is_null() {
                    self.graphics.borrow_mut().release(); // Bitmap must be reallocated to new size.
                    self.set_redraw(false);
                    unsafe {
                        SetWindowPos(lb, ptr::null_mut(), 0, 0, low_word(lparam), high_word(lparam), SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOMOVE)
                    };
                    // Ensure the selection remains visible
                    self.centre_item(self.get_selection());
                    self.set_redraw(true);
                }
            }

            WM_PAINT => drop(Painter::new(hwnd)),

            // This is not actually needed now - the registered double click action is used
            // directly to action a choice from the list.
            WM_COMMAND => {
                unsafe { SendMessageW(self.parent.get(), message, wparam, lparam) };
            }

            WM_MEASUREITEM => {
                let measure_item = ptr::with_exposed_provenance_mut::<MEASUREITEMSTRUCT>(lparam as usize);
                if let Some(measure_item) = unsafe { measure_item.as_mut() } {
                    measure_item.itemHeight = self.item_height() as u32;
                }
            }

            WM_DRAWITEM => {
                let draw_item = ptr::with_exposed_provenance::<DRAWITEMSTRUCT>(lparam as usize);
                if let Some(draw_item) = unsafe { draw_item.as_ref() } {
                    self.draw(draw_item);
                }
            }

            WM_DESTROY => {
                self.lb.set(ptr::null_mut());
                release_window_pointer(hwnd);
                return def_window_proc();
            }

            // To reduce flicker we can elide background erasure since this window is
            // completely covered by its child.
            WM_ERASEBKGND => return 1,

            WM_GETMINMAXINFO => {
                let min_max = ptr::with_exposed_provenance_mut::<MINMAXINFO>(lparam as usize);
                if let Some(min_max) = unsafe { min_max.as_mut() } {
                    min_max.ptMaxTrackSize = self.max_track_size();
                    min_max.ptMinTrackSize = self.min_track_size();
                }
            }

            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,

            WM_NCHITTEST => return self.nc_hit_test(wparam, lparam),

            // We have to implement our own window resizing because the DefWindowProc
            // implementation insists on activating the resized window
            WM_NCLBUTTONDOWN => self.start_resize(wparam),

            WM_MOUSEMOVE => {
                if self.resize_hit.get() == 0 {
                    return def_window_proc();
                }
                self.resize_to_cursor();
            }

            WM_LBUTTONUP | WM_CANCELMODE => {
                if self.resize_hit.replace(0) != 0 {
                    unsafe { ReleaseCapture() };
                }
                return def_window_proc();
            }

            WM_MOUSEWHEEL => {
                let mut wheel_delta = self.wheel_delta.get();
                let scroll = wheel_delta.accumulate(wparam);
                let actions = if scroll { wheel_delta.actions() } else { 0 };
                self.wheel_delta.set(wheel_delta);
                if scroll {
                    let lines_to_scroll = cpp_clamp(self.desired_visible_rows.get().wrapping_sub(1), 1, 3) * actions;
                    let top = (self.send(LB_GETTOPINDEX, 0, 0) as i32).wrapping_add(lines_to_scroll).max(0);
                    self.send(LB_SETTOPINDEX, top as WPARAM, 0);
                }
            }

            _ => return def_window_proc(),
        }

        0
    }
}

/// A window procedure from the address that `SetWindowLongPtrW` gives for an existing
/// window; `None` for 0.
fn wnd_proc_from(address: usize) -> WNDPROC {
    // A null function pointer is `None`.
    unsafe { std::mem::transmute::<*const c_void, WNDPROC>(ptr::with_exposed_provenance(address)) }
}

fn call_window_proc(wnd_proc: WNDPROC, hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if wnd_proc.is_some() {
        unsafe { CallWindowProcW(wnd_proc, hwnd, message, wparam, lparam) }
    } else {
        unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
    }
}

/// The list box that a popup window belongs to, kept alive by the caller while it runs
/// its code. `None` before WM_CREATE, from WM_DESTROY on and when the list box is gone.
fn state_from_window(hwnd: HWND) -> Option<Rc<State>> {
    let state = pointer_from_window(hwnd).cast::<State>().cast_const();
    if state.is_null() {
        return None;
    }
    // The window keeps its reference until `release_window_pointer`.
    let state = ManuallyDrop::new(unsafe { Weak::from_raw(state) });
    state.upgrade()
}

/// Forget the list box that a popup window belongs to.
fn release_window_pointer(hwnd: HWND) {
    let state = pointer_from_window(hwnd).cast::<State>().cast_const();
    set_window_pointer(hwnd, ptr::null());
    if !state.is_null() {
        drop(unsafe { Weak::from_raw(state) });
    }
}

/// `ControlWndProc`: the procedure of the system list box inside.
unsafe extern "system" fn control_wnd_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if let Some(state) = state_from_window(unsafe { GetParent(hwnd) }) {
        return state.list_proc(hwnd, message, wparam, lparam);
    }
    // The popup window loses its list box first when it is destroyed, so the last messages
    // of the one inside come here.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

/// `StaticWndProc`: the procedure of the popup window.
unsafe extern "system" fn static_wnd_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if message == WM_CREATE {
        let create = ptr::with_exposed_provenance::<CREATESTRUCTW>(lparam as usize);
        // `ListBoxX::create` passes the address of its state's own reference.
        let this = unsafe { (*create).lpCreateParams.cast::<Weak<State>>().as_ref() };
        if let Some(this) = this {
            set_window_pointer(hwnd, this.clone().into_raw().cast());
        }
    }
    if let Some(state) = state_from_window(hwnd) {
        return state.wnd_proc(hwnd, message, wparam, lparam);
    }
    if message == WM_DESTROY {
        release_window_pointer(hwnd);
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

/// `ListBoxX_Register`.
pub(super) fn register() -> bool {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        // We need CS_HREDRAW and CS_VREDRAW because of the ellipsis that might be drawn for
        // truncated items in the list and the appearance/disappearance of the vertical scroll bar.
        // The list repaint is double-buffered to avoid the flicker this would otherwise cause.
        style: CS_GLOBALCLASS | CS_HREDRAW | CS_VREDRAW,
        cbWndExtra: size_of::<*const State>() as i32,
        hInstance: platform_instance(),
        lpfnWndProc: Some(static_wnd_proc),
        hCursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) },
        lpszClassName: LIST_BOX_CLASS_NAME,
        ..Default::default()
    };
    unsafe { RegisterClassExW(&class) != 0 }
}

/// `ListBoxX_Unregister`.
pub(super) fn unregister() {
    let instance = platform_instance();
    if !instance.is_null() {
        unsafe { UnregisterClassW(LIST_BOX_CLASS_NAME, instance) };
    }
}

impl Window for ListBoxX {
    fn get_id(&self) -> WindowId {
        self.state.window.get_id()
    }
    fn assign(&self, wid: WindowId) {
        self.state.window.assign(wid);
    }
    fn destroy(&self) {
        // Destroying a window runs other code, which may drop the list box.
        let state = self.state.clone();
        state.window.destroy();
    }
    fn get_client_position(&self) -> PRectangle {
        self.state.window.get_client_position()
    }
    fn set_position_relative(&self, rc: PRectangle, relative_to: &dyn Window) {
        self.state.window.set_position_relative(rc, relative_to);
    }
    fn show(&self, show: bool) {
        self.state.window.show(show);
    }
    fn invalidate_all(&self) {
        self.state.window.invalidate_all();
    }
    fn get_position(&self) -> PRectangle {
        self.state.window.get_position()
    }
    fn set_position(&self, rc: PRectangle) {
        self.state.window.set_position(rc);
    }
    fn invalidate_rectangle(&self, rc: PRectangle) {
        self.state.window.invalidate_rectangle(rc);
    }
    fn set_cursor(&self, curs: Cursor) {
        self.state.window.set_cursor(curs);
    }
    fn get_monitor_rect(&self, pt: Point) -> PRectangle {
        self.state.window.get_monitor_rect(pt)
    }
}

impl ListBox for ListBoxX {
    /// A font that is not one of the platform's changes nothing.
    fn set_font(&self, font: Option<&dyn Font>) {
        let Some(font) = font_win(font) else {
            return;
        };
        let state = &*self.state;
        let font_copy = font.h_font();
        let previous = state.font_copy.replace(font_copy);
        if !previous.is_null() {
            unsafe { DeleteObject(previous) };
        }
        state.send(WM_SETFONT, font_copy.expose_provenance(), 0);
        let code_page = if state.unicode_mode.get() {
            CP_UTF8
        } else {
            code_page_from_char_set(font.get_character_set(), CODE_PAGE_WINDOWS_LATIN) as i32
        };
        state.code_page.set(code_page);
        *state.font.borrow_mut() = Some(Rc::new(PlatformFont(font.duplicate())));
        state.graphics.borrow_mut().release();
    }

    fn create(&self, parent: &dyn Window, ctrl_id: i32, location: Point, line_height: i32, unicode_mode: bool, technology: Technology) {
        let state = &*self.state;
        let hwnd_parent = hwnd_from_window_id(parent.get_id());
        state.parent.set(hwnd_parent);
        state.ctrl_id.set(ctrl_id);
        state.location.set(location);
        state.line_height.set(line_height);
        state.unicode_mode.set(unicode_mode);
        state.code_page.set(if unicode_mode { CP_UTF8 } else { 0 });
        state.technology.set(technology);
        // Window created as popup so not clipped within parent client area
        const START_POSITION: i32 = 100; // Arbitrary as will be moved immediately
        let wid = unsafe {
            CreateWindowExW(
                WS_EX_WINDOWEDGE,
                LIST_BOX_CLASS_NAME,
                w!(""),
                WS_POPUP | state.frame_style.get(),
                START_POSITION,
                START_POSITION,
                SIZE_LIST.cx,
                SIZE_LIST.cy,
                hwnd_parent,
                ptr::null_mut(),
                window_instance(hwnd_parent),
                (&raw const state.this).cast(),
            )
        };
        state.window.assign(wid);
        state.follow_dark_background(wid);

        state.dpi.set(dpi_for_window(hwnd_parent));
        if technology != Technology::Default {
            state.device_scale_factor.set(get_device_scale_factor_when_gdi_scaling_active(hwnd_parent));
        }
        let mut location = win_point_from_point(location);
        unsafe { MapWindowPoints(hwnd_parent, ptr::null_mut(), &mut location, 1) };
        state.location.set(point_from_win_point(location));
    }

    fn set_average_char_width(&self, width: i32) {
        self.state.ave_char_width.set(width as u32);
    }

    fn set_visible_rows(&self, rows: i32) {
        self.state.desired_visible_rows.set(rows);
    }

    fn get_visible_rows(&self) -> i32 {
        self.state.desired_visible_rows.get()
    }

    fn get_desired_rect(&self) -> PRectangle {
        let state = &*self.state;
        let mut desired = state.window.get_position();

        let length = state.length();
        let mut rows = length;
        if rows == 0 || rows > state.desired_visible_rows.get() {
            rows = state.desired_visible_rows.get();
        }
        desired.bottom = desired.top + f64::from(state.item_height().wrapping_mul(rows));

        // Make a measuring surface
        let mut surface_item = state.surfaces.allocate(state.technology.get());
        surface_item.init(state.window.get_id());
        surface_item.set_mode(SurfaceMode::new(state.code_page.get(), false));

        // Find the widest item in pixels
        let font = state.font();
        let font = font.as_deref().map(|font| font as &dyn Font);
        let mut text_size = 0;
        for text in state.items().texts() {
            text_size = text_size.max(trunc_i32(surface_item.width_text(font, text).ceil()));
        }

        state.max_char_width.set(trunc_i32(surface_item.width_text(font, b"W").ceil()) as u32);
        let average_char_width = trunc_i32(surface_item.average_char_width(font));

        let width = state
            .min_client_width()
            .max(text_size)
            .max(state.max_item_characters.get().wrapping_add(1).wrapping_mul(average_char_width));

        desired.right = desired.left + f64::from(state.text_offset()) + f64::from(width) + f64::from(TEXT_INSET_X * 2);
        if length > rows {
            desired.right += f64::from(system_metrics_for_dpi(SM_CXVSCROLL, state.dpi.get()));
        }

        state.adjust_window_rect(desired, state.dpi.get())
    }

    fn caret_from_edge(&self) -> i32 {
        let state = &*self.state;
        let rc = state.adjust_window_rect(PRectangle::default(), state.dpi.get());
        state.text_offset() + trunc_i32(f64::from(TEXT_INSET_X) + (0.0 - rc.left) - 1.0)
    }

    fn clear(&self) {
        self.state.clear();
    }

    fn length(&self) -> i32 {
        self.state.length()
    }

    fn select(&self, n: i32) {
        // The delegate may drop the list box.
        let state = self.state.clone();
        // We are going to scroll to centre on the new selection and then select it, so disable
        // redraw to avoid flicker caused by a painting new selection twice in unselected and then
        // selected states
        state.set_redraw(false);
        state.centre_item(n);
        state.send(LB_SETCURSEL, n as WPARAM, 0);
        state.on_sel_change();
        state.set_redraw(true);
    }

    fn get_selection(&self) -> i32 {
        self.state.get_selection()
    }

    fn get_value(&self, n: i32) -> Vec<u8> {
        usize::try_from(n).map_or_else(|_| Vec::new(), |n| self.state.items().get(n).0.to_vec())
    }

    /// `xpm_data` is the text form; an image that the original rejects with an exception
    /// is not registered.
    fn register_image(&self, image_type: i32, image: &Xpm) {
        self.state.images.borrow_mut().add_image(image_type, Box::new(RgbaImage::from_xpm(image)));
    }

    fn register_rgba_image(&self, image_type: i32, width: i32, height: i32, pixels_image: &[u8]) {
        self.state.images.borrow_mut().add_image(image_type, Box::new(RgbaImage::new(width, height, 1.0, Some(pixels_image))));
    }

    fn clear_registered_images(&self) {
        self.state.images.borrow_mut().clear();
    }

    fn set_delegate(&self, delegate: Option<Weak<dyn IListBoxDelegate>>) {
        *self.state.delegate.borrow_mut() = delegate;
    }

    fn set_list(&self, list: &[u8], separator: u8, typesep: u8) {
        let state = &*self.state;
        // Turn off redraw while populating the list - this has a significant effect, even if
        // the listbox is not visible.
        state.set_redraw(false);
        state.clear();
        let items = LineToItem::parse(list, separator, typesep);
        let longest = items.texts().map(<[u8]>::len).max().unwrap_or(0);
        state.max_item_characters.set(i32::try_from(longest).unwrap_or(i32::MAX));
        let count = items.count();
        *state.items.borrow_mut() = Rc::new(items);

        // Finally populate the listbox itself with the correct number of items
        state.send(LB_INITSTORAGE, count as WPARAM, 0);
        for j in 0..count {
            state.send(LB_ADDSTRING, 0, (j + 1) as LPARAM);
        }
        state.set_redraw(true);
    }

    /// The window itself gets another frame when it is created the next time.
    fn set_options(&self, options: ListOptions) {
        self.state.options.set(options);
        let fixed = flag_set(options.options.0, AutoCompleteOption::FixedSize.0);
        self.state.frame_style.set(if fixed { WS_BORDER } else { WS_THICKFRAME });
    }
}
