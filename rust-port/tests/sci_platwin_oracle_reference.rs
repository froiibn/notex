//! Differential tests of the Rust port of the window side of Scintilla's Win32 platform
//! layer (`src/sci/win32`) against the originals PlatWin.cxx and ListBox.cxx compiled
//! unchanged (`tests/native_sci_platwin_oracle.cxx`). Scripts of integers, reals and text,
//! random from a seed where not written by hand, drive real windows on both sides, one
//! side after the other with the same parent window at the same place. Each side returns a
//! log of doubles: results, the positions, styles and state of the windows after every
//! step, notifications, calls of the surfaces and hashes of pixels. The logs must agree
//! bit for bit.
//!
//! The windows are on a desktop of their own that is never shown, so the tests neither
//! take the focus nor move the mouse. For the same reason the position of the mouse is
//! given by the script on both sides, and so are monitors other than the PC's own.
//!
//! Not compared here: smooth cursors drawn with Direct2D, the choice of an item in a menu,
//! what the user sees of a window, moving between real monitors, and anything that the
//! original leaves undefined: a line height of 0, image numbers that overflow, the
//! rectangle of a list box without a window, and a list box dropped by its delegate. Unit
//! tests in `src/sci/win32/tests.rs` check the port's answers to these.
//!
//! Scintilla is Copyright 1998-2025 by Neil Hodgson <neilh@scintilla.org>; its
//! License.txt describes the conditions under which it may be distributed.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr;
use std::rc::{Rc, Weak};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateFontIndirectW, CreateSolidBrush, DeleteDC, DeleteObject, FillRect, GdiFlush, GetCurrentObject, GetDIBits, GetObjectW,
    GetUpdateRect, SetPixel, ValidateRect, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIBSECTION, DIB_RGB_COLORS, HDC, HFONT, LOGFONTW, OBJ_BITMAP,
    RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, RDW_UPDATENOW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS, GR_USEROBJECTS};
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODT_LISTBOX};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, VK_DOWN, VK_END, VK_HOME, VK_NEXT, VK_PRIOR, VK_RETURN, VK_UP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::sci_view_oracle_reference::{l, lb, lcolour, li, lrect, ltext, Reader, Rng, Script, LOG};
use crate::sci::geometry::{ColourRGBA, ColourStop, Fill, FillStroke, PRectangle, Point, Stroke, XYPosition};
use crate::sci::platform_window::{Cursor, IListBoxDelegate, ListBox, ListBoxEvent, ListOptions, Window};
use crate::sci::scintilla_types::{AutoCompleteOption, CharacterSet, Supports, Technology};
use crate::sci::surface::{Ends, Font, FontParameters, GradientOptions, IScreenLine, IScreenLineLayout, Platform, Surface, SurfaceId, SurfaceMode, WindowId};
use crate::sci::win32::bitmap::GdiBitMap;
use crate::sci::win32::cursor::load_reverse_arrow_cursor;
use crate::sci::win32::dpi::{
    adjust_window_rect_for_dpi, dpi_for_window, get_device_scale_factor_when_gdi_scaling_active, monitor_from_window_handle_scaling, system_metrics_for_dpi,
};
use crate::sci::win32::list_box::ListBoxX;
use crate::sci::win32::platform::Win32Platform;
use crate::sci::win32::test_support::{change_screen, on_private_desktop, override_dpi, DpiOverride, FakeMonitor, FakeScreen};
use crate::sci::win32::text::{code_page_from_char_set, text_wide};
use crate::sci::win32::window::{Menu, Win32Window};
use crate::sci::win32::{
    colour_from_sys, platform_finalise, platform_initialise, point_from_win_point, prectangle_from_rect, rect_from_prectangle, size_of_rect,
    win_point_from_point, DcTarget, FontWin, MouseWheelDelta, PlatformFont, SurfaceFactory,
};
use crate::sci::xpm::Xpm;

unsafe extern "C" {
    fn notex_platwin_oracle_start(instance: *mut c_void);
    fn notex_platwin_oracle_finish();
    fn notex_platwin_oracle_run(kind: i32, ints: *const i64, n_ints: usize, reals: *const f64, n_reals: usize, text: *const u8, n_text: usize, length: *mut usize) -> *const f64;
    fn notex_platwin_oracle_desktop_redraws() -> i32;
}

// Not in the features of windows-sys that the product uses.
#[link(name = "user32")]
unsafe extern "system" {
    #[link_name = "GetDpiForWindow"]
    fn system_dpi_for_window(hwnd: HWND) -> u32;
    #[link_name = "SetThreadDpiAwarenessContext"]
    fn set_thread_dpi_awareness_context(context: *mut c_void) -> *mut c_void;
}

fn fnv(data: &[u8]) -> u32 {
    data.iter().fold(2_166_136_261, |hash, &byte| (hash ^ u32::from(byte)).wrapping_mul(16_777_619))
}

fn fnv_pixels(pixels: &[u32]) -> i64 {
    let bytes: Vec<u8> = pixels.iter().flat_map(|pixel| pixel.to_le_bytes()).collect();
    i64::from(fnv(&bytes))
}

fn lwinrect(rc: &RECT) {
    for edge in [rc.left, rc.top, rc.right, rc.bottom] {
        li(i64::from(edge));
    }
}

fn send(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> i64 {
    (unsafe { SendMessageW(hwnd, message, wparam, lparam) }) as i64
}

fn window_rect(hwnd: HWND) -> RECT {
    let mut rc = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rc) };
    rc
}

impl Reader<'_> {
    fn pt(&mut self) -> Point {
        let x = self.r();
        Point::new(x, self.r())
    }
    fn win_rect(&mut self) -> RECT {
        let (left, top, right, bottom) = (self.int(), self.int(), self.int(), self.int());
        RECT { left, top, right, bottom }
    }
    fn window(&mut self) -> HWND {
        ptr::with_exposed_provenance_mut(self.i() as usize)
    }
    fn colour_optional(&mut self) -> Option<ColourRGBA> {
        self.b().then(|| self.colour())
    }
}

// Fonts and surfaces.

struct OracleFont {
    height: i32,
    character_set: CharacterSet,
}

impl Font for OracleFont {}

impl FontWin for OracleFont {
    fn h_font(&self) -> HFONT {
        let lf = LOGFONTW { lfHeight: -self.height, ..Default::default() };
        unsafe { CreateFontIndirectW(&lf) }
    }
    fn duplicate(&self) -> Box<dyn FontWin> {
        Box::new(Self { height: self.height, character_set: self.character_set })
    }
    fn get_character_set(&self) -> CharacterSet {
        self.character_set
    }
}

/// A font of another platform.
struct ForeignFont;

impl Font for ForeignFont {}

fn oracle_font(font: Option<&dyn Font>) -> Option<&OracleFont> {
    let font: &dyn std::any::Any = font?;
    let font = font.downcast_ref::<PlatformFont>().expect("a font of this platform");
    let font: &dyn std::any::Any = &*font.0;
    Some(font.downcast_ref::<OracleFont>().expect("the test's font"))
}

fn font_size(font: Option<&dyn Font>) -> f64 {
    oracle_font(font).map_or(10.0, |font| f64::from(font.height))
}

fn lfont(font: Option<&dyn Font>) {
    let font = oracle_font(font);
    li(font.map_or(0, |font| i64::from(font.height)));
    li(font.map_or(-1, |font| i64::from(font.character_set.0)));
}

#[derive(Clone, Copy)]
struct D2DAnswers {
    load: bool,
    create: bool,
    bind: bool,
    end: bool,
}

thread_local! {
    static D2D: Cell<D2DAnswers> = const { Cell::new(D2DAnswers { load: false, create: true, bind: true, end: true }) };
    static LIVE_SURFACES: Cell<i32> = const { Cell::new(0) };
}

struct OracleTarget(Rc<Cell<HDC>>);

impl DcTarget for OracleTarget {
    fn bind_dc(&self, hdc: HDC, rc: &RECT) -> bool {
        l(603.0);
        lb(!hdc.is_null());
        lwinrect(rc);
        self.0.set(hdc);
        D2D.get().bind
    }
    fn surface_id(&self) -> SurfaceId {
        Rc::as_ptr(&self.0).cast_mut().cast()
    }
    fn begin_draw(&self) {
        l(601.0);
    }
    fn end_draw(&self) -> bool {
        l(602.0);
        D2D.get().end
    }
}

impl Drop for OracleTarget {
    fn drop(&mut self) {
        l(604.0);
    }
}

struct OracleSurfaces;

impl SurfaceFactory for OracleSurfaces {
    fn allocate(&self, technology: Technology) -> Box<dyn Surface> {
        l(600.0);
        li(i64::from(technology.0));
        LIVE_SURFACES.set(LIVE_SURFACES.get() + 1);
        Box::new(OracleSurface { dc: ptr::null_mut(), technology })
    }
    fn create_dc_target(&self, dpi: f32) -> Option<Box<dyn DcTarget>> {
        if !D2D.get().load {
            return None;
        }
        l(605.0);
        l(f64::from(dpi));
        // The kinds of the target and of its pixels are up to the factory.
        lb(true);
        lb(true);
        D2D.get().create.then(|| -> Box<dyn DcTarget> { Box::new(OracleTarget(Rc::new(Cell::new(ptr::null_mut())))) })
    }
}

struct OracleSurface {
    dc: HDC,
    technology: Technology,
}

impl OracleSurface {
    fn fill(&self, rc: PRectangle, colour: u32) {
        if !self.dc.is_null() {
            let rcw = rect_from_prectangle(rc);
            unsafe {
                let brush = CreateSolidBrush(colour & 0xffffff);
                FillRect(self.dc, &rcw, brush);
                DeleteObject(brush);
            }
        }
    }
}

