use std::ptr::null;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::HWND, Graphics::Gdi::InvalidateRect, UI::WindowsAndMessaging::SendMessageW,
};

use crate::{dpi, editor::Editor, navigation::BOOKMARK_MARGIN};

pub const NEXT: u16 = 43067;
pub const PREVIOUS: u16 = 43068;
pub const CLEAR: u16 = 43069;
pub const MARGIN: i32 = 3;

const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_GOTOLINE: u32 = 2024;
const SCI_GOTOPOS: u32 = 2025;
const SCI_MARKERDEFINE: u32 = 2040;
const SCI_MARKERSETFORE: u32 = 2041;
const SCI_MARKERSETBACK: u32 = 2042;
const SCI_MARKERGET: u32 = 2046;
const SCI_MARKERPREVIOUS: u32 = 2048;
const SCI_INDICSETFORE: u32 = 2082;
const SCI_GETLINECOUNT: u32 = 2154;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_EMPTYUNDOBUFFER: u32 = 2175;
const SCI_ENSUREVISIBLEENFORCEPOLICY: u32 = 2234;
const SCI_SETMARGINTYPEN: u32 = 2240;
const SCI_SETMARGINWIDTHN: u32 = 2242;
const SCI_SETMARGINMASKN: u32 = 2244;
const SCI_GETMARGINMASKN: u32 = 2245;
const SCI_SETMARGINSENSITIVEN: u32 = 2246;
const SCI_SETMARGINBACKN: u32 = 2250;
const SCI_SETMARGINS: u32 = 2252;
const SCI_GETMARGINS: u32 = 2253;
const SCI_STYLEGETBACK: u32 = 2482;
const SCI_SETCHANGEHISTORY: u32 = 2780;
const SCI_GETCHANGEHISTORY: u32 = 2781;
const SCI_GETUNDOACTIONS: u32 = 2790;
const SCI_SETUNDOSAVEPOINT: u32 = 2791;
const SCI_SETUNDODETACH: u32 = 2793;
const STYLE_LINENUMBER: usize = 33;
const SC_MARGIN_COLOUR: isize = 6;
const SC_MARK_BAR: isize = 33;
const SC_CHANGE_HISTORY_ENABLED: usize = 1;
const SC_CHANGE_HISTORY_MARKERS: usize = 2;
const SC_CHANGE_HISTORY_INDICATORS: usize = 4;
const MARKER_REVERTED_TO_ORIGIN: usize = 21;
const FIRST_HISTORY_INDICATOR: usize = 36;
const HISTORY_MASK: isize = 0b1111 << MARKER_REVERTED_TO_ORIGIN;

// Native marker order: reverted to origin, saved, modified, reverted to
// modified. These are the original default COLORREF values.
const COLORS: [isize; 4] = [0xbf_a0_40, 0x00_a0_00, 0x00_80_ff, 0x00_c0_a0];

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Mode {
    Off,
    #[default]
    Margin,
    Indicators,
    Both,
}

impl Mode {
    fn flags(self) -> usize {
        // Tracking is document state. Keep it active when a view hides its
        // marks so presentation can be restored without emptying Undo.
        SC_CHANGE_HISTORY_ENABLED
            | match self {
                Self::Off => 0,
                Self::Margin => SC_CHANGE_HISTORY_MARKERS,
                Self::Indicators => SC_CHANGE_HISTORY_INDICATORS,
                Self::Both => SC_CHANGE_HISTORY_MARKERS | SC_CHANGE_HISTORY_INDICATORS,
            }
    }
}

