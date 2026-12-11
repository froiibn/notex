//! Shared dialog template builder and layout metrics for app-owned dialogs.
//!
//! Every dialog declares the standard dialog font in its template, so one
//! dialog unit means the same distance in every popup. Positions are given in
//! dialog units; `rust-port/UI_DESIGN.md` defines the rules these values encode.
use std::{io, ptr::null};

use windows_sys::{
    Win32::{
        Foundation::{HINSTANCE, HWND, RECT},
        Graphics::Gdi::{DEFAULT_GUI_FONT, GetStockObject},
        UI::WindowsAndMessaging::*,
    },
    core::PCWSTR,
};

/// Distance from the dialog edge to its content.
pub const MARGIN: u16 = 8;
/// Between controls that belong together.
pub const GAP: u16 = 4;
/// Between groups of controls.
pub const SECTION: u16 = 8;
/// Buttons, single-line inputs and closed combo boxes share one height.
pub const CONTROL_HEIGHT: u16 = 14;
/// Command buttons. Wider labels grow the width, never the height.
pub const BUTTON_WIDTH: u16 = 50;
pub const BUTTON_HEIGHT: u16 = CONTROL_HEIGHT;
pub const FIELD_HEIGHT: u16 = CONTROL_HEIGHT;
pub const LABEL_HEIGHT: u16 = 10;
pub const CHECK_HEIGHT: u16 = 12;
/// A label beside a field starts this far below the field's top edge.
pub const LABEL_DROP: u16 = 2;

pub const BUTTON: u16 = 0x80;
pub const EDIT: u16 = 0x81;
pub const STATIC: u16 = 0x82;
pub const LIST_BOX: u16 = 0x83;
pub const COMBO_BOX: u16 = 0x85;
/// Labels and other controls that are never addressed by ID.
pub const NO_ID: u16 = u16::MAX;

pub const VISIBLE: u32 = WS_CHILD | WS_VISIBLE;
pub const TAB_STOP: u32 = VISIBLE | WS_TABSTOP;
pub const PUSH: u32 = TAB_STOP | BS_PUSHBUTTON as u32;
pub const DEFAULT_PUSH: u32 = TAB_STOP | BS_DEFPUSHBUTTON as u32;
pub const CHECK: u32 = TAB_STOP | BS_AUTOCHECKBOX as u32;
pub const RADIO: u32 = VISIBLE | BS_AUTORADIOBUTTON as u32;
pub const TEXT_FIELD: u32 = TAB_STOP | WS_BORDER | ES_AUTOHSCROLL as u32;
pub const NUMBER_FIELD: u32 = TEXT_FIELD | ES_NUMBER as u32;
pub const DROP_LIST: u32 = TAB_STOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32;

const FRAME: u32 = WS_POPUP | WS_CAPTION | WS_SYSMENU | (DS_CENTER | DS_SETFONT) as u32;

/// An in-memory `DLGTEMPLATE` in the standard dialog font.
pub struct Template {
    words: Vec<u16>,
}

impl Template {
    /// A modal dialog: fixed frame, centered on its owner.
    pub fn modal(title: &str, size: [u16; 2], rtl: bool) -> Self {
        Self::with_style(title, size, FRAME | DS_MODALFRAME as u32, rtl)
    }

    /// A modeless tool window that stays open beside the document.
    pub fn modeless(title: &str, size: [u16; 2], rtl: bool) -> Self {
        Self::with_style(title, size, FRAME, rtl)
    }

    /// A dialog the user can resize; the owner lays out its controls.
    pub fn resizable(title: &str, size: [u16; 2], rtl: bool) -> Self {
        Self::with_style(title, size, FRAME | WS_THICKFRAME, rtl)
    }

    pub fn with_style(title: &str, [width, height]: [u16; 2], style: u32, rtl: bool) -> Self {
        let style = style | DS_SETFONT as u32;
        let extended = if rtl { WS_EX_LAYOUTRTL | WS_EX_RTLREADING } else { 0 };
        let mut words = vec![
            style as u16,
            (style >> 16) as u16,
            extended as u16,
            (extended >> 16) as u16,
            0, // control count, maintained by `control`
            0,
            0,
            width,
            height,
            0, // no menu
            0, // standard dialog class
        ];
        wide(&mut words, title);
        words.push(crate::ui_design::DIALOG_PT.into());
        wide(&mut words, crate::ui_design::FONT_FAMILY);
        Self { words }
    }