impl Drop for OracleSurface {
    fn drop(&mut self) {
        l(699.0);
        LIVE_SURFACES.set(LIVE_SURFACES.get() - 1);
    }
}

/// The list box makes none of these calls.
macro_rules! unexpected {
    ($($name:ident($($argument:ident: $kind:ty),*) $(-> $result:ty)?;)*) => {
        $(fn $name(&mut self, $($argument: $kind),*) $(-> $result)? {
            unreachable!(stringify!($name))
        })*
    };
}

impl Surface for OracleSurface {
    fn init(&mut self, wid: WindowId) {
        l(610.0);
        lb(!wid.is_null());
    }
    fn init_drawing(&mut self, sid: SurfaceId, wid: WindowId) {
        l(611.0);
        lb(!sid.is_null());
        lb(!wid.is_null());
        self.dc = if self.technology == Technology::Default { sid } else { unsafe { &*sid.cast::<Cell<HDC>>() }.get() };
    }
    fn set_mode(&mut self, mode: SurfaceMode) {
        l(612.0);
        li(i64::from(mode.code_page));
        lb(mode.bidi_r2l);
    }
    fn fill_rectangle(&mut self, rc: PRectangle, fill: Fill) {
        l(613.0);
        lrect(rc);
        lcolour(fill.colour);
        self.fill(rc, fill.colour.opaque_rgb() as u32);
    }
    fn draw_rgba_image(&mut self, rc: PRectangle, width: i32, height: i32, pixels_image: &[u8]) {
        l(614.0);
        lrect(rc);
        li(i64::from(width));
        li(i64::from(height));
        let hash = fnv(pixels_image);
        li(i64::from(hash));
        self.fill(rc, hash);
    }
    fn draw_text_clipped(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        l(615.0);
        lrect(rc);
        lfont(font);
        l(ybase);
        ltext(text);
        lcolour(fore);
        lcolour(back);
        let mut x = rc.left;
        for &c in text {
            let end = x + 1.0 + f64::from(c & 1);
            self.fill(PRectangle::new(x, rc.top, if end < rc.right { end } else { rc.right }, rc.bottom), fore.opaque_rgb() as u32);
            x += 3.0;
        }
    }
    fn width_text(&mut self, font: Option<&dyn Font>, text: &[u8]) -> XYPosition {
        l(616.0);
        lfont(font);
        ltext(text);
        text.iter().fold(0.0, |width, &c| width + font_size(font) * (0.375 + f64::from(c & 7) * 0.0625))
    }
    fn ascent(&mut self, font: Option<&dyn Font>) -> XYPosition {
        l(617.0);
        lfont(font);
        font_size(font) * 0.8125
    }
    fn average_char_width(&mut self, font: Option<&dyn Font>) -> XYPosition {
        l(618.0);
        lfont(font);
        font_size(font) * 0.53125
    }
    unexpected! {
        allocate_pix_map(_width: i32, _height: i32) -> Box<dyn Surface>;
        release();
        supports_feature(_feature: Supports) -> i32;
        initialised() -> bool;
        log_pixels_y() -> i32;
        pixel_divisions() -> i32;
        device_height_font(_points: i32) -> i32;
        line_draw(_start: Point, _end: Point, _stroke: Stroke);
        poly_line(_pts: &[Point], _stroke: Stroke);
        polygon(_pts: &[Point], _fill_stroke: FillStroke);
        rectangle_draw(_rc: PRectangle, _fill_stroke: FillStroke);
        rectangle_frame(_rc: PRectangle, _stroke: Stroke);
        fill_rectangle_aligned(_rc: PRectangle, _fill: Fill);
        fill_rectangle_pattern(_rc: PRectangle, _surface_pattern: &mut dyn Surface);
        rounded_rectangle(_rc: PRectangle, _fill_stroke: FillStroke);
        alpha_rectangle(_rc: PRectangle, _corner_size: XYPosition, _fill_stroke: FillStroke);
        gradient_rectangle(_rc: PRectangle, _stops: &[ColourStop], _options: GradientOptions);
        ellipse(_rc: PRectangle, _fill_stroke: FillStroke);
        stadium(_rc: PRectangle, _fill_stroke: FillStroke, _ends: Ends);
        copy(_rc: PRectangle, _from: Point, _surface_source: &mut dyn Surface);
        layout(_screen_line: &dyn IScreenLine) -> Option<Box<dyn IScreenLineLayout>>;
        draw_text_no_clip(_rc: PRectangle, _font: Option<&dyn Font>, _ybase: XYPosition, _text: &[u8], _fore: ColourRGBA, _back: ColourRGBA);
        draw_text_transparent(_rc: PRectangle, _font: Option<&dyn Font>, _ybase: XYPosition, _text: &[u8], _fore: ColourRGBA);
        measure_widths(_font: Option<&dyn Font>, _text: &[u8], _positions: &mut [XYPosition]);
        draw_text_no_clip_utf8(_rc: PRectangle, _font: Option<&dyn Font>, _ybase: XYPosition, _text: &[u8], _fore: ColourRGBA, _back: ColourRGBA);
        draw_text_clipped_utf8(_rc: PRectangle, _font: Option<&dyn Font>, _ybase: XYPosition, _text: &[u8], _fore: ColourRGBA, _back: ColourRGBA);
        draw_text_transparent_utf8(_rc: PRectangle, _font: Option<&dyn Font>, _ybase: XYPosition, _text: &[u8], _fore: ColourRGBA);
        measure_widths_utf8(_font: Option<&dyn Font>, _text: &[u8], _positions: &mut [XYPosition]);
        width_text_utf8(_font: Option<&dyn Font>, _text: &[u8]) -> XYPosition;
        descent(_font: Option<&dyn Font>) -> XYPosition;
        internal_leading(_font: Option<&dyn Font>) -> XYPosition;
        height(_font: Option<&dyn Font>) -> XYPosition;
        set_clip(_rc: PRectangle);
        pop_clip();
        flush_cached_state();
        flush_drawing();
    }
}

// The runs, as in the harness.

fn screen_from_script(s: &mut Reader<'_>) {
    let mut screen = FakeScreen::default();
    if s.b() {
        let x = s.int();
        screen.cursor = Some(POINT { x, y: s.int() });
    }
    for _ in 0..s.int() {
        let bounds = s.win_rect();
        screen.monitors.push(FakeMonitor { bounds, work: s.win_rect() });
    }
    if s.b() {
        let mut values = Vec::new();
        for name in ["CursorBaseSize", "CursorType", "CursorColor"] {
            if s.b() {
                values.push((name, s.i() as u32));
            }
        }
        screen.settings = Some(values);
    }
    change_screen(|current| *current = screen);
}

fn override_dpi_from_script(s: &mut Reader<'_>) {
    let (window_dpi, scale_percent) = (s.int() as u32, s.int());
    override_dpi(DpiOverride { window_dpi, scale_percent, missing: s.int() as u32 });
}

struct ListRun {
    hwnd_parent: HWND,
    parent: Win32Window,
    lb: ListBoxX,
    this: Weak<ListRun>,
    /// What to do at the next notification.
    action: Cell<i32>,
}

impl IListBoxDelegate for ListRun {
    fn list_notify(&self, event: ListBoxEvent) {
        l(700.0);
        li(event.event as i64);
        li(i64::from(self.lb.get_selection()));
        ltext(&self.lb.get_value(self.lb.get_selection()));
        match self.action.replace(0) {
            1 => self.lb.destroy(),
            2 => self.lb.set_list(b"refilled?1 in the?2 middle", b' ', b'?'),
            3 => self.lb.select(2),
            4 => self.lb.clear(),
            5 => self.lb.show(false),
            6 => self.lb.set_position(PRectangle::new(40.0, 50.0, 260.0, 170.0)),
            7 => {
                self.lb.set_font(None);
                self.lb.set_delegate(None);
            }
            8 => {
                self.lb.destroy();
                self.lb.create(&self.parent, 9, Point::new(5.0, 6.0), 14, true, Technology::Default);
                self.lb.set_list(b"made again", b' ', b'?');
            }
            _ => {}
        }
        l(701.0);
    }
}

impl ListRun {
    fn outer(&self) -> HWND {
        self.lb.get_id()
    }

    fn inner(&self) -> HWND {
        if self.lb.created() { unsafe { GetWindow(self.outer(), GW_CHILD) } } else { ptr::null_mut() }
    }

    fn log_state(&self) {
        let outer = self.outer();
        let window = self.lb.created() && unsafe { IsWindow(outer) } != 0;
        lb(self.lb.created());
        lb(window);
        li(i64::from(self.lb.length()));
        li(i64::from(self.lb.get_selection()));
        li(i64::from(self.lb.get_visible_rows()));
        if !window {
            return;
        }
        let log_styles = |hwnd| {
            li(i64::from(unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32));
            li(i64::from(unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32));
        };
        lrect(self.lb.get_position());
        lrect(self.lb.get_client_position());
        log_styles(outer);
        lb(unsafe { GetWindow(outer, GW_OWNER) } == self.hwnd_parent);
        lb(unsafe { GetCapture() } == outer);
        li(i64::from(unsafe { system_dpi_for_window(outer) }));
        let inner = self.inner();
        lb(!inner.is_null());
        lwinrect(&window_rect(inner));
        log_styles(inner);
        li(i64::from(unsafe { GetDlgCtrlID(inner) }));
        for message in [LB_GETCOUNT, LB_GETCURSEL, LB_GETTOPINDEX, LB_GETITEMHEIGHT] {
            li(send(inner, message, 0, 0));
        }
        let font: HFONT = ptr::with_exposed_provenance_mut(send(inner, WM_GETFONT, 0, 0) as usize);
        let mut lf = LOGFONTW::default();
        if !font.is_null() {
            unsafe { GetObjectW(font, size_of::<LOGFONTW>() as i32, (&raw mut lf).cast()) };
        }
        li(i64::from(lf.lfHeight));
        log_update(outer);
        log_update(inner);
    }

