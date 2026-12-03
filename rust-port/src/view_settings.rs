use std::ffi::CString;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        Input::KeyboardAndMouse::{
            VK_BACK, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP,
        },
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{SendMessageW, WM_KEYDOWN, WM_NCDESTROY, WM_RBUTTONDOWN},
    },
};

use crate::session::Pane;

pub const SYNC_VERTICAL: u16 = 44035;
pub const SYNC_HORIZONTAL: u16 = 44036;
pub const SHOW_ALL_CHARACTERS: u16 = 44019;
pub const SHOW_INDENT_GUIDES: u16 = 44020;
pub const WORD_WRAP: u16 = 44022;
pub const SHOW_WHITESPACE: u16 = 44025;
pub const SHOW_END_OF_LINE: u16 = 44026;
pub const SHOW_WRAP_MARKERS: u16 = 44041;
pub const SHOW_NONPRINTING: u16 = 44130;
pub const SHOW_CONTROL_CHARACTERS: u16 = 44131;

const SCI_GETVIEWWS: u32 = 2020;
const SCI_SETVIEWWS: u32 = 2021;
const SCI_SETCARETPERIOD: u32 = 2076;
const SCI_SETMARGINLEFT: u32 = 2155;
const SCI_SETMARGINRIGHT: u32 = 2157;
const SCI_SETCARETWIDTH: u32 = 2188;
const SCI_SETENDATLASTLINE: u32 = 2277;
const SCI_SETCARETSTYLE: u32 = 2512;
const SCI_SETSELECTIONMODE: u32 = 2422;
const SCI_GETSELECTIONMODE: u32 = 2423;
const SCI_SETMULTIPLESELECTION: u32 = 2563;
const SCI_SETSELECTION: u32 = 2572;
const SCI_GETMAINSELECTION: u32 = 2575;
const SCI_GETSELECTIONNCARET: u32 = 2577;
const SCI_SETVIRTUALSPACEOPTIONS: u32 = 2596;
const SCI_GETFIRSTVISIBLELINE: u32 = 2152;
const SCI_SETFIRSTVISIBLELINE: u32 = 2613;
const SCI_SETINDENTATIONGUIDES: u32 = 2132;
const SCI_POINTXFROMPOSITION: u32 = 2164;
const SCI_GETINDENTATIONGUIDES: u32 = 2133;
const SCI_SETWRAPMODE: u32 = 2268;
const SCI_GETWRAPMODE: u32 = 2269;
const SCI_TEXTWIDTH: u32 = 2276;
const SCI_GETVIEWEOL: u32 = 2355;
const SCI_SETVIEWEOL: u32 = 2356;
const SCI_SETXOFFSET: u32 = 2397;
const SCI_GETXOFFSET: u32 = 2398;
const SCI_SETWRAPVISUALFLAGS: u32 = 2460;
const SCI_GETWRAPVISUALFLAGS: u32 = 2461;
const SCI_SETWRAPVISUALFLAGSLOCATION: u32 = 2462;
const SCI_SETWRAPINDENTMODE: u32 = 2472;
const SCI_SETREPRESENTATION: u32 = 2665;
const SCI_CLEARREPRESENTATION: u32 = 2667;
const SCI_SETREPRESENTATIONAPPEARANCE: u32 = 2766;
const SCI_SETREPRESENTATIONCOLOUR: u32 = 2768;
const SC_UPDATE_V_SCROLL: i32 = 0x4;
const SC_UPDATE_H_SCROLL: i32 = 0x8;
const EDITOR_INPUT_SUBCLASS: usize = 1;
const KEEP_RIGHT_SELECTION: usize = 1;
const COLUMN_TO_MULTI: usize = 2;

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[repr(u8)]
#[serde(rename_all = "snake_case")]
pub enum WrapIndent {
    Fixed = 0,
    #[default]
    Aligned = 1,
    Indented = 2,
}

