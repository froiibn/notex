use std::{
    cell::{Cell, RefCell},
    io,
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        CreateSolidBrush, DEFAULT_GUI_FONT, DeleteObject, FrameRect, GetDC, GetStockObject, HBRUSH,
        HDC, InvalidateRect, ReleaseDC,
    },
    UI::{
        Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};
use windows_sys::core::w;

pub const DOCUMENT_MAP: u16 = 44080;

const CLOSE: usize = 1;
const HOST_SUBCLASS: usize = 1;
const VIEW_SUBCLASS: usize = 1;
const DRAG_TIMER: usize = 1;
const DRAG_INTERVAL_MS: u32 = 60;
const FOLD_LIMIT: usize = 256;
const STYLE_MAX: usize = 255;
const MAP_ZOOM: isize = -10;
const COLOR_VIEWPORT: u32 = 0x00_80_ff; // RGB(255, 128, 0)

const SCI_STYLESETFORE: u32 = 2051;
const SCI_STYLESETBACK: u32 = 2052;
const SCI_STYLESETITALIC: u32 = 2054;
const SCI_STYLESETFONT: u32 = 2056;
const SCI_STYLESETEOLFILLED: u32 = 2057;
const SCI_STYLESETUNDERLINE: u32 = 2059;
const SCI_STYLESETCASE: u32 = 2060;
const SCI_STYLESETSIZEFRACTIONAL: u32 = 2061;
const SCI_STYLEGETSIZEFRACTIONAL: u32 = 2062;
const SCI_STYLESETWEIGHT: u32 = 2063;
const SCI_STYLEGETWEIGHT: u32 = 2064;
const SCI_STYLESETCHARACTERSET: u32 = 2066;
const SCI_STYLESETVISIBLE: u32 = 2074;
const SCI_SETCARETLINEVISIBLE: u32 = 2096;
const SCI_SETHSCROLLBAR: u32 = 2130;
const SCI_SETINDENTATIONGUIDES: u32 = 2132;
const SCI_GETFIRSTVISIBLELINE: u32 = 2152;
const SCI_GETLINECOUNT: u32 = 2154;
const SCI_SETMARGINLEFT: u32 = 2155;
const SCI_SETMARGINRIGHT: u32 = 2157;
const SCI_VISIBLEFROMDOCLINE: u32 = 2220;
const SCI_DOCLINEFROMVISIBLE: u32 = 2221;
const SCI_WRAPCOUNT: u32 = 2235;
const SCI_GETALLLINESVISIBLE: u32 = 2236;
const SCI_FOLDLINE: u32 = 2237;
const SCI_SETMARGINS: u32 = 2252;
const SCI_SETWRAPMODE: u32 = 2268;
const SCI_GETWRAPMODE: u32 = 2269;
const SCI_TEXTHEIGHT: u32 = 2279;
const SCI_SETVSCROLLBAR: u32 = 2280;
const SCI_GETDOCPOINTER: u32 = 2357;
const SCI_SETDOCPOINTER: u32 = 2358;
const SCI_SETMODEVENTMASK: u32 = 2359;
const SCI_LINESONSCREEN: u32 = 2370;
const SCI_SETZOOM: u32 = 2373;
const SCI_SETWRAPVISUALFLAGS: u32 = 2460;
const SCI_GETWRAPVISUALFLAGS: u32 = 2461;
const SCI_SETWRAPVISUALFLAGSLOCATION: u32 = 2462;
const SCI_GETWRAPVISUALFLAGSLOCATION: u32 = 2463;
const SCI_SETWRAPSTARTINDENT: u32 = 2464;
const SCI_GETWRAPSTARTINDENT: u32 = 2465;
const SCI_SETWRAPINDENTMODE: u32 = 2472;
const SCI_GETWRAPINDENTMODE: u32 = 2473;
const SCI_STYLEGETFORE: u32 = 2481;
const SCI_STYLEGETBACK: u32 = 2482;
const SCI_STYLEGETITALIC: u32 = 2484;
const SCI_STYLEGETFONT: u32 = 2486;
const SCI_STYLEGETEOLFILLED: u32 = 2487;
const SCI_STYLEGETUNDERLINE: u32 = 2488;
const SCI_STYLEGETCASE: u32 = 2489;
const SCI_STYLEGETCHARACTERSET: u32 = 2490;
const SCI_STYLEGETVISIBLE: u32 = 2491;
const SCI_SETCARETSTYLE: u32 = 2512;
const SCI_SETFIRSTVISIBLELINE: u32 = 2613;
const SCI_CONTRACTEDFOLDNEXT: u32 = 2618;
const SCI_SETCARETLINEVISIBLEALWAYS: u32 = 2655;
const SCI_GETBIDIRECTIONAL: u32 = 2708;
const SCI_SETBIDIRECTIONAL: u32 = 2709;
const SC_FOLDACTION_CONTRACT: isize = 0;
const SC_FOLDACTION_EXPAND: isize = 1;