    fn draw_item(&self, s: &mut Reader<'_>) {
        let (width, height) = (s.int(), s.int());
        let mut bm = GdiBitMap::default();
        bm.create(ptr::null_mut(), width, -height);
        let pixels = unsafe { std::slice::from_raw_parts_mut(bm.pixels(), (width * height) as usize) };
        for (i, pixel) in pixels.iter_mut().enumerate() {
            *pixel = (i as u32).wrapping_mul(2_654_435_761) & 0xffffff;
        }
        let mut dis = DRAWITEMSTRUCT { CtlType: ODT_LISTBOX, itemID: s.int() as u32, itemAction: s.int() as u32, itemState: s.int() as u32, ..Default::default() };
        dis.rcItem = s.win_rect();
        dis.hwndItem = self.inner();
        dis.hDC = bm.dc();
        li(send(self.outer(), WM_DRAWITEM, 0, (&raw const dis).expose_provenance() as LPARAM));
        unsafe { GdiFlush() };
        li(fnv_pixels(pixels));
    }

    fn resize(&self, s: &mut Reader<'_>) {
        let absolute = s.b();
        let hit = s.int();
        let start = POINT { x: s.int(), y: s.int() };
        let moves = s.int();
        let end = if s.b() { WM_LBUTTONUP } else { WM_CANCELMODE };
        let outer = self.outer();
        change_screen(|screen| screen.cursor = Some(start));
        li(send(outer, WM_NCLBUTTONDOWN, hit as WPARAM, 0));
        lb(unsafe { GetCapture() } == outer);
        for _ in 0..moves {
            let mut pt = POINT { x: s.int(), y: s.int() };
            if !absolute {
                pt.x += start.x;
                pt.y += start.y;
            }
            change_screen(|screen| screen.cursor = Some(pt));
            li(send(outer, WM_MOUSEMOVE, 1, 0));
            // The original reads a rectangle that nothing has set when there is no window.
            if self.lb.created() {
                lrect(self.lb.get_position());
            }
        }
        if s.b() {
            li(send(outer, end, 0, 0));
            lb(unsafe { GetCapture() } == outer);
        }
    }

    fn hit_test(&self, s: &mut Reader<'_>) {
        for _ in 0..s.int() {
            let rc = window_rect(self.outer());
            let corner = s.int();
            let x = if corner & 1 != 0 { rc.right } else { rc.left } + s.int();
            let y = if corner & 2 != 0 { rc.bottom } else { rc.top } + s.int();
            li(send(self.outer(), WM_NCHITTEST, 0, point_lparam(x, y)));
        }
    }

    fn step(&self, s: &mut Reader<'_>) {
        let list = &self.lb;
        let kind = s.int();
        STEP_KINDS.with_borrow_mut(|kinds| kinds.push(kind));
        match kind {
            0 => {
                list.destroy();
                let ctrl_id = s.int();
                let location = s.pt();
                let line_height = s.int();
                let unicode_mode = s.b();
                list.create(&self.parent, ctrl_id, location, line_height, unicode_mode, Technology(s.int()));
            }
            1 => {
                let kind = s.int();
                let height = s.int();
                let font = PlatformFont(Box::new(OracleFont { height, character_set: CharacterSet(s.int()) }));
                list.set_font([None, Some(&ForeignFont as &dyn Font), Some(&font)][kind as usize]);
            }
            2 => list.set_average_char_width(s.int()),
            3 => list.set_visible_rows(s.int()),
            4 => {
                if list.created() {
                    lrect(list.get_desired_rect());
                }
            }
            5 => li(i64::from(list.caret_from_edge())),
            6 => list.clear(),
            7 => list.select(s.int()),
            8 => ltext(&list.get_value(s.int())),
            9 => {
                let image_type = s.int();
                if let Ok(image) = Xpm::from_text(s.t()) {
                    list.register_image(image_type, &image);
                }
            }
            10 => {
                let (image_type, width, height) = (s.int(), s.int(), s.int());
                list.register_rgba_image(image_type, width, height, s.t());
            }
            11 => list.clear_registered_images(),
            12 => {
                let (separator, typesep) = (s.int() as u8, s.int() as u8);
                list.set_list(s.t(), separator, typesep);
            }
            13 => {
                let mut options = ListOptions {
                    fore: s.colour_optional(),
                    back: s.colour_optional(),
                    fore_selected: s.colour_optional(),
                    back_selected: s.colour_optional(),
                    ..Default::default()
                };
                options.options = AutoCompleteOption(s.int());
                list.set_options(options);
            }
            14 => list.set_position_relative(s.rect(), &self.parent),
            15 => list.set_position(s.rect()),
            16 => list.show(s.b()),
            17 => list.invalidate_all(),
            18 => list.invalidate_rectangle(s.rect()),
            19 => {
                let pt = s.pt();
                if list.created() {
                    lrect(list.get_monitor_rect(pt));
                }
            }
            20 => list.destroy(),
            21 => {
                let on = s.b();
                self.action.set(s.int());
                list.set_delegate(on.then(|| self.this.clone() as Weak<dyn IListBoxDelegate>));
            }
            22 => {
                let target = if s.b() { self.inner() } else { self.outer() };
                let message = s.int() as u32;
                let wparam = s.i() as WPARAM;
                li(send(target, message, wparam, s.i() as LPARAM));
            }
            23 => self.hit_test(s),
            24 => self.resize(s),
            25 => {
                let flags = if s.b() { RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW | RDW_ERASE } else { RDW_UPDATENOW | RDW_ALLCHILDREN };
                li(i64::from(unsafe { windows_sys::Win32::Graphics::Gdi::RedrawWindow(self.outer(), ptr::null(), ptr::null_mut(), flags) }));
            }
            26 => self.draw_item(s),
            27 => {
                let mut mmi = MINMAXINFO::default();
                li(send(self.outer(), WM_GETMINMAXINFO, 0, (&raw mut mmi).expose_provenance() as LPARAM));
                for size in [mmi.ptMinTrackSize, mmi.ptMaxTrackSize] {
                    li(i64::from(size.x));
                    li(i64::from(size.y));
                }
            }
            28 => {
                let mut mis = MEASUREITEMSTRUCT::default();
                li(send(self.outer(), WM_MEASUREITEM, 0, (&raw mut mis).expose_provenance() as LPARAM));
                li(i64::from(mis.itemHeight));
            }
            29 => screen_from_script(s),
            30 => override_dpi_from_script(s),
            31 => {
                let (load, create) = (s.b(), s.b());
                let bind = s.b();
                D2D.set(D2DAnswers { load, create, bind, end: s.b() });
            }
            32 => {
                let rc = s.win_rect();
                unsafe { SetWindowPos(self.hwnd_parent, ptr::null_mut(), rc.left, rc.top, rc.right, rc.bottom, SWP_NOZORDER | SWP_NOACTIVATE) };
            }
            33 => {
                if list.created() {
                    list.set_position(list.get_desired_rect());
                }
            }
            34 => {
                let pt = s.pt();
                let width = s.int();
                if !list.created() {
                    return;
                }
                let mut rc_list = list.get_desired_rect();
                let height_alloced = f64::from(rc_list.height() as i32);
                rc_list.left = pt.x - f64::from(list.caret_from_edge());
                rc_list.top = pt.y;
                rc_list.right = rc_list.left + f64::from(width);
                rc_list.bottom = rc_list.top + height_alloced;
                list.set_position_relative(rc_list, &self.parent);
            }
            _ => {}
        }
    }
}

fn point_lparam(x: i32, y: i32) -> LPARAM {
    ((y as u16 as isize) << 16) | (x as u16 as isize)
}

fn log_update(hwnd: HWND) {
    let mut update = RECT::default();
    li(i64::from(unsafe { GetUpdateRect(hwnd, &mut update, 0) }));
    lwinrect(&update);
}

fn run_list(s: &mut Reader<'_>) {
    let hwnd_parent = s.window();
    let run = Rc::new_cyclic(|this: &Weak<ListRun>| ListRun {
        hwnd_parent,
        parent: Win32Window::new(hwnd_parent),
        lb: ListBoxX::new(Rc::new(OracleSurfaces)),
        this: this.clone(),
        action: Cell::new(0),
    });
    for _ in 0..s.int() {
        l(800.0);
        run.step(s);
        run.log_state();
    }
    run.lb.destroy();
    lb(LIVE_SURFACES.get() > 0);
}

fn run_window(s: &mut Reader<'_>) {
    let window = Win32Window::default();
    lrect(window.get_client_position());
    lb(window.created());
    window.assign(s.window());
    let other = Win32Window::new(s.window());
    let hwnd = window.get_id();
    for _ in 0..s.int() {
        l(801.0);
        match s.int() {
            0 => window.set_position(s.rect()),
            1 => window.set_position_relative(s.rect(), &other),
            2 => lrect(window.get_monitor_rect(s.pt())),
            3 => window.show(s.b()),
            4 => {
                unsafe { ValidateRect(hwnd, ptr::null()) };
                window.invalidate_rectangle(s.rect());
            }
            5 => window.invalidate_all(),
            6 => {
                const CURSORS: [Cursor; 9] = [
                    Cursor::Invalid,
                    Cursor::Text,
                    Cursor::Arrow,
                    Cursor::Up,
                    Cursor::Wait,
                    Cursor::Horizontal,
                    Cursor::Vertical,
                    Cursor::ReverseArrow,
                    Cursor::Hand,
                ];
                window.set_cursor(CURSORS[s.int() as usize]);
                let cursor = unsafe { GetCursor() };
                for name in [IDC_IBEAM, IDC_ARROW, IDC_UPARROW, IDC_WAIT, IDC_SIZEWE, IDC_SIZENS, IDC_HAND] {
                    lb(unsafe { LoadCursorW(ptr::null_mut(), name) } == cursor);
                }
            }
            7 => screen_from_script(s),
            _ => {}
        }
        lrect(window.get_position());
        lrect(window.get_client_position());
        li(i64::from(unsafe { IsWindowVisible(hwnd) }));
        log_update(hwnd);
    }
    window.destroy();
    lb(window.created());
    li(i64::from(unsafe { IsWindow(hwnd) }));
    window.destroy();
}