    /// Adds a control of a predefined class (`BUTTON`, `EDIT`, ...).
    pub fn control(&mut self, id: u16, class: u16, style: u32, bounds: [u16; 4], text: &str) -> &mut Self {
        self.begin(style, bounds, id);
        self.words.extend([u16::MAX, class]);
        self.end(text)
    }

    /// Adds a control of a registered window class such as `SysListView32`.
    pub fn named(&mut self, id: u16, class: &str, style: u32, bounds: [u16; 4], text: &str) -> &mut Self {
        self.begin(style, bounds, id);
        wide(&mut self.words, class);
        self.end(text)
    }

    /// The command row: buttons right-aligned on the bottom margin in the
    /// order given, the first one being the default action.
    pub fn commands(&mut self, size: [u16; 2], buttons: &[(u16, &str)]) -> &mut Self {
        let widths = vec![BUTTON_WIDTH; buttons.len()];
        self.sized_commands(size, buttons, &widths)
    }

    /// The command row with explicit widths for labels that need more room.
    pub fn sized_commands(&mut self, size: [u16; 2], buttons: &[(u16, &str)], widths: &[u16]) -> &mut Self {
        let bounds = command_row(size, widths);
        for (index, (&(id, label), bounds)) in buttons.iter().zip(bounds).enumerate() {
            self.control(id, BUTTON, if index == 0 { DEFAULT_PUSH } else { PUSH }, bounds, label);
        }
        self
    }

    pub fn finish(self) -> Vec<u32> {
        // The dialog manager reads the template as DWORD-aligned memory.
        self.words
            .chunks(2)
            .map(|pair| u32::from(pair[0]) | (u32::from(*pair.get(1).unwrap_or(&0)) << 16))
            .collect()
    }

    fn begin(&mut self, style: u32, bounds: [u16; 4], id: u16) {
        if !self.words.len().is_multiple_of(2) {
            self.words.push(0);
        }
        self.words[4] += 1;
        self.words.extend([style as u16, (style >> 16) as u16, 0, 0]);
        self.words.extend(bounds);
        self.words.push(id);
    }

    fn end(&mut self, text: &str) -> &mut Self {
        wide(&mut self.words, text);
        self.words.push(0); // no creation data
        self
    }
}

/// Top edge of the command row for a dialog of the given height.
pub const fn command_top(height: u16) -> u16 {
    height - MARGIN - BUTTON_HEIGHT
}

/// Bounds of right-aligned command buttons of the given widths.
pub fn command_row([width, height]: [u16; 2], widths: &[u16]) -> Vec<[u16; 4]> {
    let total: u16 = widths.iter().sum::<u16>() + GAP * widths.len().saturating_sub(1) as u16;
    let mut x = width.saturating_sub(MARGIN + total);
    let y = command_top(height);
    widths
        .iter()
        .map(|&button| {
            let bounds = [x, y, button, BUTTON_HEIGHT];
            x += button + GAP;
            bounds
        })
        .collect()
}

/// A control created after the dialog exists: ID, class, text, style and
/// bounds in dialog units.
pub type Control<Id = u16> = (Id, PCWSTR, PCWSTR, u32, [i32; 4]);

/// Creates controls on a dialog built from a template without items. Used by
/// dialogs that show, hide or move controls while they are open.
pub fn add_controls<Id: Copy + Into<i32>>(dialog: HWND, instance: HINSTANCE, controls: &[Control<Id>]) -> io::Result<()> {
    for &control in controls {
        add_control(dialog, instance, control)?;
    }
    Ok(())
}