pub fn configure(editor: &Editor, mode: Mode) {
    let view = View(editor.hwnd());
    let flags = mode.flags();
    let show_margin = flags & SC_CHANGE_HISTORY_MARKERS != 0;
    let margin = MARGIN as usize;
    if view.get(SCI_GETMARGINS, 0) <= MARGIN as isize {
        view.send(SCI_SETMARGINS, margin + 1, 0);
    }
    let bookmarks = BOOKMARK_MARGIN as usize;
    let bookmark_mask = view.get(SCI_GETMARGINMASKN, bookmarks);
    view.send(SCI_SETMARGINMASKN, bookmarks, bookmark_mask & !HISTORY_MASK);
    view.send(SCI_SETMARGINTYPEN, margin, SC_MARGIN_COLOUR);
    view.send(
        SCI_SETMARGINBACKN,
        margin,
        view.get(SCI_STYLEGETBACK, STYLE_LINENUMBER),
    );
    view.send(SCI_SETMARGINMASKN, margin, HISTORY_MASK);
    view.send(SCI_SETMARGINSENSITIVEN, margin, show_margin.into());
    let width = if show_margin {
        dpi::scale(9, dpi::window_dpi(view.0))
    } else {
        0
    };
    view.send(SCI_SETMARGINWIDTHN, margin, width as isize);
    for (offset, color) in COLORS.into_iter().enumerate() {
        let marker = MARKER_REVERTED_TO_ORIGIN + offset;
        view.send(SCI_MARKERDEFINE, marker, SC_MARK_BAR);
        view.send(SCI_MARKERSETFORE, marker, color);
        view.send(SCI_MARKERSETBACK, marker, color);
        let indicator = FIRST_HISTORY_INDICATOR + 2 * offset;
        view.send(SCI_INDICSETFORE, indicator, color);
        view.send(SCI_INDICSETFORE, indicator + 1, color);
    }
    view.send(SCI_SETCHANGEHISTORY, flags, 0);
    view.redraw();
}

/// Begin a fresh baseline after a complete load/reload. The caller has
/// already installed text and emptied undo; this never alters either.
pub fn reset_document(editor: &Editor) {
    View(editor.hwnd()).reset_document();
}

pub fn is_command(id: u16) -> bool {
    matches!(id, NEXT | PREVIOUS | CLEAR)
}

pub fn handle_command(editor: &Editor, id: u16) -> bool {
    if !is_command(id) {
        return false;
    }
    let view = View(editor.hwnd());
    view.handle_command(id, id == CLEAR && editor.is_modified());
    true
}

#[derive(Clone, Copy)]
struct View(HWND);

impl View {
    fn reset_document(self) {
        if self.get(SCI_GETUNDOACTIONS, 0) != 0 {
            return;
        }
        let flags = self.flags() | SC_CHANGE_HISTORY_ENABLED;
        self.send(SCI_SETCHANGEHISTORY, 0, 0);
        self.send(SCI_SETCHANGEHISTORY, flags, 0);
        self.redraw();
    }

    fn handle_command(self, id: u16, dirty: bool) {
        let flags = self.flags();
        if flags & (SC_CHANGE_HISTORY_MARKERS | SC_CHANGE_HISTORY_INDICATORS) == 0 {
            return;
        }
        if id == CLEAR {
            let caret = self.get(SCI_GETCURRENTPOS, 0).max(0) as usize;
            self.send(SCI_EMPTYUNDOBUFFER, 0, 0);
            self.send(SCI_SETUNDODETACH, usize::MAX, 0);
            if dirty {
                // The old save point became unreachable. Keep the document dirty
                // so clearing history cannot make unsaved edits look saved.
                self.send(SCI_SETUNDOSAVEPOINT, usize::MAX, 0);
            }
            self.reset_document();
            self.send(SCI_GOTOPOS, caret, 0);
            return;
        }
        // Scintilla exposes computed history markers only when its marker flag
        // is set. Indicators-only views can still navigate using the same data.
        let queried = flags | SC_CHANGE_HISTORY_MARKERS;
        if queried != flags {
            self.send(SCI_SETCHANGEHISTORY, queried, 0);
        }
        let target = self.changed_block(id == NEXT);
        if queried != flags {
            self.send(SCI_SETCHANGEHISTORY, flags, 0);
        }
        if let Some(line) = target {
            self.go_to(line);
        }
    }
}