fn run_dpi(s: &mut Reader<'_>) {
    let hwnd = s.window();
    li(i64::from(override_dpi_from_script_returning_system(s)));
    li(i64::from(dpi_for_window(hwnd)));
    l(f64::from(get_device_scale_factor_when_gdi_scaling_active(hwnd)));
    li(monitor_from_window_handle_scaling(hwnd).addr() as i64);
    for _ in 0..s.int() {
        let index = s.int();
        li(i64::from(system_metrics_for_dpi(index, s.int() as u32)));
    }
    for _ in 0..s.int() {
        let mut rc = s.win_rect();
        let style = s.i() as u32;
        adjust_window_rect_for_dpi(&mut rc, style, s.int() as u32);
        lwinrect(&rc);
    }
}

fn override_dpi_from_script_returning_system(s: &mut Reader<'_>) -> u32 {
    let (window_dpi, scale_percent) = (s.int() as u32, s.int());
    override_dpi(DpiOverride { window_dpi, scale_percent, missing: s.int() as u32 })
}

fn run_cursor(s: &mut Reader<'_>) {
    screen_from_script(s);
    let cursor = load_reverse_arrow_cursor(s.int() as u32, None);
    lb(!cursor.is_null());
    let mut info = ICONINFO::default();
    if cursor.is_null() || unsafe { GetIconInfo(cursor, &mut info) } == 0 {
        return;
    }
    li(i64::from(info.fIcon));
    li(i64::from(info.xHotspot));
    li(i64::from(info.yHotspot));
    unsafe {
        let hdc = CreateCompatibleDC(ptr::null_mut());
        for hbm in [info.hbmMask, info.hbmColor] {
            let mut bitmap = BITMAP::default();
            li(i64::from(GetObjectW(hbm, size_of::<BITMAP>() as i32, (&raw mut bitmap).cast())));
            li(i64::from(bitmap.bmWidth));
            li(i64::from(bitmap.bmHeight));
            li(i64::from(bitmap.bmBitsPixel));
            let header = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: bitmap.bmWidth,
                biHeight: -bitmap.bmHeight,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            };
            let mut bi = BITMAPINFO { bmiHeader: header, ..Default::default() };
            let mut pixels = vec![0u32; (bitmap.bmWidth * bitmap.bmHeight) as usize];
            li(i64::from(GetDIBits(hdc, hbm, 0, bitmap.bmHeight as u32, pixels.as_mut_ptr().cast(), &mut bi, DIB_RGB_COLORS)));
            li(pixels.iter().filter(|&&pixel| pixel != 0).count() as i64);
            li(fnv_pixels(&pixels));
            DeleteObject(hbm);
        }
        DeleteDC(hdc);
        DestroyCursor(cursor);
    }
}

fn log_gdi_bit_map(bm: &GdiBitMap) {
    lb(bm.is_valid());
    lb(!bm.dc().is_null());
    lb(!bm.pixels().is_null());
    if bm.is_valid() {
        let mut section = DIBSECTION::default();
        let selected = unsafe { GetCurrentObject(bm.dc(), OBJ_BITMAP as u32) };
        li(i64::from(unsafe { GetObjectW(selected, size_of::<DIBSECTION>() as i32, (&raw mut section).cast()) }));
        li(i64::from(section.dsBm.bmWidth));
        li(i64::from(section.dsBm.bmHeight));
        li(i64::from(section.dsBm.bmWidthBytes));
        li(i64::from(section.dsBm.bmBitsPixel));
        li(i64::from(section.dsBmih.biSize));
        li(i64::from(section.dsBmih.biWidth));
        li(i64::from(section.dsBmih.biHeight));
        li(i64::from(section.dsBmih.biCompression));
        for field in section.dsBitfields {
            li(i64::from(field));
        }
        lb(ptr::eq(section.dsBm.bmBits, bm.pixels().cast()));
    }
}

fn run_bit_map(s: &mut Reader<'_>) {
    let mut bm = GdiBitMap::default();
    log_gdi_bit_map(&bm);
    for _ in 0..s.int() {
        let (width, height) = (s.int(), s.int());
        bm.create(ptr::null_mut(), width, height);
        log_gdi_bit_map(&bm);
        if bm.is_valid() {
            unsafe { SetPixel(bm.dc(), 0, 0, 0x0003_0201) };
            unsafe { GdiFlush() };
            li(fnv_pixels(unsafe { std::slice::from_raw_parts(bm.pixels(), (width * height.abs()) as usize) }));
        }
        if s.b() {
            let hbm = bm.extract();
            lb(!hbm.is_null());
            lb(unsafe { GetCurrentObject(bm.dc(), OBJ_BITMAP as u32) } == hbm);
            lb(bm.extract() == hbm);
        }
        if s.b() {
            bm.release();
            log_gdi_bit_map(&bm);
        }
    }
}

fn run_helpers(s: &mut Reader<'_>) {
    let mut wheel_delta = MouseWheelDelta::default();
    for _ in 0..s.int() {
        let step = wheel_delta.accumulate(s.i() as WPARAM);
        lb(step);
        if step || s.b() {
            li(i64::from(wheel_delta.actions()));
        }
    }
    for _ in 0..s.int() {
        let character_set = CharacterSet(s.int());
        li(i64::from(code_page_from_char_set(character_set, s.int() as u32)));
    }
    for _ in 0..s.int() {
        let code_page = s.int();
        let wide = text_wide(s.t(), code_page);
        li(wide.len() as i64);
        for unit in wide {
            li(i64::from(unit));
        }
    }
    for _ in 0..s.int() {
        let prc = s.rect();
        let rc = rect_from_prectangle(prc);
        lwinrect(&rc);
        lrect(prectangle_from_rect(rc));
        let size = size_of_rect(rc);
        li(i64::from(size.cx));
        li(i64::from(size.cy));
        let pt = win_point_from_point(Point::new(prc.left, prc.bottom));
        let point = point_from_win_point(pt);
        li(i64::from(pt.x));
        li(i64::from(pt.y));
        l(point.x);
        l(point.y);
    }
    for i in 0..31 {
        lcolour(colour_from_sys(i));
    }
}

fn run_platform() {
    let platform = Win32Platform::new(Box::new(|_: &FontParameters<'_>| Box::new(OracleFont { height: 1, character_set: CharacterSet::Ansi })));
    lcolour(platform.chrome());
    lcolour(platform.chrome_highlight());
    ltext(&platform.default_font());
    li(i64::from(platform.default_font_size()));
    li(i64::from(platform.double_click_time()));
}

fn run_menu(s: &mut Reader<'_>) {
    let owner = Win32Window::new(s.window());
    let menu = Menu::default();
    lb(!menu.get_id().is_null());
    for _ in 0..s.int() {
        menu.create_pop_up();
        let hmenu = menu.get_id();
        li(i64::from(unsafe { IsMenu(hmenu) }));
        for item in 0..s.int() {
            unsafe { AppendMenuA(hmenu, MF_STRING, 100 + item as usize, c"item".as_ptr().cast()) };
        }
        li(i64::from(unsafe { GetMenuItemCount(hmenu) }));
        let pt = s.pt();
        if s.b() {
            menu.show(pt, &owner);
            lb(!menu.get_id().is_null());
            li(i64::from(unsafe { IsMenu(hmenu) }));
        }
    }
    menu.destroy();
    lb(!menu.get_id().is_null());
}

// The windows that own the ones under test, the same for both sides. What they are told
// is logged apart, since the sides have a log each.

thread_local! {
    /// The kinds of the steps that the port has run, to tell where a difference is.
    static STEP_KINDS: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
    static OWNER_LOG: RefCell<Vec<i64>> = const { RefCell::new(Vec::new()) };
}

const MENU_TIMER: usize = 77;

unsafe extern "system" fn owner_wnd_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let log = |values: &[i64]| OWNER_LOG.with_borrow_mut(|log| log.extend_from_slice(values));
    match message {
        WM_COMMAND | WM_ACTIVATE | WM_KILLFOCUS | WM_SETFOCUS | WM_CAPTURECHANGED | WM_DRAWITEM | WM_MEASUREITEM => log(&[i64::from(message), wparam as i64, i64::from(lparam != 0)]),
        WM_INITMENUPOPUP => {
            // The menu appears after this. End it when it waits for the user.
            log(&[i64::from(message), i64::from(unsafe { GetMenuItemCount(ptr::with_exposed_provenance_mut(wparam)) })]);
            unsafe { SetTimer(hwnd, MENU_TIMER, 10, None) };
        }
        WM_TIMER if wparam == MENU_TIMER => {
            unsafe {
                KillTimer(hwnd, MENU_TIMER);
                let menu = FindWindowW(ptr::with_exposed_provenance(0x8000), ptr::null());
                let rc = window_rect(menu);
                log(&[i64::from(message), i64::from(!menu.is_null()), i64::from(rc.left), i64::from(rc.top), i64::from(rc.right), i64::from(rc.bottom)]);
                EndMenu();
            }
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

struct Owner(HWND);

impl Owner {
    /// A visible window, or a popup when `style` says so.
    fn new(style: u32, rc: RECT) -> Self {
        let class_name = windows_sys::core::w!("NoteXPlatWinOracleOwner");
        let instance = unsafe { GetModuleHandleW(ptr::null()) };
        let class = WNDCLASSW { lpfnWndProc: Some(owner_wnd_proc), hInstance: instance, lpszClassName: class_name, ..Default::default() };
        let hwnd = unsafe {
            RegisterClassW(&class);
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class_name,
                windows_sys::core::w!(""),
                style,
                rc.left,
                rc.top,
                rc.right - rc.left,
                rc.bottom - rc.top,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                ptr::null(),
            )
        };
        assert!(!hwnd.is_null(), "create the owner: {}", std::io::Error::last_os_error());
        unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        Self(hwnd)
    }

    fn id(&self) -> i64 {
        self.0.expose_provenance() as i64
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.0) };
    }
}

const OWNER_PLACE: RECT = RECT { left: 120, top: 90, right: 760, bottom: 520 };

fn owner() -> Owner {
    Owner::new(WS_OVERLAPPEDWINDOW, OWNER_PLACE)
}

/// Handle what is waiting, so that a run starts with an empty queue.
fn empty_queue() {
    let mut msg = MSG::default();
    unsafe {
        while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&msg);
        }
    }
}