pub struct DocumentMap {
    hwnd: HWND,
}

impl DocumentMap {
    pub fn create(parent: HWND, instance: HINSTANCE) -> io::Result<Self> {
        let hwnd = create_child(
            parent,
            instance,
            w!("STATIC"),
            w!(""),
            WS_BORDER | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
        )?;
        if let Err(error) = State::create(hwnd, instance) {
            unsafe { DestroyWindow(hwnd) };
            return Err(error);
        }
        Ok(Self { hwnd })
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn layout(&self, bounds: RECT, visible: bool, dpi: u32) {
        let Some(state) = self.state() else {
            return;
        };
        let width = (bounds.right - bounds.left).max(0);
        let height = (bounds.bottom - bounds.top).max(0);
        let visible = visible && width > 0 && height > 0;
        state.dpi.set(dpi.max(1));
        let previous = state.visible.replace(visible);
        if visible {
            unsafe {
                MoveWindow(self.hwnd, bounds.left, bounds.top, width, height, 1);
                if !previous {
                    ShowWindow(self.hwnd, SW_SHOWNA);
                }
            }
            state.layout_children(self.hwnd);
            state.update_viewport();
        } else if previous {
            state.end_drag(self.hwnd);
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            state.detach();
        }
    }

    pub fn sync(&self, source: HWND) {
        let Some(state) = self.state().filter(|state| state.visible.get()) else {
            return;
        };
        if source.is_null() {
            state.detach();
            return;
        }
        state.sync(source);
    }

    pub fn refresh_styles(&self) {
        let Some(state) = self.state().filter(|state| state.visible.get()) else {
            return;
        };
        let source = state.source.get();
        if !source.is_null() {
            copy_styles(source, state.map);
            state.update_viewport();
        }
    }

    fn state(&self) -> Option<&State> {
        let pointer = unsafe { GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) } as *const State;
        // The owning child window drops this state in WM_NCDESTROY.
        unsafe { pointer.as_ref() }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Viewport {
    top: i32,
    bottom: i32,
}

struct State {
    map: HWND,
    title: HWND,
    close: HWND,
    source: Cell<HWND>,
    document: Cell<isize>,
    visible: Cell<bool>,
    dpi: Cell<u32>,
    header: Cell<i32>,
    syncing: Cell<bool>,
    wrap: Cell<WrapSettings>,
    folded: RefCell<Vec<usize>>,
    viewport: Cell<Viewport>,
    drag_offset: Cell<Option<i32>>,
    drag_y: Cell<i32>,
    brush: HBRUSH,
}

impl State {
    fn create(host: HWND, instance: HINSTANCE) -> io::Result<()> {
        let title = create_child(
            host,
            instance,
            w!("STATIC"),
            w!("Document Map"),
            WS_VISIBLE,
            0,
        )?;
        let close = create_child(
            host,
            instance,
            w!("BUTTON"),
            w!("Close Document Map"),
            WS_VISIBLE | WS_TABSTOP | BS_ICON as u32,
            CLOSE,
        )?;
        crate::svg_icons::close_button(close);
        // A Scintilla document's read-only flag affects all its views. Disable
        // this window instead, and route mouse gestures through its parent.
        let map = create_child(
            host,
            instance,
            w!("Scintilla"),
            w!(""),
            WS_VISIBLE | WS_DISABLED,
            0,
        )?;
        let font = unsafe { GetStockObject(DEFAULT_GUI_FONT) } as usize;
        for child in [title, close] {
            send(child, WM_SETFONT, font, 0);
        }
        configure_view(map);
        let state = Box::new(Self {
            map,
            title,
            close,
            source: Cell::new(null_mut()),
            document: Cell::new(0),
            visible: Cell::new(false),
            dpi: Cell::new(96),
            header: Cell::new(0),
            syncing: Cell::new(false),
            wrap: Cell::new(WrapSettings::default()),
            folded: RefCell::new(Vec::new()),
            viewport: Cell::new(Viewport::default()),
            drag_offset: Cell::new(None),
            drag_y: Cell::new(0),
            brush: unsafe { CreateSolidBrush(COLOR_VIEWPORT) },
        });
        let pointer = &raw const *state as usize;
        if unsafe { SetWindowSubclass(map, Some(view_proc), VIEW_SUBCLASS, pointer) } == 0 {
            return Err(io::Error::other(
                "Could not initialize the document map view.",
            ));
        }
        if unsafe { SetWindowSubclass(host, Some(host_proc), HOST_SUBCLASS, pointer) } == 0 {
            unsafe { RemoveWindowSubclass(map, Some(view_proc), VIEW_SUBCLASS) };
            return Err(io::Error::other(
                "Could not initialize the document map panel.",
            ));
        }
        let pointer = Box::into_raw(state);
        unsafe { SetWindowLongPtrW(host, GWLP_USERDATA, pointer as _) };
        Ok(())
    }

    fn layout_children(&self, host: HWND) {
        let size = client_rect(host);
        let width = size.right.max(0);
        let height = size.bottom.max(0);
        let header = scale(25, self.dpi.get()).min(height);
        self.header.set(header);
        let padding = scale(3, self.dpi.get()).min(header / 2);
        let button = scale(20, self.dpi.get()).min(width);
        unsafe {
            MoveWindow(
                self.title,
                padding * 2,
                padding + 1,
                (width - button - padding * 3).max(0),
                (header - padding).max(0),
                1,
            );
            MoveWindow(
                self.close,
                (width - button - padding).max(0),
                padding,
                button,
                (header - padding * 2).max(0),
                1,
            );
            MoveWindow(self.map, 0, header, width, height - header, 1);
        }
    }

    fn sync(&self, source: HWND) {
        if self.syncing.replace(true) {
            return;
        }
        let _guard = SyncGuard(&self.syncing);
        let document = send(source, SCI_GETDOCPOINTER, 0, 0);
        if document == 0 {
            self.detach();
            return;
        }
        let changed_document = self.document.replace(document) != document;
        let changed_source = self.source.replace(source) != source;
        if changed_document {
            send(self.map, SCI_SETDOCPOINTER, 0, document);
            self.folded.borrow_mut().clear();
        }
        if changed_document || changed_source {
            copy_styles(source, self.map);
        }
        crate::text_direction::apply(self.map, crate::text_direction::is_rtl(source));
        let wrap = WrapSettings::read(source);
        if self.wrap.replace(wrap) != wrap {
            wrap.apply(self.map);
        }
        self.sync_folds(source);
        self.update_viewport();
    }

    fn detach(&self) {
        self.source.set(null_mut());
        if self.document.replace(0) != 0 {
            send(self.map, SCI_SETDOCPOINTER, 0, 0);
            self.folded.borrow_mut().clear();
        }
        self.viewport.set(Viewport::default());
    }

    fn sync_folds(&self, source: HWND) {
        let mut current = self.folded.borrow_mut();
        let wanted = contracted_folds(source);
        if *current == wanted {
            return;
        }
        for &line in current.iter().rev() {
            if wanted.binary_search(&line).is_err() {
                send(self.map, SCI_FOLDLINE, line, SC_FOLDACTION_EXPAND);
            }
        }
        for &line in &wanted {
            if current.binary_search(&line).is_err() {
                send(self.map, SCI_FOLDLINE, line, SC_FOLDACTION_CONTRACT);
            }
        }
        *current = wanted;
    }

    fn update_viewport(&self) {
        let source = self.source.get();
        if source.is_null() || !self.visible.get() {
            return;
        }
        let map = self.map;
        let map_rows = display_rows(map);
        let map_screen = get(map, SCI_LINESONSCREEN, 0).max(1);
        let source_top = get(source, SCI_GETFIRSTVISIBLELINE, 0);
        let source_screen = get(source, SCI_LINESONSCREEN, 0).max(1);
        let top = translate_display(source, map, source_top);
        let end = (translate_display(source, map, source_top.saturating_add(source_screen - 1))
            + 1)
        .max(top + 1);
        let previous = get(map, SCI_GETFIRSTVISIBLELINE, 0);
        let first = if top < previous {
            top
        } else if end > previous.saturating_add(map_screen) {
            end.saturating_sub(map_screen).min(top)
        } else {
            previous
        }
        .min(map_rows.saturating_sub(map_screen));
        if first != previous {
            send(map, SCI_SETFIRSTVISIBLELINE, first, 0);
        }
        let actual = get(map, SCI_GETFIRSTVISIBLELINE, 0);
        let line_height = get(map, SCI_TEXTHEIGHT, 0).max(1);
        let height = client_rect(map).bottom.max(0) as usize;
        let viewport = Viewport {
            top: top
                .saturating_sub(actual)
                .saturating_mul(line_height)
                .min(height) as i32,
            bottom: end
                .saturating_sub(actual)
                .saturating_mul(line_height)
                .min(height) as i32,
        };
        if self.viewport.replace(viewport) != viewport || actual != previous {
            unsafe { InvalidateRect(map, null(), 0) };
        }
    }

    fn begin_drag(&self, host: HWND, y: i32) {
        if y < self.header.get() || self.source.get().is_null() {
            return;
        }
        let y = y - self.header.get();
        let viewport = self.viewport.get();
        let inside = (viewport.top..viewport.bottom).contains(&y);
        let offset = if inside {
            y - viewport.top
        } else {
            (viewport.bottom - viewport.top) / 2
        };
        self.drag_offset.set(Some(offset));
        self.drag_y.set(y);
        unsafe { SetCapture(host) };
        if !inside {
            self.navigate(y, offset);
        }
    }

    fn drag(&self, host: HWND, y: i32) {
        let Some(offset) = self.drag_offset.get() else {
            return;
        };
        let y = y - self.header.get();
        self.drag_y.set(y);
        self.navigate(y, offset);
        let height = client_rect(self.map).bottom;
        unsafe {
            if y < 0 || y >= height {
                SetTimer(host, DRAG_TIMER, DRAG_INTERVAL_MS, None);
            } else {
                KillTimer(host, DRAG_TIMER);
            }
        }
    }

    fn end_drag(&self, host: HWND) {
        self.drag_offset.set(None);
        unsafe {
            KillTimer(host, DRAG_TIMER);
            if GetCapture() == host {
                ReleaseCapture();
            }
        }
    }

    fn navigate(&self, y: i32, offset: i32) {
        let source = self.source.get();
        if source.is_null() {
            return;
        }
        let first = get(self.map, SCI_GETFIRSTVISIBLELINE, 0);
        let line_height = get(self.map, SCI_TEXTHEIGHT, 0).max(1) as isize;
        let delta = (y as isize - offset as isize).div_euclid(line_height);
        let wanted = first.saturating_add_signed(delta);
        let target = translate_display(self.map, source, wanted);
        send(source, SCI_SETFIRSTVISIBLELINE, target, 0);
        self.update_viewport();
    }

    fn draw_frame(&self, dc: HDC) {
        let viewport = self.viewport.get();
        if dc.is_null() || self.brush.is_null() || viewport.top >= viewport.bottom {
            return;
        }
        let mut frame = client_rect(self.map);
        frame.top = viewport.top;
        frame.bottom = viewport.bottom;
        for _ in 0..scale(2, self.dpi.get()).clamp(1, 4) {
            if frame.left >= frame.right || frame.top >= frame.bottom {
                break;
            }
            unsafe { FrameRect(dc, &frame, self.brush) };
            frame.left += 1;
            frame.top += 1;
            frame.right -= 1;
            frame.bottom -= 1;
        }
    }
}

impl Drop for State {
    fn drop(&mut self) {
        if !self.brush.is_null() {
            unsafe { DeleteObject(self.brush) };
        }
    }
}

struct SyncGuard<'a>(&'a Cell<bool>);

impl Drop for SyncGuard<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

fn create_child(
    parent: HWND,
    instance: HINSTANCE,
    class: *const u16,
    title: *const u16,
    style: u32,
    id: usize,
) -> io::Result<HWND> {
    let window = unsafe {
        CreateWindowExW(
            0,
            class,
            title,
            WS_CHILD | style,
            0,
            0,
            0,
            0,
            parent,
            id as HMENU,
            instance,
            null(),
        )
    };
    if window.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(window)
    }
}