pub fn margin_click(editor: &Editor, margin: i32, position: isize, modifiers: i32) -> bool {
    if margin != MARGIN || position < 0 || modifiers != 0 {
        return false;
    }
    let view = View(editor.hwnd());
    if view.flags() & SC_CHANGE_HISTORY_MARKERS == 0 {
        return false;
    }
    let line = view.get(SCI_LINEFROMPOSITION, position as usize);
    if line < 0 || !view.changed(line as usize) {
        return false;
    }
    view.go_to(line as usize);
    true
}

impl View {
    fn flags(self) -> usize {
        self.get(SCI_GETCHANGEHISTORY, 0) as usize
    }

    fn changed(self, line: usize) -> bool {
        self.get(SCI_MARKERGET, line) & HISTORY_MASK != 0
    }

    fn changed_block(self, forward: bool) -> Option<usize> {
        let count = self.get(SCI_GETLINECOUNT, 0).max(1) as usize;
        let position = self.get(SCI_GETCURRENTPOS, 0).max(0) as usize;
        let current = (self.get(SCI_LINEFROMPOSITION, position).max(0) as usize).min(count - 1);
        if forward {
            (current..count)
                .skip_while(|&line| self.changed(line))
                .find(|&line| self.changed(line))
                .or_else(|| (0..=current).find(|&line| self.changed(line)))
        } else {
            let before_block = (0..=current).rev().find(|&line| !self.changed(line));
            before_block
                .and_then(|line| self.previous(line))
                .or_else(|| self.previous(count - 1))
        }
    }

    fn previous(self, line: usize) -> Option<usize> {
        usize::try_from(self.send(SCI_MARKERPREVIOUS, line, HISTORY_MASK)).ok()
    }

    fn go_to(self, line: usize) {
        self.send(SCI_ENSUREVISIBLEENFORCEPOLICY, line, 0);
        self.send(SCI_GOTOLINE, line, 0);
    }

    fn redraw(self) {
        unsafe { InvalidateRect(self.0, null(), 0) };
    }

    fn get(self, message: u32, wparam: usize) -> isize {
        self.send(message, wparam, 0)
    }

    fn send(self, message: u32, wparam: usize, lparam: isize) -> isize {
        unsafe { SendMessageW(self.0, message, wparam, lparam) }
    }
}

#[cfg(test)]
#[test]
fn clear_preserves_dirty_content_and_collapses_at_original_caret() {
    use crate::unicode_search::tests::{set_text, with_native_window};

    const SCI_ADDTEXT: u32 = 2001;
    const SCI_GETLENGTH: u32 = 2006;
    const SCI_GETANCHOR: u32 = 2009;
    const SCI_CANUNDO: u32 = 2174;
    const SCI_GETMODIFY: u32 = 2159;
    const SCI_SETSEL: u32 = 2160;
    const SCI_SETSAVEPOINT: u32 = 2014;
    with_native_window(|window| {
        set_text(window, b"foo\nbar");
        let view = View(window);
        view.send(SCI_EMPTYUNDOBUFFER, 0, 0);
        view.send(SCI_SETCHANGEHISTORY, Mode::Both.flags(), 0);
        view.send(SCI_SETSAVEPOINT, 0, 0);
        view.send(SCI_GOTOPOS, 7, 0);
        view.send(SCI_ADDTEXT, 1, c"!".as_ptr() as isize);
        view.send(SCI_SETSEL, 7, 2);
        assert_ne!(view.get(SCI_GETMODIFY, 0), 0);
        assert_ne!(view.get(SCI_CANUNDO, 0), 0);
        view.handle_command(CLEAR, true);
        assert_eq!(view.get(SCI_GETCURRENTPOS, 0), 2);
        assert_eq!(view.get(SCI_GETANCHOR, 0), 2);
        assert_eq!(view.get(SCI_GETLENGTH, 0), 8);
        assert_eq!(view.get(SCI_CANUNDO, 0), 0);
        assert_ne!(view.get(SCI_GETMODIFY, 0), 0);
        assert_eq!(view.flags(), Mode::Both.flags());
        assert!(!view.changed(1));
    });
}