struct Platforms;

impl Platforms {
    /// Start both platforms. They are finished when this is dropped.
    fn start() -> Self {
        let instance = unsafe { GetModuleHandleW(ptr::null()) };
        assert!(platform_initialise(instance), "register the list box class: {}", std::io::Error::last_os_error());
        unsafe { notex_platwin_oracle_start(instance) };
        unsafe { notex_platwin_oracle_desktop_redraws() };
        Self
    }
}

impl Drop for Platforms {
    fn drop(&mut self) {
        change_screen(|screen| *screen = FakeScreen::default());
        platform_finalise(false);
        unsafe { notex_platwin_oracle_finish() };
    }
}

/// What a run did, and what its owner was told.
type Logs = (Vec<f64>, Vec<i64>);

fn run_original(kind: i32, script: &Script) -> Logs {
    empty_queue();
    OWNER_LOG.take();
    let mut length = 0;
    let log = unsafe {
        let log = notex_platwin_oracle_run(
            kind,
            script.ints.as_ptr(),
            script.ints.len(),
            script.reals.as_ptr(),
            script.reals.len(),
            script.text.as_ptr(),
            script.text.len(),
            &mut length,
        );
        std::slice::from_raw_parts(log, length).to_vec()
    };
    (log, OWNER_LOG.take())
}

fn run_port(kind: i32, script: &Script) -> Logs {
    empty_queue();
    OWNER_LOG.take();
    LOG.take();
    STEP_KINDS.take();
    change_screen(|screen| *screen = FakeScreen::default());
    D2D.set(D2DAnswers { load: false, create: true, bind: true, end: true });
    let mut s = Reader::new(script);
    match kind {
        1 => run_list(&mut s),
        2 => run_window(&mut s),
        3 => run_dpi(&mut s),
        4 => run_cursor(&mut s),
        5 => run_bit_map(&mut s),
        6 => run_helpers(&mut s),
        7 => run_platform(),
        8 => run_menu(&mut s),
        _ => unreachable!(),
    }
    (LOG.take(), OWNER_LOG.take())
}

fn assert_same(name: &str, original: Logs, port: Logs) -> usize {
    let same = |a: f64, b: f64| a.to_bits() == b.to_bits();
    if let Some(i) = (0..original.0.len().max(port.0.len())).find(|&i| match (original.0.get(i), port.0.get(i)) {
        (Some(&a), Some(&b)) => !same(a, b),
        _ => true,
    }) {
        let around = i.saturating_sub(30);
        let part = |log: &[f64]| log.get(around..(i + 12).min(log.len())).map(<[f64]>::to_vec);
        let step = original.0.iter().take(i).filter(|&&value| value == 800.0 || value == 801.0).count();
        let kinds = STEP_KINDS.take();
        panic!(
            "{name}: the logs differ at {i} (step {step} of {kinds:?}, lengths {} and {})\noriginal {:?}\nport     {:?}",
            original.0.len(),
            port.0.len(),
            part(&original.0),
            part(&port.0)
        );
    }
    assert_eq!(original.1, port.1, "{name}: the owner was told something else");
    original.0.len()
}

/// Run a script with a new owner for each side, at the same place.
fn compare_with_owner(name: &str, kind: i32, style: u32, script: impl Fn(&mut Script, i64)) -> usize {
    let run = |run: fn(i32, &Script) -> Logs| {
        let owner = Owner::new(style, OWNER_PLACE);
        let mut s = Script::default();
        script(&mut s, owner.id());
        run(kind, &s)
    };
    let original = run(run_original);
    assert_same(name, original, run(run_port))
}

// The scripts.

const SEEDS: u64 = 400;

const CHARACTER_SETS: [i64; 24] =
    [0, 1, 186, 136, 238, 134, 161, 129, 77, 255, 204, 866, 1251, 128, 2, 162, 130, 177, 178, 163, 222, 1000, 12345, -1];

fn list_text(rng: &mut Rng) -> Vec<u8> {
    let mut list = Vec::new();
    let words = match rng.below(10) {
        0 => 0,
        1 => 1,
        2..=6 => rng.below(12) + 1,
        _ => rng.below(80) + 1,
    };
    for word in 0..words {
        if word > 0 {
            list.push(b' ');
        }
        let longest = if rng.chance(10) { 40 } else { 12 };
        for _ in 0..rng.below(longest) {
            // Anything but a NUL: words need not be ASCII or valid in their code page.
            let ch = if rng.chance(90) { rng.range(33, 126) } else { rng.range(1, 255) };
            list.push(ch as u8);
        }
        if rng.chance(40) {
            list.extend_from_slice(format!("?{}", rng.below(6)).as_bytes());
        } else if rng.chance(5) {
            // Not a number, but still taken for one.
            list.extend_from_slice(b"?-\xe97x");
        }
    }
    list
}

const XPM: &[u8] = b"/* XPM */\nstatic char *x[] = {\n/* */\n\"6 5 3 1\",\n\"  c None\",\n\". c #FF0000\",\n\"+ c #00FF80\",\n\"......\",\n\".+  +.\",\n\".++++.\",\n\".+  +.\",\n\"......\"};\n";

fn push_image(s: &mut Script, rng: &mut Rng) {
    let image_type = if rng.chance(10) { -1 } else { rng.below(6) as i64 };
    if rng.chance(30) {
        s.i(9).i(image_type).t(XPM);
    } else {
        let (width, height) = (rng.range(1, 24), rng.range(1, 24));
        let pixels: Vec<u8> = (0..width * height * 4).map(|_| rng.next() as u8).collect();
        s.i(10).i(image_type).i(width).i(height).t(&pixels);
    }
}

fn push_colours(s: &mut Script, rng: &mut Rng) {
    for _ in 0..4 {
        let set = rng.chance(50);
        s.i(i64::from(set));
        if set {
            s.i(rng.colour());
        }
    }
}

fn push_create(s: &mut Script, rng: &mut Rng) {
    let technology = if rng.chance(50) { 0 } else { rng.range(1, 4) };
    s.i(0).i(rng.range(0, 3000)).r(rng.real(-40.0, 500.0)).r(rng.real(-40.0, 400.0)).i(rng.range(1, 40)).i(i64::from(rng.chance(60))).i(technology);
}

fn push_rect(s: &mut Script, rng: &mut Rng) {
    let (left, top) = (rng.real(-300.0, 900.0), rng.real(-300.0, 700.0));
    s.rect(PRectangle::new(left, top, left + rng.real(0.0, 500.0), top + rng.real(0.0, 400.0)));
}

/// Two or three monitors, not all starting at the origin, with room taken by task bars.
fn push_screen(s: &mut Script, rng: &mut Rng) {
    s.i(1).i(rng.range(-500, 2500)).i(rng.range(-500, 1500));
    if rng.chance(70) {
        let monitors = rng.range(1, 3);
        s.i(monitors);
        let mut left = rng.range(-1000, 0);
        for _ in 0..monitors {
            let top = rng.range(-300, 300);
            let (width, height) = (rng.range(300, 1600), rng.range(200, 1000));
            s.i(left).i(top).i(left + width).i(top + height);
            s.i(left + rng.range(0, 60)).i(top + rng.range(0, 60)).i(left + width - rng.range(0, 60)).i(top + height - rng.range(0, 60));
            left += width;
        }
    } else {
        s.i(0);
    }
    s.i(0);
}

fn push_dpi(s: &mut Script, rng: &mut Rng) {
    let dpi = [0, 96, 120, 144, 192, 240][rng.below(6)];
    let scale = [0, -1, 100, 125, 150, 200, 225, 300][rng.below(8)];
    let missing = if rng.chance(70) { 0 } else { rng.below(64) as i64 };
    s.i(30).i(dpi).i(scale).i(missing);
}

fn push_message(s: &mut Script, rng: &mut Rng) {
    let point = point_lparam(rng.range(-10, 260) as i32, rng.range(-10, 220) as i32) as i64;
    match rng.below(9) {
        // The mouse on the system list box
        0..=2 => s.i(22).i(1).i(i64::from(WM_LBUTTONDOWN)).i(1).i(point),
        3 => {
            let message = [WM_LBUTTONUP, WM_LBUTTONDBLCLK, WM_MBUTTONDOWN, WM_ERASEBKGND, WM_MOUSEACTIVATE, WM_MOUSEMOVE][rng.below(6)];
            s.i(22).i(1).i(i64::from(message)).i(0).i(point)
        }
        // The wheel, on the list box and on the window around it
        4 | 5 => {
            // Only whole steps for the list box: the system adds up the rest for all windows
            // together, so it would go from one side to the other.
            let inner = rng.chance(20);
            let delta = if inner { [120, -120, 360, -600, 240][rng.below(5)] } else { [120, -120, 30, -30, 50, 360, -600, 240, -75][rng.below(9)] };
            s.i(22).i(i64::from(inner)).i(i64::from(WM_MOUSEWHEEL)).i(i64::from((delta as u16 as u32) << 16)).i(0)
        }
        // Keys
        6 => {
            let key = [VK_DOWN, VK_UP, VK_HOME, VK_END, VK_NEXT, VK_PRIOR, VK_RETURN][rng.below(7)];
            s.i(22).i(1).i(i64::from(WM_KEYDOWN)).i(i64::from(key)).i(1)
        }
        7 => {
            let message = [WM_ERASEBKGND, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_LBUTTONUP, WM_CANCELMODE, WM_PAINT][rng.below(6)];
            s.i(22).i(0).i(i64::from(message)).i(0).i(point)
        }
        _ => s.i(22).i(0).i(i64::from(WM_COMMAND)).i(rng.range(0, 0x20005)).i(rng.range(0, 1)),
    };
}