impl WrapIndent {
    pub fn from_legacy(value: Option<&str>) -> Self {
        match value {
            Some("default") => Self::Fixed,
            Some("indent") => Self::Indented,
            _ => Self::Aligned,
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[repr(u8)]
#[serde(rename_all = "snake_case")]
pub enum CurrentLine {
    Off = 0,
    #[default]
    Highlight = 1,
    Frame = 2,
}

impl CurrentLine {
    pub const MODES: [Self; 3] = [Self::Off, Self::Highlight, Self::Frame];

    pub fn from_legacy(indicator: Option<u8>, previous: Option<&str>) -> Self {
        match previous {
            Some("show") => Self::Highlight,
            Some(_) => Self::Off,
            None => indicator
                .and_then(|value| Self::MODES.get(usize::from(value)))
                .copied()
                .unwrap_or_default(),
        }
    }
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct TextPadding {
    pub left: u8,
    pub right: u8,
    pub distraction_divisor: u8,
}

impl Default for TextPadding {
    fn default() -> Self {
        Self {
            left: 6,
            right: 8,
            distraction_divisor: 4,
        }
    }
}

impl TextPadding {
    pub fn apply(self, editor: HWND, distraction_width: Option<i32>) {
        let (left, right) = distraction_width.map_or_else(
            || {
                (
                    isize::from(self.left.min(30)),
                    isize::from(self.right.min(30)),
                )
            },
            |width| {
                let width = width.max(0);
                let padding = width / i32::from(self.distraction_divisor.clamp(3, 9));
                let padding = (if padding > 0 { padding } else { width / 4 }) as isize;
                (padding, padding)
            },
        );
        send(editor, SCI_SETMARGINLEFT, 0, left);
        send(editor, SCI_SETMARGINRIGHT, 0, right);
    }
}

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[repr(u8)]
#[serde(rename_all = "snake_case")]
pub enum FoldMarkers {
    Simple,
    #[default]
    Arrow,
    Circle,
    Box,
    None,
}

impl FoldMarkers {
    pub const STYLES: [Self; 5] = [
        Self::Simple,
        Self::Arrow,
        Self::Circle,
        Self::Box,
        Self::None,
    ];

    pub fn from_legacy(value: Option<&str>) -> Self {
        match value {
            Some("simple") => Self::Simple,
            Some("arrow") => Self::Arrow,
            Some("circle") => Self::Circle,
            Some("none") => Self::None,
            _ => Self::Box,
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EolAppearance {
    Plain,
    #[default]
    Rounded,
    PlainCustom,
    RoundedCustom,
}

impl EolAppearance {
    pub const MODES: [Self; 4] = [
        Self::Plain,
        Self::Rounded,
        Self::PlainCustom,
        Self::RoundedCustom,
    ];

    pub fn from_legacy(value: Option<u8>) -> Self {
        value
            .and_then(|mode| Self::MODES.get(usize::from(mode)))
            .copied()
            .unwrap_or_default()
    }

    pub fn apply(self, editor: HWND, color: u32) {
        let flags = match self {
            Self::Plain => 0,
            Self::Rounded => 1,
            Self::PlainCustom => 0x10,
            Self::RoundedCustom => 0x11,
        };
        let opaque_color = (color | 0xff00_0000) as isize;
        for eol in [c"\r", c"\n"] {
            let key = eol.as_ptr() as usize;
            send(editor, SCI_SETREPRESENTATIONCOLOUR, key, opaque_color);
            send(editor, SCI_SETREPRESENTATIONAPPEARANCE, key, flags);
        }
    }
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Options {
    pub caret_width: u8,
    pub caret_period: u16,
    pub scroll_beyond_last_line: bool,
    pub virtual_space: bool,
    pub wrap_indent: WrapIndent,
    pub wrap_markers: bool,
    pub keep_selection_on_right_click: bool,
    pub show_line_numbers: bool,
    pub show_bookmark_margin: bool,
    pub show_indent_guides: bool,
    pub eol_appearance: EolAppearance,
    pub current_line: CurrentLine,
    pub current_line_frame_width: u8,
    pub text_padding: TextPadding,
    pub fold_markers: FoldMarkers,
    pub smooth_font: bool,
    pub border_edge: bool,
    pub line_copy_cut: bool,
    pub drag_selection: bool,
    pub multi_selection: bool,
    pub column_to_multi: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            caret_width: 1,
            caret_period: 600,
            scroll_beyond_last_line: true,
            virtual_space: false,
            wrap_indent: WrapIndent::default(),
            wrap_markers: false,
            keep_selection_on_right_click: false,
            show_line_numbers: true,
            show_bookmark_margin: true,
            show_indent_guides: false,
            eol_appearance: EolAppearance::default(),
            current_line: CurrentLine::default(),
            current_line_frame_width: 1,
            text_padding: TextPadding::default(),
            fold_markers: FoldMarkers::default(),
            smooth_font: false,
            border_edge: false,
            line_copy_cut: true,
            drag_selection: true,
            multi_selection: true,
            column_to_multi: true,
        }
    }
}

impl Options {
    pub fn apply(self, editors: [HWND; 2]) {
        crate::preferences::extra::native::apply_editors(editors);
        const LINE: usize = 1;
        const BLOCK: usize = 2;
        const BLOCK_AFTER: usize = 0x100;
        const RECTANGULAR_SELECTION: usize = 1;
        const USER_ACCESSIBLE: usize = 2;
        const NO_WRAP_LINE_START: usize = 4;
        let (style, width) = match self.caret_width {
            width @ 0..=3 => (LINE, usize::from(width)),
            4 => (BLOCK, 1),
            _ => (BLOCK | BLOCK_AFTER, 1),
        };
        let space = if self.virtual_space {
            RECTANGULAR_SELECTION | USER_ACCESSIBLE | NO_WRAP_LINE_START
        } else {
            RECTANGULAR_SELECTION
        };
        let flags = (usize::from(self.keep_selection_on_right_click) * KEEP_RIGHT_SELECTION)
            | (usize::from(self.multi_selection && self.column_to_multi) * COLUMN_TO_MULTI);
        for editor in editors {
            send(editor, SCI_SETCARETSTYLE, style, 0);
            send(editor, SCI_SETCARETWIDTH, width, 0);
            send(
                editor,
                SCI_SETCARETPERIOD,
                usize::from(self.caret_period),
                0,
            );
            send(
                editor,
                SCI_SETENDATLASTLINE,
                usize::from(!self.scroll_beyond_last_line),
                0,
            );
            send(editor, SCI_SETVIRTUALSPACEOPTIONS, space, 0);
            send(editor, SCI_SETWRAPINDENTMODE, self.wrap_indent as usize, 0);
            set_wrap_markers(editor, self.wrap_markers);
            unsafe {
                if flags != 0 {
                    SetWindowSubclass(
                        editor,
                        Some(editor_input_proc),
                        EDITOR_INPUT_SUBCLASS,
                        flags,
                    );
                } else {
                    RemoveWindowSubclass(editor, Some(editor_input_proc), EDITOR_INPUT_SUBCLASS);
                }
            }
        }
    }
}

pub fn apply_multiple_selection(editors: [HWND; 2], enabled: bool) {
    for editor in editors {
        send(editor, SCI_SETMULTIPLESELECTION, usize::from(enabled), 0);
    }
}

unsafe extern "system" fn editor_input_proc(
    editor: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
    subclass: usize,
    flags: usize,
) -> isize {
    if message == WM_RBUTTONDOWN && flags & KEEP_RIGHT_SELECTION != 0 {
        let x = isize::from(lparam as i16);
        let margin = send(editor, SCI_POINTXFROMPOSITION, 0, 0).saturating_add(send(
            editor,
            SCI_GETXOFFSET,
            0,
            0,
        ));
        if x >= margin {
            return 0;
        }
    }
    if message == WM_KEYDOWN
        && flags & COLUMN_TO_MULTI != 0
        && matches!(send(editor, SCI_GETSELECTIONMODE, 0, 0), 1 | 3)
    {
        const SC_SEL_STREAM: usize = 0;
        match wparam as u16 {
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_RETURN | VK_BACK => {
                // The first call keeps the carets. The second clears their ranges.
                send(editor, SCI_SETSELECTIONMODE, SC_SEL_STREAM, 0);
                send(editor, SCI_SETSELECTIONMODE, SC_SEL_STREAM, 0);
            }
            VK_ESCAPE => {
                let main = send(editor, SCI_GETMAINSELECTION, 0, 0) as usize;
                let caret = send(editor, SCI_GETSELECTIONNCARET, main, 0);
                send(editor, SCI_SETSELECTION, caret as usize, caret);
                send(editor, SCI_SETSELECTIONMODE, SC_SEL_STREAM, 0);
            }
            _ => {}
        }
    }
    if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(editor, Some(editor_input_proc), subclass) };
    }
    unsafe { DefSubclassProc(editor, message, wparam, lparam) }
}

// Abbreviations from the original View menu's two character groups.
const CONTROL_CHARACTERS: &[(char, &str)] = &[
    ('\u{0000}', "NUL"),
    ('\u{0001}', "SOH"),
    ('\u{0002}', "STX"),
    ('\u{0003}', "ETX"),
    ('\u{0004}', "EOT"),
    ('\u{0005}', "ENQ"),
    ('\u{0006}', "ACK"),
    ('\u{0007}', "BEL"),
    ('\u{0008}', "BS"),
    ('\u{000b}', "VT"),
    ('\u{000c}', "FF"),
    ('\u{000e}', "SO"),
    ('\u{000f}', "SI"),
    ('\u{0010}', "DLE"),
    ('\u{0011}', "DC1"),
    ('\u{0012}', "DC2"),
    ('\u{0013}', "DC3"),
    ('\u{0014}', "DC4"),
    ('\u{0015}', "NAK"),
    ('\u{0016}', "SYN"),
    ('\u{0017}', "ETB"),
    ('\u{0018}', "CAN"),
    ('\u{0019}', "EM"),
    ('\u{001a}', "SUB"),
    ('\u{001b}', "ESC"),
    ('\u{001c}', "FS"),
    ('\u{001d}', "GS"),
    ('\u{001e}', "RS"),
    ('\u{001f}', "US"),
    ('\u{007f}', "DEL"),
    ('\u{0080}', "PAD"),
    ('\u{0081}', "HOP"),
    ('\u{0082}', "BPH"),
    ('\u{0083}', "NBH"),
    ('\u{0084}', "IND"),
    ('\u{0086}', "SSA"),
    ('\u{0087}', "ESA"),
    ('\u{0088}', "HTS"),
    ('\u{0089}', "HTJ"),
    ('\u{008a}', "VTS"),
    ('\u{008b}', "PLD"),
    ('\u{008c}', "PLU"),
    ('\u{008d}', "RI"),
    ('\u{008e}', "SS2"),
    ('\u{008f}', "SS3"),
    ('\u{0090}', "DCS"),
    ('\u{0091}', "PU1"),
    ('\u{0092}', "PU2"),
    ('\u{0093}', "STS"),
    ('\u{0094}', "CCH"),
    ('\u{0095}', "MW"),
    ('\u{0096}', "SPA"),
    ('\u{0097}', "EPA"),
    ('\u{0098}', "SOS"),
    ('\u{0099}', "SGCI"),
    ('\u{009a}', "SCI"),
    ('\u{009b}', "CSI"),
    ('\u{009c}', "ST"),
    ('\u{009d}', "OSC"),
    ('\u{009e}', "PM"),
    ('\u{009f}', "APC"),
    ('\u{0085}', "NEL"),
    ('\u{2028}', "LS"),
    ('\u{2029}', "PS"),
];

const NONPRINTING_CHARACTERS: &[(char, &str)] = &[
    ('\u{00a0}', "NBSP"),
    ('\u{00ad}', "SHY"),
    ('\u{061c}', "ALM"),
    ('\u{070f}', "SAM"),
    ('\u{1680}', "OSPM"),
    ('\u{180e}', "MVS"),
    ('\u{2000}', "NQSP"),
    ('\u{2001}', "MQSP"),
    ('\u{2002}', "ENSP"),
    ('\u{2003}', "EMSP"),
    ('\u{2004}', "3/MSP"),
    ('\u{2005}', "4/MSP"),
    ('\u{2006}', "6/MSP"),
    ('\u{2007}', "FSP"),
    ('\u{2008}', "PSP"),
    ('\u{2009}', "THSP"),
    ('\u{200a}', "HSP"),
    ('\u{200b}', "ZWSP"),
    ('\u{200c}', "ZWNJ"),
    ('\u{200d}', "ZWJ"),
    ('\u{200e}', "LRM"),
    ('\u{200f}', "RLM"),
    ('\u{202a}', "LRE"),
    ('\u{202b}', "RLE"),
    ('\u{202c}', "PDF"),
    ('\u{202d}', "LRO"),
    ('\u{202e}', "RLO"),
    ('\u{202f}', "NNBSP"),
    ('\u{205f}', "MMSP"),
    ('\u{2060}', "WJ"),
    ('\u{2061}', "(FA)"),
    ('\u{2062}', "(IT)"),
    ('\u{2063}', "(IS)"),
    ('\u{2064}', "(IP)"),
    ('\u{2066}', "LRI"),
    ('\u{2067}', "RLI"),
    ('\u{2068}', "FSI"),
    ('\u{2069}', "PDI"),
    ('\u{206a}', "ISS"),
    ('\u{206b}', "ASS"),
    ('\u{206c}', "IAFS"),
    ('\u{206d}', "AAFS"),
    ('\u{206e}', "NADS"),
    ('\u{206f}', "NODS"),
    ('\u{3000}', "IDSP"),
    ('\u{feff}', "ZWNBSP"),
    ('\u{fff9}', "IAA"),
    ('\u{fffa}', "IAS"),
    ('\u{fffb}', "IAT"),
];

fn send(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(hwnd, message, wparam, lparam) }
}

#[derive(Default)]
pub struct ScrollSync {
    line_offset: Option<isize>,
    column_offset: Option<isize>,
}

impl ScrollSync {
    pub fn toggle(&mut self, command: u16, [primary, secondary]: [HWND; 2]) -> bool {
        let (offset, position): (&mut Option<isize>, fn(HWND) -> isize) = match command {
            SYNC_VERTICAL => (&mut self.line_offset, first_line),
            SYNC_HORIZONTAL => (&mut self.column_offset, first_column),
            _ => return false,
        };
        *offset = if offset.is_some() {
            None
        } else {
            Some(position(primary).saturating_sub(position(secondary)))
        };
        offset.is_some()
    }

    pub fn update(&self, source_pane: Pane, editors: [HWND; 2], flags: i32) {
        let source = editors[source_pane as usize];
        let target = editors[source_pane.other() as usize];
        let direction = if source_pane == Pane::Primary { -1 } else { 1 };
        if flags & SC_UPDATE_V_SCROLL != 0
            && let Some(offset) = self.line_offset
        {
            let line = first_line(source).saturating_add(direction * offset).max(0);
            if line != first_line(target) {
                send(target, SCI_SETFIRSTVISIBLELINE, line as usize, 0);
            }
        }
        if flags & SC_UPDATE_H_SCROLL != 0
            && let Some(offset) = self.column_offset
        {
            let column = first_column(source)
                .saturating_add(direction * offset)
                .max(0);
            if column != first_column(target) {
                send(
                    target,
                    SCI_SETXOFFSET,
                    column.saturating_mul(column_width(target)) as usize,
                    0,
                );
            }
        }
    }
}

fn first_line(editor: HWND) -> isize {
    send(editor, SCI_GETFIRSTVISIBLELINE, 0, 0)
}

fn first_column(editor: HWND) -> isize {
    send(editor, SCI_GETXOFFSET, 0, 0) / column_width(editor)
}

fn column_width(editor: HWND) -> isize {
    send(editor, SCI_TEXTWIDTH, 32, c"P".as_ptr() as isize).max(1)
}

pub fn is_display_command(command: u16) -> bool {
    matches!(
        command,
        SHOW_ALL_CHARACTERS
            | SHOW_INDENT_GUIDES
            | WORD_WRAP
            | SHOW_WHITESPACE
            | SHOW_END_OF_LINE
            | SHOW_WRAP_MARKERS
            | SHOW_NONPRINTING
            | SHOW_CONTROL_CHARACTERS
    )
}

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct CharacterMarks {
    pub whitespace: bool,
    pub end_of_line: bool,
    pub nonprinting: bool,
    pub controls: bool,
}

#[derive(Default)]
pub struct CharacterDisplay {
    nonprinting: bool,
    controls: bool,
}

impl CharacterDisplay {
    pub fn initialize(&mut self, editors: [HWND; 2], word_wrap: bool, marks: CharacterMarks) {
        self.nonprinting = marks.nonprinting;
        self.controls = marks.controls;
        for editor in editors {
            self.apply_representations(editor);
            send(editor, SCI_SETVIEWWS, usize::from(marks.whitespace), 0);
            send(editor, SCI_SETVIEWEOL, usize::from(marks.end_of_line), 0);
            send(editor, SCI_SETWRAPMODE, usize::from(word_wrap), 0);
        }
    }

    pub fn apply_representations(&self, editor: HWND) {
        let include=crate::preferences::extra::with_current(|s|s.nonprinting_include_controls);
        represent(editor, CONTROL_CHARACTERS, Some(self.controls||(self.nonprinting&&include)));
        represent(editor, NONPRINTING_CHARACTERS, self.nonprinting.then_some(true));
    }

    pub fn marks(&self, editor: HWND) -> CharacterMarks {
        CharacterMarks {
            whitespace: self.enabled(SHOW_WHITESPACE, editor),
            end_of_line: self.enabled(SHOW_END_OF_LINE, editor),
            nonprinting: self.nonprinting,
            controls: self.controls,
        }
    }

    pub fn toggle(&mut self, command: u16, active: HWND, editors: [HWND; 2]) -> bool {
        let enabled = !self.enabled(command, active);
        let value = usize::from(enabled);
        if matches!(command, SHOW_NONPRINTING | SHOW_ALL_CHARACTERS) {
            self.nonprinting = enabled;
        }
        if matches!(command, SHOW_CONTROL_CHARACTERS | SHOW_ALL_CHARACTERS) {
            self.controls = enabled;
        }
        for editor in editors {
            match command {
                SHOW_ALL_CHARACTERS => {
                    send(editor, SCI_SETVIEWWS, value, 0);
                    send(editor, SCI_SETVIEWEOL, value, 0);
                    represent(editor, NONPRINTING_CHARACTERS, enabled.then_some(true));
                    represent(editor, CONTROL_CHARACTERS, Some(enabled));
                }
                SHOW_NONPRINTING => {
                    represent(editor, NONPRINTING_CHARACTERS, enabled.then_some(true));
                }
                SHOW_CONTROL_CHARACTERS => {
                    represent(editor, CONTROL_CHARACTERS, Some(enabled));
                }
                WORD_WRAP => {
                    send(editor, SCI_SETWRAPMODE, value, 0);
                }
                SHOW_WHITESPACE => {
                    send(editor, SCI_SETVIEWWS, value, 0);
                }
                SHOW_END_OF_LINE => {
                    send(editor, SCI_SETVIEWEOL, value, 0);
                }
                SHOW_WRAP_MARKERS => {
                    set_wrap_markers(editor, enabled);
                }
                _ => {}
            }
            if matches!(command, SHOW_ALL_CHARACTERS|SHOW_NONPRINTING|SHOW_CONTROL_CHARACTERS){self.apply_representations(editor);}
        }
        enabled
    }

    pub fn enabled(&self, command: u16, active: HWND) -> bool {
        match command {
            SHOW_ALL_CHARACTERS => {
                self.nonprinting
                    && self.controls
                    && send(active, SCI_GETVIEWWS, 0, 0) != 0
                    && send(active, SCI_GETVIEWEOL, 0, 0) != 0
            }
            SHOW_NONPRINTING => self.nonprinting,
            SHOW_CONTROL_CHARACTERS => self.controls,
            SHOW_INDENT_GUIDES => send(active, SCI_GETINDENTATIONGUIDES, 0, 0) != 0,
            WORD_WRAP => send(active, SCI_GETWRAPMODE, 0, 0) != 0,
            SHOW_WHITESPACE => send(active, SCI_GETVIEWWS, 0, 0) != 0,
            SHOW_END_OF_LINE => send(active, SCI_GETVIEWEOL, 0, 0) != 0,
            SHOW_WRAP_MARKERS => send(active, SCI_GETWRAPVISUALFLAGS, 0, 0) != 0,
            _ => false,
        }
    }
}

fn set_wrap_markers(editor: HWND, enabled: bool) {
    send(editor, SCI_SETWRAPVISUALFLAGSLOCATION, 0, 0);
    send(editor, SCI_SETWRAPVISUALFLAGS, usize::from(enabled), 0);
}

fn represent(editor: HWND, entries: &[(char, &str)], visible: Option<bool>) {
    let (codepoint,custom_colour)=crate::preferences::extra::with_current(|s|(s.nonprinting_codepoint,s.nonprinting_custom_colour));
    for &(character, label) in entries {
        let mut buffer = [0u8; 5];
        character.encode_utf8(&mut buffer);
        let key = buffer.as_ptr() as usize;
        if let Some(visible) = visible {
            let alternate = format!("U+{:04X}", character as u32);
            let label = CString::new(if !visible { "\u{200b}" } else if codepoint { &alternate } else { label })
                .expect("the display labels have no NUL");
            send(editor, SCI_SETREPRESENTATION, key, label.as_ptr() as isize);
            send(
                editor,
                SCI_SETREPRESENTATIONAPPEARANCE,
                key,
                isize::from(visible)|(if visible&&custom_colour{0x10}else{0}),
            );
            if visible&&custom_colour{let colour=send(editor,2754,60,0);send(editor,2768,key,colour);}
        } else {
            send(editor, SCI_CLEARREPRESENTATION, key, 0);
        }
    }
    let eol = send(editor, SCI_GETVIEWEOL, 0, 0);
    send(editor, SCI_SETVIEWEOL, eol as usize, 0);
}

pub fn set_indent_guides(editor: HWND, enabled: bool, language_type: isize) {
    let mode = if !enabled {
        0 // SC_IV_NONE
    } else if matches!(language_type, 1..=6 | 10 | 19 | 22 | 45 | 56 | 58 | 65 | 88) {
        // Original LangType set in ScintillaEditView::isPythonStyleIndentation.
        2 // SC_IV_LOOKFORWARD
    } else {
        3 // SC_IV_LOOKBOTH
    };
    send(editor, SCI_SETINDENTATIONGUIDES, mode, 0);
}