pub fn add_control<Id: Into<i32>>(dialog: HWND, instance: HINSTANCE, (id, class, text, style, bounds): Control<Id>) -> io::Result<HWND> {
    let rect = map(dialog, bounds)?;
    // The dialog manager gives a bordered template control a client edge. A
    // control created directly keeps `WS_BORDER`, which an edit control turns
    // into a border drawn inside its client area that the skin cannot frame.
    let (style, edge) = if style & WS_BORDER != 0 { (style & !WS_BORDER, WS_EX_CLIENTEDGE) } else { (style, 0) };
    let child = unsafe {
        CreateWindowExW(
            edge,
            class,
            text,
            WS_CHILD | WS_VISIBLE | style,
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            dialog,
            id.into() as usize as HMENU,
            instance,
            null(),
        )
    };
    if child.is_null() {
        return Err(io::Error::last_os_error());
    }
    // `dark_mode::style_dialog` replaces this with the dialog font.
    unsafe { SendMessageW(child, WM_SETFONT, GetStockObject(DEFAULT_GUI_FONT) as usize, 0) };
    Ok(child)
}

/// Converts bounds in dialog units to client pixels of `dialog`.
pub fn map(dialog: HWND, [x, y, width, height]: [i32; 4]) -> io::Result<RECT> {
    let mut rect = RECT { left: x, top: y, right: x + width, bottom: y + height };
    if unsafe { MapDialogRect(dialog, &mut rect) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(rect)
}

fn wide(words: &mut Vec<u16>, text: &str) {
    words.extend(text.encode_utf16().chain([0]));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null_mut;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

    unsafe extern "system" fn procedure(_: HWND, _: u32, _: usize, _: isize) -> isize {
        0
    }

    #[test]
    fn command_rows_end_on_the_margins_in_reading_order() {
        let row = command_row([200, 100], &[BUTTON_WIDTH, 64]);
        assert_eq!(row[1][0] + row[1][2], 200 - MARGIN);
        assert_eq!(row[0][0] + row[0][2] + GAP, row[1][0]);
        assert!(row.iter().all(|bounds| bounds[1] + bounds[3] == 100 - MARGIN));
    }

    #[test]
    fn templates_create_real_dialogs_with_ids_classes_default_and_rtl() {
        for rtl in [false, true] {
            let size = [180, 70];
            let mut template = Template::modal("Layout", size, rtl);
            template
                .control(NO_ID, STATIC, VISIBLE, [MARGIN, MARGIN, 100, LABEL_HEIGHT], "&Name")
                .control(1000, EDIT, TEXT_FIELD, [MARGIN, 20, 164, FIELD_HEIGHT], "")
                .named(1001, "SysListView32", TAB_STOP, [MARGIN, 36, 164, 8], "")
                .commands(size, &[(IDOK as u16, "OK"), (IDCANCEL as u16, "Cancel")]);
            let data = template.finish();
            unsafe {
                let dialog = CreateDialogIndirectParamW(
                    GetModuleHandleW(null()),
                    data.as_ptr().cast(),
                    null_mut(),
                    Some(procedure),
                    0,
                );
                assert!(!dialog.is_null());
                for id in [1000, 1001, IDOK, IDCANCEL] {
                    assert!(!GetDlgItem(dialog, id).is_null(), "control {id}");
                }
                assert_eq!(SendMessageW(dialog, DM_GETDEFID, 0, 0) as u16, IDOK as u16);
                assert_eq!(GetWindowLongW(dialog, GWL_EXSTYLE) as u32 & WS_EX_LAYOUTRTL != 0, rtl);
                // Both command buttons have the standard size in this dialog's units.
                let expected = map(dialog, [0, 0, BUTTON_WIDTH.into(), BUTTON_HEIGHT.into()]).unwrap();
                for id in [IDOK, IDCANCEL] {
                    let mut bounds = RECT::default();
                    GetWindowRect(GetDlgItem(dialog, id), &mut bounds);
                    assert_eq!(
                        (bounds.right - bounds.left, bounds.bottom - bounds.top),
                        (expected.right, expected.bottom)
                    );
                }
                let extra = add_control(dialog, GetModuleHandleW(null()), (
                    1002,
                    windows_sys::w!("BUTTON"),
                    windows_sys::w!("Later"),
                    PUSH & !VISIBLE,
                    [8, 8, 50, 14],
                ))
                .unwrap();
                assert_eq!(GetDlgItem(dialog, 1002), extra);
                DestroyWindow(dialog);
            }
        }
    }
}