fn push_hit_test(s: &mut Script, rng: &mut Rng) {
    let points = rng.range(1, 12);
    s.i(23).i(points);
    for _ in 0..points {
        s.i(rng.range(0, 3));
        for _ in 0..2 {
            let offset = if rng.chance(80) { rng.range(-14, 14) } else { rng.range(-200, 200) };
            s.i(offset);
        }
    }
}

fn push_resize(s: &mut Script, rng: &mut Rng) {
    // Any hit code; the hit test gives only some of them.
    let hit = if rng.chance(90) { rng.range(10, 17) } else { rng.range(-2, 20) };
    let moves = rng.range(0, 6);
    let start = (rng.range(0, 600), rng.range(0, 500));
    s.i(24).i(0).i(hit).i(start.0).i(start.1).i(moves).i(i64::from(rng.chance(50)));
    for _ in 0..moves {
        let far = if rng.chance(70) { 80 } else { 900 };
        s.i(rng.range(-far, far)).i(rng.range(-far, far));
    }
    // Mostly the button is released at the end.
    s.i(i64::from(rng.chance(90)));
}

fn push_draw_item(s: &mut Script, rng: &mut Rng) {
    let (width, height) = (rng.range(20, 300), rng.range(4, 50));
    let item = if rng.chance(10) { -1 } else { rng.range(0, 14) };
    let action = if rng.chance(90) { rng.range(1, 2) } else { rng.range(0, 4) };
    let state = [0, 1, 1, 0x10, 0x11][rng.below(5)];
    let (left, top) = (rng.range(0, 8), rng.range(0, 8));
    s.i(26).i(width).i(height).i(item).i(action).i(state).i(left).i(top).i(left + rng.range(0, width)).i(top + rng.range(0, height));
}

fn push_step(s: &mut Script, rng: &mut Rng) {
    match rng.below(100) {
        0..=3 => push_create(s, rng),
        4..=8 => {
            let kind = if rng.chance(85) { 2 } else { rng.range(0, 1) };
            s.i(1).i(kind).i(rng.range(6, 30)).i(CHARACTER_SETS[rng.below(CHARACTER_SETS.len())]);
        }
        9 | 10 => {
            s.i(2).i(rng.range(1, 24));
        }
        11..=13 => {
            s.i(3).i(rng.range(1, 15));
        }
        14..=16 => {
            s.i(4);
        }
        17 => {
            s.i(5);
        }
        18 => {
            s.i(6);
        }
        19..=27 => {
            s.i(7).i(rng.range(-1, 40));
        }
        28 | 29 => {
            s.i(8).i(rng.range(-2, 40));
        }
        30..=33 => push_image(s, rng),
        34 => {
            s.i(11);
        }
        35..=41 => {
            let list = list_text(rng);
            s.i(12).i(i64::from(b' ')).i(i64::from(b'?')).t(&list);
        }
        42..=44 => {
            s.i(13);
            push_colours(s, rng);
            s.i(rng.range(0, 3));
        }
        45..=47 => {
            s.i(14);
            push_rect(s, rng);
        }
        48 | 49 => {
            s.i(15);
            push_rect(s, rng);
        }
        50..=53 => {
            s.i(16).i(i64::from(rng.chance(80)));
        }
        54 => {
            s.i(17);
        }
        55 => {
            s.i(18);
            push_rect(s, rng);
        }
        56 => {
            s.i(19).r(rng.real(-1000.0, 2000.0)).r(rng.real(-1000.0, 2000.0));
        }
        57 => {
            s.i(20);
        }
        58..=62 => {
            s.i(21).i(i64::from(rng.chance(90))).i(rng.range(0, 8));
        }
        63..=75 => push_message(s, rng),
        76..=78 => push_hit_test(s, rng),
        79..=82 => push_resize(s, rng),
        83..=86 => {
            s.i(25).i(i64::from(rng.chance(50)));
        }
        87..=89 => push_draw_item(s, rng),
        90 => {
            s.i(27);
        }
        91 => {
            s.i(28);
        }
        92 | 93 => {
            s.i(29);
            push_screen(s, rng);
        }
        94 => push_dpi(s, rng),
        95 => {
            s.i(31);
            for chance in [80, 90, 90, 80] {
                s.i(i64::from(rng.chance(chance)));
            }
        }
        96 => {
            s.i(32).i(rng.range(-200, 900)).i(rng.range(-200, 700)).i(rng.range(200, 700)).i(rng.range(100, 500));
        }
        97 => {
            s.i(33);
        }
        _ => {
            s.i(34).r(rng.real(-50.0, 700.0)).r(rng.real(-50.0, 500.0)).i(rng.range(20, 500));
        }
    }
}

#[test]
fn list_boxes_match_original() {
    on_private_desktop(|| {
        let _platforms = Platforms::start();
        let mut compared = 0;
        let mut redraws = 0;
        const STEPS: i64 = 60;
        for seed in 0..SEEDS {
            compared += compare_with_owner(&format!("list box, seed {seed}"), 1, WS_OVERLAPPEDWINDOW, |s, owner| {
                let mut rng = Rng::new(0x1157_0000 + seed);
                s.i(owner).i(STEPS + 5);
                // A list as ScintillaBase opens it, then anything.
                s.i(21).i(1).i(0);
                push_dpi(s, &mut rng);
                push_create(s, &mut rng);
                let list = list_text(&mut rng);
                s.i(12).i(i64::from(b' ')).i(i64::from(b'?')).t(&list);
                s.i(16).i(1);
                for _ in 0..STEPS {
                    push_step(s, &mut rng);
                }
            });
            redraws += unsafe { notex_platwin_oracle_desktop_redraws() };
        }
        println!("{SEEDS} list boxes, {} steps, {compared} values; the original redrew the desktop {redraws} times", SEEDS as i64 * (STEPS + 5));
        assert!(redraws > 0, "the original no longer redraws the desktop: reconsider the difference in list_box.rs");
    });
}

/// Every edge and corner of a list above and below the caret, and limits of its size.
#[test]
fn list_box_frames_match_original() {
    on_private_desktop(|| {
        let _platforms = Platforms::start();
        for options in [0, 1] {
            for (caret, dpi) in [(0.0, 0), (1000.0, 0), (0.0, 192), (1000.0, 192)] {
                for items in [0, 3, 40] {
                    let name = format!("options {options} caret {caret} dpi {dpi} items {items}");
                    compare_with_owner(&name, 1, WS_OVERLAPPEDWINDOW, |s, owner| {
                        let heights = [20, 27, 30, 33, 36, 41, 60, 200];
                        s.i(owner).i(8 + 9 * heights.len() as i64 + 8 * 3);
                        s.i(30).i(dpi).i(0).i(0);
                        s.i(13).i(0).i(0).i(0).i(0).i(options);
                        s.i(0).i(5).r(10.0).r(caret).i(16).i(1).i(0);
                        s.i(1).i(2).i(13).i(0);
                        s.i(12).i(i64::from(b' ')).i(i64::from(b'?')).t(vec!["word?1"; items].join(" ").as_bytes());
                        s.i(33);
                        s.i(27);
                        s.i(16).i(1);
                        for height in heights {
                            s.i(15).rect(PRectangle::new(300.0, 300.0, 520.0, 300.0 + f64::from(height)));
                            // Down the middle and down the right edge, in windows of even and odd heights
                            s.i(23).i(2 * 106);
                            for y in -2..=103 {
                                s.i(0).i(110).i(y).i(0).i(218).i(y);
                            }
                            for corner in 0..4 {
                                s.i(23).i(25 * 25);
                                for x in -12..=12 {
                                    for y in -12..=12 {
                                        s.i(corner).i(x).i(y);
                                    }
                                }
                            }
                            s.i(22).i(0).i(i64::from(WM_NCHITTEST)).i(0).i(point_lparam(410, 301) as i64);
                            s.i(22).i(0).i(i64::from(WM_NCHITTEST)).i(0).i(point_lparam(410, 310) as i64);
                            s.i(4);
                        }
                        for hit in 10..=17 {
                            s.i(15).rect(PRectangle::new(300.0, 300.0, 500.0, 400.0));
                            s.i(24).i(0).i(hit).i(350).i(350).i(7).i(1);
                            for (x, y) in [(5, 7), (-30, -20), (60, 90), (2000, 2000), (-2000, -2000), (1, 0), (0, 0)] {
                                s.i(x).i(y);
                            }
                            s.i(1);
                            s.i(22).i(0).i(i64::from(WM_MOUSEMOVE)).i(0).i(0);
                        }
                    });
                }
            }
        }
    });
}

