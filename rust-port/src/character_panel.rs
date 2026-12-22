use std::{
    cell::Cell,
    io,
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{DEFAULT_GUI_FONT, GetStockObject, InvalidateRect},
    UI::{
        Controls::*,
        Input::KeyboardAndMouse::{SetFocus, VK_RETURN},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};
use windows_sys::core::w;

use crate::document::{self, Encoding};

pub const CHARACTER_PANEL: u16 = 42051;

const CLOSE: usize = 1;
const SUBCLASS: usize = 1;
const COLUMNS: [(*const u16, i32); 6] = [
    (w!("Value"), 45),
    (w!("Hex"), 45),
    (w!("Character"), 70),
    (w!("HTML Name"), 90),
    (w!("HTML Decimal"), 100),
    (w!("HTML Hexadecimal"), 120),
];
const CHARACTER_COLUMN: usize = 2;
const BYTE_ROWS: usize = 256;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_BEGINUNDOACTION: u32 = 2078;
const SCI_ENDUNDOACTION: u32 = 2079;
const SCI_GETREADONLY: u32 = 2140;
const SCI_GETSELECTIONSTART: u32 = 2143;
const SCI_GETSELECTIONEND: u32 = 2145;
const SCI_SETSEL: u32 = 2160;
const SCI_SCROLLCARET: u32 = 2169;
const SCI_REPLACETARGET: u32 = 2194;
const SCI_SETTARGETRANGE: u32 = 2686;

pub struct CharacterPanel {
    hwnd: HWND,
}

impl CharacterPanel {
    pub fn create(parent: HWND, instance: HINSTANCE) -> io::Result<Self> {
        let classes = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_LISTVIEW_CLASSES,
        };
        if unsafe { InitCommonControlsEx(&classes) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let hwnd = child(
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
        let dpi = dpi.max(1);
        if state.dpi.replace(dpi) != dpi {
            state.set_column_widths();
        }
        let previous = state.visible.replace(visible);
        if visible {
            unsafe {
                MoveWindow(self.hwnd, bounds.left, bounds.top, width, height, 1);
                if !previous {
                    ShowWindow(self.hwnd, SW_SHOWNA);
                }
            }
            state.layout_children(self.hwnd);
            state.render();
        } else if previous {
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
    }

    pub fn sync(&self, active_editor: HWND, encoding: Encoding) {
        if let Some(state) = self.state() {
            state.source.set(active_editor);
            state.page.set(Page::from_encoding(encoding));
            state.render();
        }
    }

    fn state(&self) -> Option<&State> {
        let pointer = unsafe { GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) } as *const State;
        unsafe { pointer.as_ref() }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Page {
    code: u16,
    html: bool,
}

impl Page {
    fn from_encoding(encoding: Encoding) -> Self {
        let code = encoding
            .code_page()
            .unwrap_or_else(|| Encoding::system_ansi().code_page().unwrap_or(1252));
        Self {
            code,
            html: code == 1252
                || encoding.code_page().is_none()
                || matches!(encoding, Encoding::Ansi(_)),
        }
    }

    fn decode(self, byte: u8) -> Option<String> {
        if byte < 128 {
            return Some(char::from(byte).to_string());
        }
        let encoding = if self.code == 1252 {
            Encoding::Windows1252
        } else {
            Encoding::CodePage(self.code)
        };
        document::decode(&[byte], encoding).ok()
    }

    fn columns(self, byte: u8) -> [String; 6] {
        let character = match byte {
            0..=31 => CONTROL_NAMES[usize::from(byte)].to_owned(),
            32 => crate::ui_text::tr("Space").into_owned(),
            127 => "DEL".into(),
            _ => self.decode(byte).unwrap_or_default(),
        };
        let html = self.html.then(|| html_number(byte)).flatten();
        [
            byte.to_string(),
            format!("{byte:02X}"),
            character,
            if self.html {
                html_name(byte).to_owned()
            } else {
                String::new()
            },
            html.map_or_else(String::new, |value| format!("&#{value};")),
            html.map_or_else(String::new, |value| format!("&#x{value:x};")),
        ]
    }

    fn insertion(self, byte: u8, column: usize) -> Option<String> {
        if column == CHARACTER_COLUMN {
            self.decode(byte)
        } else {
            self.columns(byte)
                .into_iter()
                .nth(column)
                .filter(|text| !text.is_empty())
        }
    }
}

const CONTROL_NAMES: [&str; 32] = [
    "NULL", "SOH", "STX", "ETX", "EOT", "ENQ", "ACK", "BEL", "BS", "TAB", "LF", "VT", "FF", "CR",
    "SO", "SI", "DLE", "DC1", "DC2", "DC3", "DC4", "NAK", "SYN", "ETB", "CAN", "EM", "SUB", "ESC",
    "FS", "GS", "RS", "US",
];

// Named entities follow the bundled Character Panel table.
const ASCII_ENTITIES: &[(u8, &str)] = &[
    (33, "&excl;"),
    (34, "&quot;"),
    (35, "&num;"),
    (36, "&dollar;"),
    (37, "&percnt;"),
    (38, "&amp;"),
    (39, "&apos;"),
    (40, "&lpar;"),
    (41, "&rpar;"),
    (42, "&ast;"),
    (43, "&plus;"),
    (44, "&comma;"),
    (45, "&minus;"),
    (46, "&period;"),
    (47, "&sol;"),
    (58, "&colon;"),
    (59, "&semi;"),
    (60, "&lt;"),
    (61, "&equals;"),
    (62, "&gt;"),
    (63, "&quest;"),
    (64, "&commat;"),
    (91, "&lbrack;"),
    (92, "&bsol;"),
    (93, "&rbrack;"),
    (94, "&Hat;"),
    (95, "&lowbar;"),
    (96, "&grave;"),
    (123, "&lbrace;"),
    (124, "&vert;"),
    (125, "&rbrace;"),
];

const WINDOWS_1252_ENTITIES: [&str; 32] = [
    "&euro;", "", "&sbquo;", "&fnof;", "&bdquo;", "&hellip;", "&dagger;", "&Dagger;", "&circ;",
    "&permil;", "&Scaron;", "&lsaquo;", "&OElig;", "", "&Zcaron;", "", "", "&lsquo;", "&rsquo;",
    "&ldquo;", "&rdquo;", "&bull;", "&ndash;", "&mdash;", "&tilde;", "&trade;", "&scaron;",
    "&rsaquo;", "&oelig;", "", "&zcaron;", "&Yuml;",
];

const LATIN_1_ENTITIES: [&str; 96] = [
    "&nbsp;", "&iexcl;", "&cent;", "&pound;", "&curren;", "&yen;", "&brvbar;", "&sect;", "&uml;",
    "&copy;", "&ordf;", "&laquo;", "&not;", "&shy;", "&reg;", "&macr;", "&deg;", "&plusmn;",
    "&sup2;", "&sup3;", "&acute;", "&micro;", "&para;", "&middot;", "&cedil;", "&sup1;", "&ordm;",
    "&raquo;", "&frac14;", "&frac12;", "&frac34;", "&iquest;", "&Agrave;", "&Aacute;", "&Acirc;",
    "&Atilde;", "&Auml;", "&Aring;", "&AElig;", "&Ccedil;", "&Egrave;", "&Eacute;", "&Ecirc;",
    "&Euml;", "&Igrave;", "&Iacute;", "&Icirc;", "&Iuml;", "&ETH;", "&Ntilde;", "&Ograve;",
    "&Oacute;", "&Ocirc;", "&Otilde;", "&Ouml;", "&times;", "&Oslash;", "&Ugrave;", "&Uacute;",
    "&Ucirc;", "&Uuml;", "&Yacute;", "&THORN;", "&szlig;", "&agrave;", "&aacute;", "&acirc;",
    "&atilde;", "&auml;", "&aring;", "&aelig;", "&ccedil;", "&egrave;", "&eacute;", "&ecirc;",
    "&euml;", "&igrave;", "&iacute;", "&icirc;", "&iuml;", "&eth;", "&ntilde;", "&ograve;",
    "&oacute;", "&ocirc;", "&otilde;", "&ouml;", "&divide;", "&oslash;", "&ugrave;", "&uacute;",
    "&ucirc;", "&uuml;", "&yacute;", "&thorn;", "&yuml;",
];

fn html_name(byte: u8) -> &'static str {
    match byte {
        0..=127 => ASCII_ENTITIES
            .iter()
            .find_map(|&(value, name)| (value == byte).then_some(name))
            .unwrap_or(""),
        128..=159 => WINDOWS_1252_ENTITIES[usize::from(byte - 128)],
        _ => LATIN_1_ENTITIES[usize::from(byte - 160)],
    }
}

fn html_number(byte: u8) -> Option<u32> {
    match byte {
        45 => Some(8722), // &minus; in the original table.
        32..=126 | 160..=255 => Some(u32::from(byte)),
        128..=159 => {
            let text = Page {
                code: 1252,
                html: true,
            }
            .decode(byte)?;
            let code = u32::from(text.chars().next()?);
            (code > 159).then_some(code)
        }
        _ => None,
    }
}

struct State {
    list: HWND,
    title: HWND,
    close: HWND,
    source: Cell<HWND>,
    page: Cell<Page>,
    rendered: Cell<Option<Page>>,
    visible: Cell<bool>,
    dpi: Cell<u32>,
}

impl State {
    fn create(host: HWND, instance: HINSTANCE) -> io::Result<()> {
        let title = child(
            host,
            instance,
            w!("STATIC"),
            w!("Character Panel"),
            WS_VISIBLE,
            0,
        )?;
        let close = child(
            host,
            instance,
            w!("BUTTON"),
            w!("Close Character Panel"),
            WS_VISIBLE | WS_TABSTOP | BS_ICON as u32,
            CLOSE,
        )?;
        crate::svg_icons::close_button(close);
        let list = child(
            host,
            instance,
            WC_LISTVIEWW,
            w!("Character Table"),
            WS_VISIBLE | WS_TABSTOP | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS,
            0,
        )?;
        send(
            list,
            LVM_SETEXTENDEDLISTVIEWSTYLE,
            0,
            (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize,
        );
        let font = unsafe { GetStockObject(DEFAULT_GUI_FONT) } as usize;
        for window in [title, close, list] {
            send(window, WM_SETFONT, font, 0);
        }
        for (index, (label, width)) in COLUMNS.into_iter().enumerate() {
            let column = LVCOLUMNW {
                mask: LVCF_TEXT | LVCF_WIDTH,
                cx: width,
                pszText: crate::ui_text::tr_w(label).cast_mut(),
                ..Default::default()
            };
            if send(list, LVM_INSERTCOLUMNW, index, &raw const column as isize) < 0 {
                return Err(io::Error::other(
                    "Could not create the character table columns.",
                ));
            }
        }
        let state = Box::new(Self {
            list,
            title,
            close,
            source: Cell::new(null_mut()),
            page: Cell::new(Page::from_encoding(Encoding::Utf8)),
            rendered: Cell::new(None),
            visible: Cell::new(false),
            dpi: Cell::new(96),
        });
        let data = &raw const *state as usize;
        if unsafe { SetWindowSubclass(host, Some(panel_proc), SUBCLASS, data) } == 0 {
            return Err(io::Error::other(
                "Could not initialize the Character Panel.",
            ));
        }
        let data = Box::into_raw(state);
        unsafe { SetWindowLongPtrW(host, GWLP_USERDATA, data as _) };
        Ok(())
    }

    fn set_column_widths(&self) {
        for (index, (_, width)) in COLUMNS.into_iter().enumerate() {
            send(
                self.list,
                LVM_SETCOLUMNWIDTH,
                index,
                scale(width, self.dpi.get()) as isize,
            );
        }
    }

    fn layout_children(&self, host: HWND) {
        let mut rect = RECT::default();
        unsafe { GetClientRect(host, &mut rect) };
        let width = rect.right.max(0);
        let height = rect.bottom.max(0);
        let dpi = self.dpi.get();
        let header = scale(25, dpi).min(height);
        let padding = scale(3, dpi).min(header / 2);
        let button = scale(20, dpi).min(width);
        unsafe {
            MoveWindow(
                self.title,
                padding * 2,
                padding + 1,
                (width - button - padding * 3).max(0),
                header - padding,
                1,
            );
            MoveWindow(
                self.close,
                (width - button - padding).max(0),
                padding,
                button,
                header - padding * 2,
                1,
            );
            MoveWindow(self.list, 0, header, width, height - header, 1);
        }
    }

    fn render(&self) {
        let page = self.page.get();
        if !self.visible.get() || self.source.get().is_null() || self.rendered.get() == Some(page) {
            return;
        }
        send(self.list, WM_SETREDRAW, 0, 0);
        send(self.list, LVM_DELETEALLITEMS, 0, 0);
        let populated = (0..BYTE_ROWS).all(|row| self.add_row(row, page.columns(row as u8)));
        if !populated {
            send(self.list, LVM_DELETEALLITEMS, 0, 0);
        }
        self.rendered.set(populated.then_some(page));
        send(self.list, WM_SETREDRAW, 1, 0);
        unsafe { InvalidateRect(self.list, null(), 1) };
    }

    fn add_row(&self, row: usize, values: [String; 6]) -> bool {
        for (column, value) in values.into_iter().enumerate() {
            let mut text: Vec<_> = value.encode_utf16().chain([0]).collect();
            let item = LVITEMW {
                mask: LVIF_TEXT,
                iItem: row as i32,
                iSubItem: column as i32,
                pszText: text.as_mut_ptr(),
                ..Default::default()
            };
            let inserted = if column == 0 {
                send(self.list, LVM_INSERTITEMW, 0, &raw const item as isize) >= 0
            } else {
                send(self.list, LVM_SETITEMTEXTW, row, &raw const item as isize) != 0
            };
            if !inserted {
                return false;
            }
        }
        true
    }

    fn insert(&self, row: i32, column: i32) {
        let source = self.source.get();
        let page = self.page.get();
        if source.is_null()
            || self.rendered.get() != Some(page)
            || send(source, SCI_GETREADONLY, 0, 0) != 0
        {
            return;
        }
        let Ok(byte) = u8::try_from(row) else {
            return;
        };
        let Ok(column) = usize::try_from(column) else {
            return;
        };
        let Some(text) = page.insertion(byte, column) else {
            return;
        };
        let caret = send(source, SCI_GETCURRENTPOS, 0, 0).max(0);
        let start = send(source, SCI_GETSELECTIONSTART, 0, 0);
        let end = send(source, SCI_GETSELECTIONEND, 0, 0);
        let (start, end) = if start >= 0 && end >= start {
            (start, end)
        } else {
            (caret, caret)
        };
        send(source, SCI_BEGINUNDOACTION, 0, 0);
        send(source, SCI_SETTARGETRANGE, start as usize, end);
        let inserted = send(
            source,
            SCI_REPLACETARGET,
            text.len(),
            text.as_ptr() as isize,
        );
        if inserted == text.len() as isize {
            let caret = start + inserted;
            send(source, SCI_SETSEL, caret as usize, caret);
        }
        send(source, SCI_ENDUNDOACTION, 0, 0);
        if inserted == text.len() as isize {
            send(source, SCI_SCROLLCARET, 0, 0);
            unsafe { SetFocus(source) };
        }
    }
}

fn child(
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

fn send(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}

fn scale(value: i32, dpi: u32) -> i32 {
    ((i64::from(value) * i64::from(dpi) + 48) / 96) as i32
}

unsafe extern "system" fn panel_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            RemoveWindowSubclass(window, Some(panel_proc), subclass);
        }
        let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
        drop(unsafe { Box::from_raw(data as *mut State) });
        return result;
    }
    let state = unsafe { &*(data as *const State) };
    match message {
        WM_SIZE => state.layout_children(window),
        WM_COMMAND if wparam & 0xffff == CLOSE => {
            unsafe {
                PostMessageW(
                    GetParent(window),
                    WM_COMMAND,
                    usize::from(CHARACTER_PANEL),
                    0,
                )
            };
            return 0;
        }
        WM_NOTIFY
            if let Some(header) = unsafe { (lparam as *const NMHDR).as_ref() }
                && header.hwndFrom == state.list =>
        {
            match header.code {
                NM_DBLCLK => {
                    let action = unsafe { &*(lparam as *const NMITEMACTIVATE) };
                    let mut hit = LVHITTESTINFO {
                        pt: action.ptAction,
                        ..Default::default()
                    };
                    send(state.list, LVM_SUBITEMHITTEST, 0, &raw mut hit as isize);
                    state.insert(hit.iItem, hit.iSubItem);
                    return 0;
                }
                LVN_KEYDOWN => {
                    let key = unsafe { &*(lparam as *const NMLVKEYDOWN) };
                    if key.wVKey == VK_RETURN {
                        let row = send(
                            state.list,
                            LVM_GETNEXTITEM,
                            usize::MAX,
                            LVNI_SELECTED as isize,
                        );
                        state.insert(row as i32, CHARACTER_COLUMN as i32);
                        return 0;
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}
