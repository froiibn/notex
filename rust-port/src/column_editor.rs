use std::{io, ops::Range, ptr::null_mut};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{DEFAULT_GUI_FONT, GetStockObject};
use windows_sys::Win32::UI::Controls::{
    BST_CHECKED, CheckDlgButton, EM_SETLIMITTEXT, IsDlgButtonChecked,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

pub const COLUMN_EDITOR: u16 = 42034;
const APPLY_COLUMN_EDITOR: u16 = 321;

const INITIAL: i32 = 2021;
const INCREMENT: i32 = 2022;
const TEXT_MODE: i32 = 2023;
const DECIMAL: i32 = 2024;
const OCTAL: i32 = 2025;
const HEXADECIMAL: i32 = 2026;
const BINARY: i32 = 2027;
const NUMBER_MODE: i32 = 2033;
const TEXT: i32 = 2034;
const REPEAT: i32 = 2037;
const PADDING: i32 = 2039;
const HEX_CASE: i32 = 2040;
const FEEDBACK: i32 = 2043;
const TEXT_LIMIT: usize = 1023;
const NUMERIC_LIMIT: usize = 66;

const SCI_GETLENGTH: u32 = 2006;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_BEGINUNDOACTION: u32 = 2078;
const SCI_ENDUNDOACTION: u32 = 2079;
const SCI_GETCOLUMN: u32 = 2129;
const SCI_GETLINEENDPOSITION: u32 = 2136;
const SCI_GETREADONLY: u32 = 2140;
const SCI_GETLINECOUNT: u32 = 2154;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_SCROLLCARET: u32 = 2169;
const SCI_REPLACETARGET: u32 = 2194;
const SCI_SELECTIONISRECTANGLE: u32 = 2372;
const SCI_FINDCOLUMN: u32 = 2456;
const SCI_GETSELECTIONS: u32 = 2570;
const SCI_CLEARSELECTIONS: u32 = 2571;
const SCI_SETSELECTION: u32 = 2572;
const SCI_ADDSELECTION: u32 = 2573;
const SCI_SETMAINSELECTION: u32 = 2574;
const SCI_GETMAINSELECTION: u32 = 2575;
const SCI_SETSELECTIONNCARET: u32 = 2576;
const SCI_GETSELECTIONNCARET: u32 = 2577;
const SCI_SETSELECTIONNANCHOR: u32 = 2578;
const SCI_GETSELECTIONNANCHOR: u32 = 2579;
const SCI_SETSELECTIONNCARETVIRTUALSPACE: u32 = 2580;
const SCI_GETSELECTIONNCARETVIRTUALSPACE: u32 = 2581;
const SCI_SETSELECTIONNANCHORVIRTUALSPACE: u32 = 2582;
const SCI_GETSELECTIONNANCHORVIRTUALSPACE: u32 = 2583;
const SCI_SETTARGETRANGE: u32 = 2686;

#[derive(Default)]
pub struct ColumnEditor {
    dialog: HWND,
}

impl ColumnEditor {
    pub fn dialog(&self) -> HWND {
        if unsafe { IsWindowVisible(self.dialog) } == 0 {
            null_mut()
        } else {
            self.dialog
        }
    }

    pub fn command(&mut self, id: u16, owner: HWND, editor: HWND) -> io::Result<bool> {
        match id {
            COLUMN_EDITOR => {
                if self.dialog.is_null() {
                    self.dialog = create_dialog(owner)?;
                }
                set_text(self.dialog, FEEDBACK, "");
                let field = if checked(self.dialog, TEXT_MODE) {
                    TEXT
                } else {
                    INITIAL
                };
                unsafe {
                    ShowWindow(self.dialog, SW_SHOW);
                    SetForegroundWindow(self.dialog);
                    SetFocus(GetDlgItem(self.dialog, field));
                }
            }
            APPLY_COLUMN_EDITOR if !self.dialog().is_null() => {
                let output = match dialog_output(self.dialog) {
                    Ok(output) => output,
                    Err((field, message)) => {
                        set_text(self.dialog, FEEDBACK, message);
                        unsafe { SetFocus(GetDlgItem(self.dialog, field)) };
                        return Ok(true);
                    }
                };
                if let Err(error) = apply(editor, &output) {
                    set_text(self.dialog, FEEDBACK, &error.to_string());
                } else {
                    unsafe {
                        ShowWindow(self.dialog, SW_HIDE);
                        SetFocus(editor);
                    }
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

#[derive(Clone, Copy)]
#[repr(isize)]
enum Base {
    Decimal,
    Octal,
    HexLower,
    HexUpper,
    Binary,
}

impl Base {
    fn radix(self) -> u32 {
        match self {
            Self::Decimal => 10,
            Self::Octal => 8,
            Self::HexLower | Self::HexUpper => 16,
            Self::Binary => 2,
        }
    }

    fn parse(self, text: &str) -> Option<i64> {
        if text.is_empty() {
            return Some(0);
        }
        let text = text.trim_start();
        let sign_length = usize::from(text.starts_with(['-', '+']));
        if self.radix() == 16
            && let Some(digits) = text[sign_length..]
                .strip_prefix("0x")
                .or_else(|| text[sign_length..].strip_prefix("0X"))
        {
            if digits.starts_with(['-', '+']) {
                return None;
            }
            return i64::from_str_radix(&format!("{}{digits}", &text[..sign_length]), 16).ok();
        }
        i64::from_str_radix(text, self.radix()).ok()
    }

    fn format(self, value: i64, width: usize, padding: Padding) -> String {
        let magnitude = value.unsigned_abs();
        let digits = match self {
            Self::Decimal => magnitude.to_string(),
            Self::Octal => format!("{magnitude:o}"),
            Self::HexLower => format!("{magnitude:x}"),
            Self::HexUpper => format!("{magnitude:X}"),
            Self::Binary => format!("{magnitude:b}"),
        };
        let sign = if value < 0 { "-" } else { "" };
        let fill = width.saturating_sub(digits.len() + sign.len());
        match padding {
            Padding::None => format!("{sign}{digits}"),
            Padding::Zeros => format!("{sign}{:0>fill$}{digits}", ""),
            Padding::Spaces => format!("{:fill$}{sign}{digits}", ""),
        }
    }
}

#[derive(Clone, Copy)]
enum Padding {
    None,
    Zeros,
    Spaces,
}

struct Numbers {
    initial: i64,
    increment: i64,
    repeat: u64,
    base: Base,
    padding: Padding,
}

impl Numbers {
    fn value(&self, row: usize) -> i128 {
        i128::from(self.initial)
            + i128::from(self.increment) * (row as i128 / i128::from(self.repeat))
    }
}

enum Output {
    Text(String),
    Numbers(Numbers),
}

impl Output {
    fn width(&self, count: usize) -> io::Result<usize> {
        match self {
            Self::Text(text) => Ok(text.len()),
            Self::Numbers(numbers) => {
                let last = i64::try_from(numbers.value(count - 1)).map_err(|_| {
                    io::Error::other("The number sequence exceeds the signed 64-bit range.")
                })?;
                Ok([numbers.initial, last]
                    .into_iter()
                    .map(|value| numbers.base.format(value, 0, Padding::None).len())
                    .max()
                    .unwrap_or(0))
            }
        }
    }
}

struct Target {
    range: Range<usize>,
    padding: usize,
    right_virtual: usize,
    selection: Option<SelectionIndex>,
}

#[derive(Clone, Copy)]
struct SelectionIndex {
    index: usize,
    backward: bool,
}

fn targets(editor: HWND, count: usize, multi: bool) -> io::Result<Vec<Target>> {
    let mut targets = Vec::new();
    targets.try_reserve_exact(count).map_err(io::Error::other)?;
    if multi {
        for index in 0..count {
            let anchor = (
                position(editor, SCI_GETSELECTIONNANCHOR, index),
                position(editor, SCI_GETSELECTIONNANCHORVIRTUALSPACE, index),
            );
            let caret = (
                position(editor, SCI_GETSELECTIONNCARET, index),
                position(editor, SCI_GETSELECTIONNCARETVIRTUALSPACE, index),
            );
            let (left, right) = (anchor.min(caret), anchor.max(caret));
            targets.push(Target {
                range: left.0..right.0,
                padding: left.1,
                right_virtual: right.1,
                selection: Some(SelectionIndex {
                    index,
                    backward: caret < anchor,
                }),
            });
        }
        targets.sort_by_key(|target| (target.range.start, target.range.end, target.padding));
        let mut previous: Option<(Range<usize>, usize)> = None;
        for target in &mut targets {
            if let Some((range, right_virtual)) = &previous {
                if target.range.start < range.end
                    || (*range == target.range && target.padding < *right_virtual)
                {
                    return Err(io::Error::other(
                        "Column Editor requires non-overlapping selections.",
                    ));
                }
                if *range == target.range && range.is_empty() {
                    target.padding -= right_virtual;
                }
            }
            previous = Some((target.range.clone(), target.right_virtual));
        }
    } else {
        let caret = position(editor, SCI_GETCURRENTPOS, 0);
        let column = position(editor, SCI_GETCOLUMN, caret)
            + position(editor, SCI_GETSELECTIONNCARETVIRTUALSPACE, 0);
        let first = position(editor, SCI_LINEFROMPOSITION, caret);
        for line in first..first + count {
            let end = position(editor, SCI_GETLINEENDPOSITION, line);
            let end_column = position(editor, SCI_GETCOLUMN, end);
            let padding = column.saturating_sub(end_column);
            let start = if padding == 0 {
                send(editor, SCI_FINDCOLUMN, line, column as isize).max(0) as usize
            } else {
                end
            };
            targets.push(Target {
                range: start..start,
                padding,
                right_virtual: 0,
                selection: None,
            });
        }
    }
    Ok(targets)
}

fn apply(editor: HWND, output: &Output) -> io::Result<()> {
    if editor.is_null() || send(editor, SCI_GETREADONLY, 0, 0) != 0 {
        return Err(io::Error::other("This document is read-only."));
    }
    let selections = position(editor, SCI_GETSELECTIONS, 0);
    let multi = selections > 1 || send(editor, SCI_SELECTIONISRECTANGLE, 0, 0) != 0;
    let count = if multi {
        selections
    } else {
        let caret = position(editor, SCI_GETCURRENTPOS, 0);
        position(editor, SCI_GETLINECOUNT, 0).saturating_sub(position(
            editor,
            SCI_LINEFROMPOSITION,
            caret,
        ))
    };
    if count == 0 {
        return Ok(());
    }
    let width = output.width(count)?;
    let targets = targets(editor, count, multi)?;
    let original_length = position(editor, SCI_GETLENGTH, 0);
    let mut total = original_length;
    let mut largest = 0;
    for target in &targets {
        if target.range.end > original_length {
            return Err(io::Error::other("A selection is outside the document."));
        }
        let size = checked_length(target.padding.checked_add(width))?;
        total = checked_length(
            total
                .checked_sub(target.range.len())
                .and_then(|length| length.checked_add(size)),
        )?;
        largest = largest.max(size);
    }
    let mut replacement = Vec::new();
    replacement
        .try_reserve_exact(largest)
        .map_err(io::Error::other)?;
    let mut selected = Vec::new();
    if multi {
        selected
            .try_reserve_exact(count)
            .map_err(io::Error::other)?;
        selected.resize(count, (0, 0));
    }
    let main = position(editor, SCI_GETMAINSELECTION, 0);
    let _undo = Undo::begin(editor);
    let mut delta = 0;
    for (row, target) in targets.into_iter().enumerate() {
        let start = target
            .range
            .start
            .checked_add_signed(delta)
            .expect("ordered column target");
        let end = target
            .range
            .end
            .checked_add_signed(delta)
            .expect("ordered column target");
        let number;
        let text = match output {
            Output::Text(text) => text.as_str(),
            Output::Numbers(numbers) => {
                number = numbers
                    .base
                    .format(numbers.value(row) as i64, width, numbers.padding);
                number.as_str()
            }
        };
        replacement.clear();
        replacement.resize(target.padding, b' ');
        replacement.extend_from_slice(text.as_bytes());
        send(editor, SCI_SETTARGETRANGE, start, end as isize);
        let bytes = if replacement.is_empty() {
            c"".as_ptr() as isize
        } else {
            replacement.as_ptr() as isize
        };
        let written = send(editor, SCI_REPLACETARGET, replacement.len(), bytes);
        if written != replacement.len() as isize {
            return Err(io::Error::other("Could not apply a column edit."));
        }
        delta += written - target.range.len() as isize;
        if let Some(selection) = target.selection {
            let left = start + target.padding;
            let right = left + text.len();
            selected[selection.index] = if selection.backward {
                (right, left)
            } else {
                (left, right)
            };
        }
    }
    if multi {
        restore_selections(editor, &selected, main);
    }
    send(editor, SCI_SCROLLCARET, 0, 0);
    Ok(())
}

fn checked_length(length: Option<usize>) -> io::Result<usize> {
    length
        .filter(|&value| isize::try_from(value).is_ok())
        .ok_or_else(|| io::Error::other("The column edit would exceed the document size limit."))
}

fn restore_selections(editor: HWND, selections: &[(usize, usize)], main: usize) {
    if position(editor, SCI_GETSELECTIONS, 0) == selections.len() {
        for (index, &(anchor, caret)) in selections.iter().enumerate() {
            send(editor, SCI_SETSELECTIONNANCHOR, index, anchor as isize);
            send(editor, SCI_SETSELECTIONNCARET, index, caret as isize);
            send(editor, SCI_SETSELECTIONNANCHORVIRTUALSPACE, index, 0);
            send(editor, SCI_SETSELECTIONNCARETVIRTUALSPACE, index, 0);
        }
    } else {
        send(editor, SCI_CLEARSELECTIONS, 0, 0);
        for (index, &(anchor, caret)) in selections.iter().enumerate() {
            let message = if index == 0 {
                SCI_SETSELECTION
            } else {
                SCI_ADDSELECTION
            };
            send(editor, message, caret, anchor as isize);
        }
    }
    send(editor, SCI_SETMAINSELECTION, main, 0);
}

fn send(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(hwnd, message, wparam, lparam) }
}

fn position(hwnd: HWND, message: u32, wparam: usize) -> usize {
    send(hwnd, message, wparam, 0).max(0) as usize
}

struct Undo(HWND);

impl Undo {
    fn begin(editor: HWND) -> Self {
        send(editor, SCI_BEGINUNDOACTION, 0, 0);
        Self(editor)
    }
}

impl Drop for Undo {
    fn drop(&mut self) {
        send(self.0, SCI_ENDUNDOACTION, 0, 0);
    }
}

fn dialog_output(dialog: HWND) -> Result<Output, (i32, &'static str)> {
    if checked(dialog, TEXT_MODE) {
        let text = field_text(dialog, TEXT, TEXT_LIMIT)
            .filter(|text| !text.is_empty() && !text.contains(['\r', '\n']))
            .ok_or((TEXT, "Enter a single line of text."))?;
        return Ok(Output::Text(text));
    }
    let base = selected_base(dialog);
    let number = |field| {
        field_text(dialog, field, NUMERIC_LIMIT)
            .and_then(|text| base.parse(&text))
            .ok_or((
                field,
                "Enter a valid signed 64-bit number in the selected base.",
            ))
    };
    let initial = number(INITIAL)?;
    let increment = number(INCREMENT)?;
    let repeat = u64::try_from(number(REPEAT)?)
        .map_err(|_| (REPEAT, "Repeat must be zero or a positive number."))?
        .max(1);
    let padding = match combo_selection(dialog, PADDING) {
        1 => Padding::Zeros,
        2 => Padding::Spaces,
        _ => Padding::None,
    };
    Ok(Output::Numbers(Numbers {
        initial,
        increment,
        repeat,
        base,
        padding,
    }))
}

fn selected_base(dialog: HWND) -> Base {
    if checked(dialog, HEXADECIMAL) {
        if combo_selection(dialog, HEX_CASE) == 1 {
            Base::HexUpper
        } else {
            Base::HexLower
        }
    } else if checked(dialog, OCTAL) {
        Base::Octal
    } else if checked(dialog, BINARY) {
        Base::Binary
    } else {
        Base::Decimal
    }
}

fn change_base(dialog: HWND) {
    let new = selected_base(dialog);
    let previous = unsafe { SetWindowLongPtrW(dialog, GWLP_USERDATA, new as _) } as u16;
    let old = match previous {
        value if value == Base::Octal as u16 => Base::Octal,
        value if value == Base::HexLower as u16 => Base::HexLower,
        value if value == Base::HexUpper as u16 => Base::HexUpper,
        value if value == Base::Binary as u16 => Base::Binary,
        _ => Base::Decimal,
    };
    for field in [INITIAL, INCREMENT, REPEAT] {
        if let Some(text) = field_text(dialog, field, NUMERIC_LIMIT)
            && !text.is_empty()
            && let Some(value) = old.parse(&text)
        {
            set_text(dialog, field, &new.format(value, 0, Padding::None));
        }
    }
}

fn checked(dialog: HWND, control: i32) -> bool {
    unsafe { IsDlgButtonChecked(dialog, control) == BST_CHECKED }
}

fn combo_selection(dialog: HWND, control: i32) -> isize {
    send(unsafe { GetDlgItem(dialog, control) }, CB_GETCURSEL, 0, 0)
}

fn field_text(dialog: HWND, control: i32, limit: usize) -> Option<String> {
    let mut buffer = vec![0; limit + 2];
    let written =
        unsafe { GetDlgItemTextW(dialog, control, buffer.as_mut_ptr(), buffer.len() as i32) }
            as usize;
    if written > limit {
        return None;
    }
    String::from_utf16(&buffer[..written]).ok()
}

fn set_text(dialog: HWND, control: i32, text: &str) {
    let text: Vec<_> = text.encode_utf16().chain([0]).collect();
    unsafe { SetDlgItemTextW(dialog, control, text.as_ptr()) };
}

#[repr(C, align(4))]
struct DialogTemplate {
    header: DLGTEMPLATE,
    menu: u16,
    class: u16,
    title: u16,
}

fn create_dialog(owner: HWND) -> io::Result<HWND> {
    let instance = unsafe { GetWindowLongPtrW(owner, GWLP_HINSTANCE) } as HINSTANCE;
    let template = DialogTemplate {
        header: DLGTEMPLATE {
            style: WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_CENTER as u32,
            cx: 220,
            cy: 232,
            ..Default::default()
        },
        menu: 0,
        class: 0,
        title: 0,
    };
    let dialog = unsafe {
        CreateDialogIndirectParamW(instance, &template.header, owner, Some(dialog_proc), 0)
    };
    if dialog.is_null() {
        return Err(io::Error::last_os_error());
    }
    if let Err(error) = create_controls(dialog, instance) {
        unsafe { DestroyWindow(dialog) };
        return Err(error);
    }
    unsafe {
        SetWindowTextW(dialog, w!("Column / Multi-Selection Editor"));
        CheckDlgButton(dialog, NUMBER_MODE, BST_CHECKED);
        CheckDlgButton(dialog, DECIMAL, BST_CHECKED);
    }
    send(dialog, DM_SETDEFID, IDOK as usize, 0);
    send(
        unsafe { GetDlgItem(dialog, TEXT) },
        EM_SETLIMITTEXT,
        TEXT_LIMIT,
        0,
    );
    for field in [INITIAL, INCREMENT, REPEAT] {
        send(
            unsafe { GetDlgItem(dialog, field) },
            EM_SETLIMITTEXT,
            NUMERIC_LIMIT,
            0,
        );
    }
    let padding = unsafe { GetDlgItem(dialog, PADDING) };
    for item in [w!("None"), w!("Zeros"), w!("Spaces")] {
        send(padding, CB_ADDSTRING, 0, item as isize);
    }
    send(padding, CB_SETCURSEL, 0, 0);
    let hex_case = unsafe { GetDlgItem(dialog, HEX_CASE) };
    for item in [w!("a-f"), w!("A-F")] {
        send(hex_case, CB_ADDSTRING, 0, item as isize);
    }
    send(hex_case, CB_SETCURSEL, 0, 0);
    update_controls(dialog);
    crate::dark_mode::style_dialog(dialog);
    Ok(dialog)
}

fn create_controls(dialog: HWND, instance: HINSTANCE) -> io::Result<()> {
    let label = w!("STATIC");
    let edit = w!("EDIT");
    let button = w!("BUTTON");
    let combo = w!("COMBOBOX");
    let input = WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32;
    let radio = WS_TABSTOP | BS_AUTORADIOBUTTON as u32;
    let dropdown = WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32;
    let controls = [
        (
            TEXT_MODE,
            button,
            w!("&Text to Insert"),
            radio | WS_GROUP,
            [13, 6, 124, 10],
        ),
        (
            NUMBER_MODE,
            button,
            w!("&Number to Insert"),
            radio,
            [13, 67, 194, 10],
        ),
        (
            0,
            button,
            w!(""),
            WS_GROUP | BS_GROUPBOX as u32,
            [8, 14, 124, 46],
        ),
        (TEXT, edit, w!(""), input, [20, 32, 97, 12]),
        (
            0,
            button,
            w!("Format"),
            BS_GROUPBOX as u32,
            [16, 86, 188, 44],
        ),
        (
            DECIMAL,
            button,
            w!("&Dec"),
            radio | WS_GROUP,
            [27, 99, 50, 10],
        ),
        (HEXADECIMAL, button, w!("&Hex"), radio, [110, 99, 40, 10]),
        (OCTAL, button, w!("&Oct"), radio, [27, 114, 50, 10]),
        (BINARY, button, w!("&Bin"), radio, [110, 114, 40, 10]),
        (
            HEX_CASE,
            combo,
            w!(""),
            dropdown | WS_GROUP,
            [150, 97, 40, 55],
        ),
        (0, label, w!("&Initial number:"), 0, [12, 140, 76, 10]),
        (INITIAL, edit, w!(""), input, [90, 138, 100, 12]),
        (0, label, w!("Increase b&y:"), 0, [12, 157, 76, 10]),
        (INCREMENT, edit, w!(""), input, [90, 155, 100, 12]),
        (0, label, w!("&Repeat:"), 0, [12, 174, 76, 10]),
        (REPEAT, edit, w!(""), input, [90, 172, 100, 12]),
        (0, label, w!("&Leading:"), 0, [12, 191, 76, 10]),
        (PADDING, combo, w!(""), dropdown, [90, 188, 100, 60]),
        (FEEDBACK, label, w!(""), 0, [8, 207, 204, 22]),
        (
            IDOK,
            button,
            w!("OK"),
            WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
            [142, 18, 70, 14],
        ),
        (
            IDCANCEL,
            button,
            w!("Cancel"),
            WS_TABSTOP | BS_PUSHBUTTON as u32,
            [142, 36, 70, 14],
        ),
    ];
    let font = unsafe { GetStockObject(DEFAULT_GUI_FONT) };
    for (id, class, title, style, [x, y, width, height]) in controls {
        let mut rect = RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };
        if unsafe { MapDialogRect(dialog, &mut rect) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let child = unsafe {
            CreateWindowExW(
                0,
                class,
                title,
                WS_CHILD | WS_VISIBLE | style,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                dialog,
                id as HMENU,
                instance,
                null_mut(),
            )
        };
        if child.is_null() {
            return Err(io::Error::last_os_error());
        }
        send(child, WM_SETFONT, font as usize, 0);
    }
    Ok(())
}

fn update_controls(dialog: HWND) {
    let text_mode = checked(dialog, TEXT_MODE);
    unsafe {
        EnableWindow(GetDlgItem(dialog, TEXT), i32::from(text_mode));
        for field in [
            INITIAL,
            INCREMENT,
            REPEAT,
            DECIMAL,
            OCTAL,
            HEXADECIMAL,
            BINARY,
            PADDING,
        ] {
            EnableWindow(GetDlgItem(dialog, field), i32::from(!text_mode));
        }
        EnableWindow(
            GetDlgItem(dialog, HEX_CASE),
            i32::from(!text_mode && checked(dialog, HEXADECIMAL)),
        );
        EnableWindow(
            GetDlgItem(dialog, IDOK),
            i32::from(!text_mode || GetWindowTextLengthW(GetDlgItem(dialog, TEXT)) != 0),
        );
    }
}

unsafe extern "system" fn dialog_proc(
    dialog: HWND,
    message: u32,
    wparam: usize,
    _: isize,
) -> isize {
    let id = i32::from(wparam as u16);
    if message == WM_CLOSE || message == WM_COMMAND && id == IDCANCEL {
        unsafe { ShowWindow(dialog, SW_HIDE) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    let notification = (wparam >> 16) as u32;
    match id {
        IDOK => unsafe {
            PostMessageW(
                GetWindow(dialog, GW_OWNER),
                WM_COMMAND,
                usize::from(APPLY_COLUMN_EDITOR),
                0,
            );
        },
        TEXT_MODE | NUMBER_MODE => {
            update_controls(dialog);
            let field = if id == TEXT_MODE { TEXT } else { INITIAL };
            unsafe { SetFocus(GetDlgItem(dialog, field)) };
        }
        TEXT => update_controls(dialog),
        DECIMAL | OCTAL | HEXADECIMAL | BINARY => {
            change_base(dialog);
            update_controls(dialog);
        }
        HEX_CASE if notification == CBN_SELCHANGE => change_base(dialog),
        _ => return 0,
    }
    1
}