fn configure_view(map: HWND) {
    for (message, value) in [
        (SCI_SETHSCROLLBAR, 0),
        (SCI_SETVSCROLLBAR, 0),
        (SCI_SETMARGINS, 0),
        (SCI_SETMODEVENTMASK, 0),
        (SCI_SETCARETSTYLE, 0),
        (SCI_SETCARETLINEVISIBLE, 0),
        (SCI_SETCARETLINEVISIBLEALWAYS, 0),
        (SCI_SETINDENTATIONGUIDES, 0),
        (SCI_SETZOOM, MAP_ZOOM as usize),
    ] {
        send(map, message, value, 0);
    }
    send(map, SCI_SETMARGINLEFT, 0, 2);
    send(map, SCI_SETMARGINRIGHT, 0, 2);
}

fn copy_styles(source: HWND, map: HWND) {
    const PROPERTIES: &[(u32, u32)] = &[
        (SCI_STYLEGETFORE, SCI_STYLESETFORE),
        (SCI_STYLEGETBACK, SCI_STYLESETBACK),
        (SCI_STYLEGETWEIGHT, SCI_STYLESETWEIGHT),
        (SCI_STYLEGETITALIC, SCI_STYLESETITALIC),
        (SCI_STYLEGETUNDERLINE, SCI_STYLESETUNDERLINE),
        (SCI_STYLEGETSIZEFRACTIONAL, SCI_STYLESETSIZEFRACTIONAL),
        (SCI_STYLEGETEOLFILLED, SCI_STYLESETEOLFILLED),
        (SCI_STYLEGETCASE, SCI_STYLESETCASE),
        (SCI_STYLEGETCHARACTERSET, SCI_STYLESETCHARACTERSET),
        (SCI_STYLEGETVISIBLE, SCI_STYLESETVISIBLE),
    ];
    send(map, WM_SETREDRAW, 0, 0);
    let mut font = Vec::new();
    for style in 0..=STYLE_MAX {
        for &(read, write) in PROPERTIES {
            send(map, write, style, send(source, read, style, 0));
        }
        let length = get(source, SCI_STYLEGETFONT, style);
        if length > 0 {
            font.resize(length + 1, 0_u8);
            send(source, SCI_STYLEGETFONT, style, font.as_mut_ptr() as isize);
            send(map, SCI_STYLESETFONT, style, font.as_ptr() as isize);
        }
    }
    send(map, WM_SETREDRAW, 1, 0);
    unsafe { InvalidateRect(map, null(), 0) };
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct WrapSettings {
    mode: usize,
    indent: usize,
    start_indent: usize,
    flags: usize,
    flags_location: usize,
    bidi: usize,
}

impl WrapSettings {
    fn read(source: HWND) -> Self {
        Self {
            mode: get(source, SCI_GETWRAPMODE, 0),
            indent: get(source, SCI_GETWRAPINDENTMODE, 0),
            start_indent: get(source, SCI_GETWRAPSTARTINDENT, 0),
            flags: get(source, SCI_GETWRAPVISUALFLAGS, 0),
            flags_location: get(source, SCI_GETWRAPVISUALFLAGSLOCATION, 0),
            bidi: get(source, SCI_GETBIDIRECTIONAL, 0),
        }
    }

    fn apply(self, map: HWND) {
        for (message, value) in [
            (SCI_SETWRAPMODE, self.mode),
            (SCI_SETWRAPINDENTMODE, self.indent),
            (SCI_SETWRAPSTARTINDENT, self.start_indent),
            (SCI_SETWRAPVISUALFLAGS, self.flags),
            (SCI_SETWRAPVISUALFLAGSLOCATION, self.flags_location),
            (SCI_SETBIDIRECTIONAL, self.bidi),
        ] {
            send(map, message, value, 0);
        }
    }
}

fn contracted_folds(view: HWND) -> Vec<usize> {
    if send(view, SCI_GETALLLINESVISIBLE, 0, 0) != 0 {
        return Vec::new();
    }
    let mut folds = Vec::new();
    let mut next = 0;
    // Bound the work of repeated viewport synchronization for large files.
    while folds.len() < FOLD_LIMIT
        && let Ok(line) = usize::try_from(send(view, SCI_CONTRACTEDFOLDNEXT, next, 0))
        && line >= next
    {
        folds.push(line);
        next = line + 1;
    }
    folds
}

fn display_rows(view: HWND) -> usize {
    let doc_lines = get(view, SCI_GETLINECOUNT, 0).max(1);
    get(view, SCI_VISIBLEFROMDOCLINE, doc_lines).max(1)
}

fn translate_display(from: HWND, to: HWND, display: usize) -> usize {
    let display = display.min(display_rows(from) - 1);
    let doc_line = get(from, SCI_DOCLINEFROMVISIBLE, display);
    let from_first = get(from, SCI_VISIBLEFROMDOCLINE, doc_line);
    let to_first = get(to, SCI_VISIBLEFROMDOCLINE, doc_line);
    let from_wraps = get(from, SCI_WRAPCOUNT, doc_line).max(1);
    let to_wraps = get(to, SCI_WRAPCOUNT, doc_line).max(1);
    let subline = display.saturating_sub(from_first).min(from_wraps - 1);
    let offset = subline.saturating_mul(to_wraps) / from_wraps;
    to_first.saturating_add(offset).min(display_rows(to) - 1)
}

fn client_rect(window: HWND) -> RECT {
    let mut rect = RECT::default();
    unsafe { GetClientRect(window, &mut rect) };
    rect
}

fn scale(value: i32, dpi: u32) -> i32 {
    ((i64::from(value) * i64::from(dpi) + 48) / 96) as i32
}

fn send(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}

fn get(window: HWND, message: u32, wparam: usize) -> usize {
    send(window, message, wparam, 0).max(0) as usize
}

fn mouse_y(lparam: LPARAM) -> i32 {
    ((lparam >> 16) as i16).into()
}

unsafe extern "system" fn host_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    pointer: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            RemoveWindowSubclass(window, Some(host_proc), subclass);
        }
        let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
        drop(unsafe { Box::from_raw(pointer as *mut State) });
        return result;
    }
    let state = unsafe { &*(pointer as *const State) };
    match message {
        WM_SIZE => {
            state.layout_children(window);
            state.update_viewport();
        }
        WM_COMMAND if wparam & 0xffff == CLOSE => {
            unsafe { PostMessageW(GetParent(window), WM_COMMAND, usize::from(DOCUMENT_MAP), 0) };
            return 0;
        }
        WM_LBUTTONDOWN => {
            crate::preferences::extra::preview::hide();
            state.begin_drag(window, mouse_y(lparam));
            return 0;
        }
        WM_MOUSEMOVE if state.drag_offset.get().is_some() => {
            state.drag(window, mouse_y(lparam));
            return 0;
        }
        WM_MOUSEMOVE if crate::preferences::extra::with_current(|s|s.peek_document_map) => {
            let y=mouse_y(lparam)-state.header.get();let first=send(state.map,SCI_GETFIRSTVISIBLELINE,0,0);let height=send(state.map,SCI_TEXTHEIGHT,0,0).max(1);let display=(first+isize::try_from(y.max(0)).unwrap_or(0)/height).max(0);let line=send(state.map,SCI_DOCLINEFROMVISIBLE,display as usize,0).max(0)as usize;
            let mut point=windows_sys::Win32::Foundation::POINT::default();unsafe{GetCursorPos(&raw mut point);}
            crate::preferences::extra::preview::show(unsafe{GetParent(window)},state.source.get(),state.document.get(),line,point);
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TRACKMOUSEEVENT,TrackMouseEvent,TME_LEAVE};let mut event=TRACKMOUSEEVENT{cbSize:std::mem::size_of::<TRACKMOUSEEVENT>()as u32,dwFlags:TME_LEAVE,hwndTrack:window,dwHoverTime:0};unsafe{TrackMouseEvent(&raw mut event);}return 0;
        }
        windows_sys::Win32::UI::Controls::WM_MOUSELEAVE=>{crate::preferences::extra::preview::hide();}
        WM_LBUTTONUP | WM_CANCELMODE | WM_CAPTURECHANGED => {
            state.end_drag(window);
            return 0;
        }
        WM_TIMER if wparam == DRAG_TIMER => {
            if let Some(offset) = state.drag_offset.get() {
                state.navigate(state.drag_y.get(), offset);
            }
            return 0;
        }
        WM_MOUSEWHEEL if !state.source.get().is_null() => {
            send(state.source.get(), message, wparam, lparam);
            state.update_viewport();
            return 0;
        }
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

unsafe extern "system" fn view_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    pointer: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(window, Some(view_proc), subclass) };
        return unsafe { DefSubclassProc(window, message, wparam, lparam) };
    }
    // Directly posted input can reach a disabled window. Normal mouse input
    // is handled by the host, and the preview never receives editing input.
    if matches!(message, WM_CHAR | WM_PASTE | WM_CUT | WM_CLEAR | WM_UNDO) {
        return 0;
    }
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    if matches!(message, WM_PAINT | WM_PRINTCLIENT) {
        let state = unsafe { &*(pointer as *const State) };
        if state.wrap.get().mode != 0 {
            // The native view can finish recalculating wrapped rows during paint.
            state.update_viewport();
        }
        if message == WM_PRINTCLIENT {
            state.draw_frame(wparam as HDC);
        } else {
            let dc = unsafe { GetDC(window) };
            state.draw_frame(dc);
            if !dc.is_null() {
                unsafe { ReleaseDC(window, dc) };
            }
        }
    }
    result
}