/// Painting by the system of everything that a list shows, with each technology.
#[test]
fn list_box_painting_matches_original() {
    on_private_desktop(|| {
        let _platforms = Platforms::start();
        let mut drawn = 0;
        for technology in 0..5 {
            for scale in [0, 100, 150, 200, 300] {
                for d2d in [[1, 1, 1, 1], [0, 1, 1, 1], [1, 0, 1, 1], [1, 1, 0, 1], [1, 1, 1, 0]] {
                    let name = format!("technology {technology} scale {scale} d2d {d2d:?}");
                    drawn += compare_with_owner(&name, 1, WS_OVERLAPPEDWINDOW, |s, owner| {
                        s.i(owner).i(22);
                        s.i(31).i(d2d[0]).i(d2d[1]).i(d2d[2]).i(d2d[3]);
                        s.i(30).i(0).i(scale).i(0);
                        s.i(0).i(5).r(10.0).r(20.0).i(17).i(1).i(technology);
                        s.i(1).i(2).i(13).i(0);
                        s.i(9).i(1).t(XPM);
                        s.i(10).i(2).i(9).i(21).t(&[0x40; 9 * 21 * 4]);
                        s.i(12).i(i64::from(b' ')).i(i64::from(b'?')).t(b"alpha?1 beta?2 gamma?3 delta epsilon?1?2 zeta eta theta");
                        s.i(3).i(5);
                        s.i(33);
                        s.i(16).i(1);
                        s.i(25).i(1);
                        s.i(7).i(1);
                        s.i(25).i(0);
                        s.i(13).i(1).i(0x123456).i(1).i(0x7f65_4321).i(1).i(0xaabbcc).i(1).i(0x10ff_00ff).i(0);
                        s.i(7).i(6);
                        s.i(25).i(0);
                        s.i(22).i(1).i(i64::from(WM_LBUTTONDOWN)).i(1).i(point_lparam(30, 30) as i64);
                        s.i(25).i(0);
                        s.i(26).i(120).i(40).i(1).i(2).i(1).i(3).i(4).i(110).i(25);
                        s.i(26).i(120).i(40).i(0).i(1).i(0).i(0).i(0).i(120).i(21);
                        // Another font forgets the bitmap.
                        s.i(1).i(2).i(20).i(129);
                        s.i(25).i(1);
                    });
                }
            }
        }
        println!("{drawn} values");
    });
}

/// The delegate changes the list from each kind of notification.
#[test]
fn list_box_delegates_match_original() {
    on_private_desktop(|| {
        let _platforms = Platforms::start();
        for action in 0..=8 {
            for source in 0..5 {
                compare_with_owner(&format!("action {action} from {source}"), 1, WS_OVERLAPPEDWINDOW, |s, owner| {
                    s.i(owner).i(13);
                    s.i(0).i(5).r(10.0).r(20.0).i(17).i(1).i(0);
                    s.i(12).i(i64::from(b' ')).i(i64::from(b'?')).t(b"alpha?1 beta?2 gamma?3 delta epsilon?1?2 zeta eta theta");
                    s.i(33);
                    s.i(16).i(1);
                    s.i(21).i(1).i(action);
                    match source {
                        0 => s.i(7).i(3),
                        1 => s.i(7).i(-1),
                        2 => s.i(22).i(1).i(i64::from(WM_LBUTTONDOWN)).i(1).i(point_lparam(30, 30) as i64),
                        3 => s.i(22).i(1).i(i64::from(WM_LBUTTONDBLCLK)).i(1).i(point_lparam(30, 30) as i64),
                        // Below the last item
                        _ => s.i(22).i(1).i(i64::from(WM_LBUTTONDOWN)).i(1).i(point_lparam(30, 400) as i64),
                    };
                    for _ in 0..2 {
                        s.i(7).i(1);
                        s.i(22).i(1).i(i64::from(WM_LBUTTONDOWN)).i(1).i(point_lparam(30, 50) as i64);
                        s.i(25).i(1);
                    }
                    s.i(20);
                });
            }
        }
    });
}

/// Texts, types and separators that need care.
#[test]
fn list_box_items_match_original() {
    on_private_desktop(|| {
        let _platforms = Platforms::start();
        let lists: [(&[u8], u8, u8); 14] = [
            (b"", b' ', b'?'),
            (b" ", b' ', b'?'),
            (b"  a  ", b' ', b'?'),
            (b"?", b' ', b'?'),
            (b"?1 ?2 ?", b' ', b'?'),
            (b"a?1?2?3 b", b' ', b'?'),
            (b"a?", b' ', b'?'),
            (b"a?12x b?-5 c? 7", b' ', b'?'),
            (b"a,b;1,c;2", b',', b';'),
            (b"same same", b's', b's'),
            (b"x\xff1\xffy\xfe2", 0xff, 0xfe),
            (b"one\ntwo\n\nthree", b'\n', 0),
            ("가나?3 다라?4".as_bytes(), b' ', b'?'),
            (b"a?000000012 b?214748364", b' ', b'?'),
        ];
        for (i, &(list, separator, typesep)) in lists.iter().enumerate() {
            compare_with_owner(&format!("list {i}"), 1, WS_OVERLAPPEDWINDOW, |s, owner| {
                s.i(owner).i(22);
                for image in [-1, 0, 1, 12] {
                    s.i(10).i(image).i(image + 3).i(4).t(&vec![image as u8; (image as usize).wrapping_add(3) * 16]);
                }
                // Without a window, then with one
                for window in [false, true] {
                    if window {
                        s.i(0).i(5).r(10.0).r(20.0).i(17).i(0).i(0);
                    } else {
                        s.i(5);
                    }
                    s.i(12).i(i64::from(separator)).i(i64::from(typesep)).t(list);
                    for item in -1..=3 {
                        s.i(8).i(item);
                    }
                    s.i(4);
                }
                s.i(26).i(90).i(30).i(0).i(1).i(0).i(0).i(0).i(80).i(20);
                s.i(26).i(90).i(30).i(1).i(1).i(1).i(0).i(0).i(80).i(20);
            });
        }
    });
}

#[test]
fn windows_match_original() {
    on_private_desktop(|| {
        let _platforms = Platforms::start();
        let mut compared = 0;
        const STEPS: i64 = 60;
        for seed in 0..SEEDS {
            let style = if seed % 4 == 0 { WS_OVERLAPPEDWINDOW } else { WS_POPUP | WS_THICKFRAME };
            let other = owner();
            compared += compare_with_owner(&format!("window, seed {seed}"), 2, style, |s, window| {
                let mut rng = Rng::new(0x2257_0000 + seed);
                s.i(window).i(other.id()).i(STEPS);
                for _ in 0..STEPS {
                    let kind = if rng.chance(45) { 1 } else { rng.below(8) as i64 };
                    s.i(kind);
                    match kind {
                        0 | 1 | 4 => push_rect(s, &mut rng),
                        2 => {
                            s.r(rng.real(-2000.0, 4000.0)).r(rng.real(-1000.0, 3000.0));
                        }
                        3 => {
                            s.i(i64::from(rng.chance(70)));
                        }
                        6 => {
                            s.i(rng.below(9) as i64);
                        }
                        7 => push_screen(s, &mut rng),
                        _ => {}
                    }
                }
            });
        }
        println!("{SEEDS} windows, {} steps, {compared} values", SEEDS as i64 * STEPS);
    });
}

/// Each real monitor setting of a thread, each function missing, and answers made up.
#[test]
fn dpi_matches_original() {
    on_private_desktop(|| {
        let platforms = Platforms::start();
        // unaware, system, per monitor, per monitor v2, GDI scaled
        for context in [-1isize, -2, -3, -4, -5] {
            let previous = unsafe { set_thread_dpi_awareness_context(ptr::without_provenance_mut(context as usize)) };
            assert!(!previous.is_null(), "DPI awareness {context}");
            for missing in 0..64 {
                for (dpi, scale) in [(0, 0), (120, 125), (192, -1)] {
                    let owner = owner();
                    let mut s = Script::default();
                    s.i(owner.id()).i(dpi).i(scale).i(missing);
                    let indices = [SM_CXVSCROLL, SM_CYMINTRACK, SM_CXCURSOR, SM_CYCURSOR, SM_CXSIZEFRAME, SM_CXPADDEDBORDER, SM_CYCAPTION];
                    let dpis = [96, 100, 120, 144, 192, 288];
                    s.i((indices.len() * dpis.len()) as i64);
                    for index in indices {
                        for dpi in dpis {
                            s.i(i64::from(index)).i(dpi);
                        }
                    }
                    let styles = [WS_THICKFRAME, WS_BORDER, WS_POPUP | WS_THICKFRAME, WS_OVERLAPPEDWINDOW];
                    s.i((styles.len() * dpis.len()) as i64);
                    for style in styles {
                        for dpi in dpis {
                            s.i(-5).i(7).i(300).i(200).i(i64::from(style)).i(dpi);
                        }
                    }
                    let original = run_original(3, &s);
                    assert_same(&format!("context {context} missing {missing} dpi {dpi} scale {scale}"), original, run_port(3, &s));
                    if missing == 0 && dpi == 0 {
                        // A list box in this context with nothing made up.
                        compare_with_owner(&format!("list box in context {context}"), 1, WS_OVERLAPPEDWINDOW, |s, owner| {
                            s.i(owner).i(10);
                            s.i(30).i(0).i(0).i(0);
                            s.i(0).i(5).r(10.0).r(20.0).i(17).i(1).i(1);
                            s.i(1).i(2).i(13).i(0);
                            s.i(12).i(i64::from(b' ')).i(i64::from(b'?')).t(b"alpha?1 beta?2 gamma?3 delta epsilon?1?2 zeta eta theta");
                            s.i(3).i(4);
                            s.i(34).r(30.0).r(40.0).i(260);
                            s.i(16).i(1);
                            s.i(25).i(1);
                            s.i(27);
                            s.i(5);
                        });
                    }
                }
            }
            unsafe { set_thread_dpi_awareness_context(previous) };
        }
        drop(platforms);
    });
}

#[test]
fn cursors_match_original() {
    on_private_desktop(|| {
        let _platforms = Platforms::start();
        let mut cursors = 0;
        // As the user has it, then every size and colour.
        let settings = |s: &mut Script, size: Option<i64>, kind: Option<i64>, colour: Option<i64>| {
            s.i(0).i(0).i(1);
            for value in [size, kind, colour] {
                s.i(i64::from(value.is_some()));
                if let Some(value) = value {
                    s.i(value);
                }
            }
        };
        for dpi in [96, 120, 144, 192, 288] {
            let mut s = Script::default();
            s.i(0).i(0).i(0).i(dpi);
            assert_same(&format!("cursor at {dpi}"), run_original(4, &s), run_port(4, &s));
            for size in [None, Some(0), Some(31), Some(32), Some(33), Some(48), Some(63), Some(64), Some(128), Some(255), Some(256), Some(100_000)] {
                for (kind, colour) in [(None, None), (Some(0), None), (Some(1), None), (Some(4), None), (Some(6), None), (Some(6), Some(0x0040_c020)), (Some(5), Some(7))] {
                    let mut s = Script::default();
                    settings(&mut s, size, kind, colour);
                    s.i(dpi);
                    assert_same(&format!("cursor {size:?} {kind:?} {colour:?} at {dpi}"), run_original(4, &s), run_port(4, &s));
                    cursors += 1;
                }
            }
        }
        println!("{cursors} cursors");
    });
}

#[test]
fn bitmaps_and_helpers_match_original() {
    on_private_desktop(|| {
        let _platforms = Platforms::start();
        for seed in 0..SEEDS {
            let mut rng = Rng::new(0x3357_0000 + seed);
            let mut s = Script::default();
            let steps = rng.range(1, 8);
            s.i(steps);
            for _ in 0..steps {
                // Bitmaps that cannot be made too
                let size = |rng: &mut Rng| if rng.chance(90) { rng.range(1, 200) } else { 0 };
                let width = size(&mut rng);
                let height = size(&mut rng) * if rng.chance(50) { -1 } else { 1 };
                s.i(width).i(height).i(i64::from(rng.chance(30))).i(i64::from(rng.chance(30)));
            }
            assert_same(&format!("bitmaps, seed {seed}"), run_original(5, &s), run_port(5, &s));

            let mut s = Script::default();
            s.i(40);
            for _ in 0..40 {
                let delta = if rng.chance(70) { rng.range(-4, 4) * 30 } else { rng.range(-32768, 32767) };
                let step = rng.chance(20);
                s.i(i64::from((delta as u16 as u32) << 16 | rng.range(0, 0xffff) as u32)).i(i64::from(step));
            }
            s.i(30);
            for _ in 0..30 {
                s.i(CHARACTER_SETS[rng.below(CHARACTER_SETS.len())]).i([0, 932, 65001, 1252][rng.below(4)]);
            }
            s.i(20);
            for _ in 0..20 {
                s.i([65001, 1252, 932, 949, 936, 0, 99999][rng.below(7)]);
                let length = if rng.chance(10) { rng.below(900) } else { rng.below(30) };
                let text: Vec<u8> = if rng.chance(50) {
                    "aé가😀 ".chars().cycle().skip(rng.below(5)).take(length).collect::<String>().into_bytes()
                } else {
                    (0..length).map(|_| rng.next() as u8).collect()
                };
                s.t(&text);
            }
            s.i(20);
            for i in 0..20 {
                let reach = if i == 0 { 1e11 } else { 5000.0 };
                for _ in 0..4 {
                    s.r(rng.fine(-reach, reach));
                }
            }
            assert_same(&format!("helpers, seed {seed}"), run_original(6, &s), run_port(6, &s));
        }
        assert_same("platform", run_original(7, &Script::default()), run_port(7, &Script::default()));
    });
}

/// The place and size of a menu, the commands of its owner and what is left of it. The
/// owner ends the menu after a moment.
#[test]
fn menus_match_original() {
    on_private_desktop(|| {
        let _platforms = Platforms::start();
        let mut shown = 0;
        for (x, y) in [(200.0, 150.0), (0.0, 0.0), (3.75, 10.5), (-300.0, -300.0), (100_000.0, 100_000.0)] {
            let mut owner_logs = Vec::new();
            for run in [run_original, run_port] {
                let owner = owner();
                let mut s = Script::default();
                s.i(owner.id()).i(3);
                s.i(2).r(x).r(y).i(1);
                s.i(0).r(x).r(y).i(0);
                s.i(5).r(x + 10.0).r(y + 10.0).i(1);
                owner_logs.push(run(8, &s));
            }
            let port = owner_logs.pop().unwrap();
            let original = owner_logs.pop().unwrap();
            shown += original.1.iter().filter(|&&value| value == i64::from(WM_TIMER)).count();
            println!("menu at {x}, {y}: {:?}", original.1);
            assert_same(&format!("menu at {x}, {y}"), original, port);
        }
        assert!(shown > 0, "no menu was shown");
    });
}

fn gui_resources() -> (u32, u32) {
    let process = unsafe { GetCurrentProcess() };
    unsafe { (GetGuiResources(process, GR_GDIOBJECTS), GetGuiResources(process, GR_USEROBJECTS)) }
}

/// Bytes in use in all heaps of the process.
fn heap_in_use() -> usize {
    use windows_sys::Win32::System::Memory::{GetProcessHeaps, HeapLock, HeapUnlock, HeapWalk, PROCESS_HEAP_ENTRY};
    const PROCESS_HEAP_ENTRY_BUSY: u16 = 4;
    let mut heaps = [ptr::null_mut(); 64];
    let count = unsafe { GetProcessHeaps(heaps.len() as u32, heaps.as_mut_ptr()) } as usize;
    let mut bytes = 0;
    for &heap in &heaps[..count.min(heaps.len())] {
        let mut entry = PROCESS_HEAP_ENTRY::default();
        unsafe {
            HeapLock(heap);
            while HeapWalk(heap, &mut entry) != 0 {
                if entry.wFlags & PROCESS_HEAP_ENTRY_BUSY != 0 {
                    bytes += entry.cbData as usize;
                }
            }
            HeapUnlock(heap);
        }
    }
    bytes
}

/// Does `round` many times and fails if that leaves GDI or USER objects behind. One run in
/// about thirty counted a single USER object more after all the rounds, from a cause that was
/// not found, so a count that grew is taken again: what every round leaves behind makes it
/// grow each time. Returns the bytes that each round of the last count left in the heaps.
fn assert_no_objects_left(what: &str, round: impl Fn()) -> f64 {
    const ROUNDS: usize = 500;
    let mut counts = Vec::new();
    for _ in 0..3 {
        let (before, heap_before) = (gui_resources(), heap_in_use());
        (0..ROUNDS).for_each(|_| round());
        let (after, heap_after) = (gui_resources(), heap_in_use());
        if before == after {
            return (heap_after as f64 - heap_before as f64) / ROUNDS as f64;
        }
        println!("{what}: GDI and USER objects {before:?} before, {after:?} after {ROUNDS} rounds");
        counts.push((before, after));
    }
    panic!("{what} leaves GDI or USER objects behind: {counts:?}");
}

/// Many rounds of a list that is made, filled, drawn, resized and destroyed leave no GDI
/// or window objects behind, and no memory in the heaps of the process.
#[test]
fn list_boxes_leave_nothing_behind() {
    on_private_desktop(|| {
        let _platforms = Platforms::start();
        let script = |owner: i64| {
            let mut s = Script::default();
            s.i(owner).i(13);
            s.i(21).i(1).i(0);
            s.i(31).i(1).i(1).i(1).i(1);
            s.i(0).i(5).r(10.0).r(20.0).i(17).i(1).i(1);
            s.i(1).i(2).i(13).i(0);
            s.i(1).i(2).i(14).i(0);
            s.i(9).i(1).t(XPM);
            s.i(12).i(i64::from(b' ')).i(i64::from(b'?')).t(b"alpha?1 beta?2 gamma?3 delta epsilon?1?2 zeta eta theta");
            s.i(33);
            s.i(16).i(1);
            s.i(25).i(1);
            s.i(7).i(5);
            s.i(24).i(0).i(17).i(10).i(10).i(2).i(1).i(20).i(20).i(40).i(40).i(1);
            s.i(25).i(1);
            s
        };
        let mut leaked = Vec::new();
        for (what, run) in [("the original's list box", run_original as fn(i32, &Script) -> _), ("the port's list box", run_port)] {
            let owner = owner();
            let s = script(owner.id());
            for _ in 0..20 {
                run(1, &s);
            }
            // What every round leaves shows in every count. A single change of the heaps by
            // something else does not: on a CI machine they shrank once by 25,760 bytes.
            let mut bytes = f64::MAX;
            for _ in 0..3 {
                bytes = assert_no_objects_left(what, || {
                    run(1, &s);
                });
                if bytes.abs() < 8.0 {
                    break;
                }
                println!("{what}: {bytes:.2} bytes in the heaps for each round");
            }
            leaked.push(bytes);
        }
        // The count sees what is really left.
        let before = heap_in_use();
        let kept = std::hint::black_box(vec![1u8; 100_000]);
        assert!(heap_in_use() >= before + kept.len());
        drop(kept);
        println!("{before} bytes are in use");
        println!("bytes left in the heap by each list box: original {:.1}, port {:.1}", leaked[0], leaked[1]);
        assert!(leaked[1].abs() < 8.0, "the port leaks {} bytes", leaked[1]);
        // The cursors and menus.
        let round = || {
            unsafe { DestroyCursor(load_reverse_arrow_cursor(144, None)) };
            let menu = Menu::default();
            menu.create_pop_up();
            menu.create_pop_up();
        };
        (0..20).for_each(|_| round());
        assert_no_objects_left("a cursor and a menu", round);
    });
}
