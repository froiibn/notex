//! `ScintillaWin::WndProc`: the messages of Windows, those of edit controls, and the
//! messages of Scintilla that depend on the platform.

use std::ffi::c_char;
use std::ptr;

use windows_sys::Win32::UI::Controls::{
    EM_CANUNDO, EM_EMPTYUNDOBUFFER, EM_GETFIRSTVISIBLELINE, EM_GETLINECOUNT, EM_GETSEL, EM_LINEFROMCHAR, EM_LINEINDEX, EM_LINESCROLL, EM_REPLACESEL,
    EM_SCROLLCARET, EM_SETREADONLY, EM_SETSEL, WM_MOUSELEAVE,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::timers::{SC_WIN_IDLE, SC_WORK_IDLE};
use super::{direct_function, direct_status_function, ScintillaWin};
use crate::sci::document::regex::exception_message;
use crate::sci::edit_model::bidirectional;
use crate::sci::editor::{EditorResult, Message};
use crate::sci::scintilla_types::Technology;
use crate::sci::selection::SelTypes;
use crate::sci::win32::dpi::dpi_for_window;
use crate::sci::Position;

// Messages of rich edit controls
const EM_CANPASTE: u32 = WM_USER + 50;
const EM_EXGETSEL: u32 = WM_USER + 52;
const EM_EXLINEFROMCHAR: u32 = WM_USER + 54;
const EM_EXSETSEL: u32 = WM_USER + 55;
const EM_FORMATRANGE: u32 = WM_USER + 57;
const EM_GETSELTEXT: u32 = WM_USER + 62;
const EM_HIDESELECTION: u32 = WM_USER + 63;
const EM_GETTEXTRANGE: u32 = WM_USER + 75;
const EM_FINDTEXTEX: u32 = WM_USER + 79;

/// `CHARRANGE` of rich edit controls.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharRange {
    pub min: i32,
    pub max: i32,
}

/// `SciMessageFromEM`: the message of Scintilla for one of an edit control.
const fn message_from_em(message: u32) -> Message {
    match message {
        EM_CANPASTE => Message::CanPaste,
        EM_CANUNDO => Message::CanUndo,
        EM_EMPTYUNDOBUFFER => Message::EmptyUndoBuffer,
        EM_FINDTEXTEX => Message::FindText,
        EM_FORMATRANGE => Message::FormatRange,
        EM_GETFIRSTVISIBLELINE => Message::GetFirstVisibleLine,
        EM_GETLINECOUNT => Message::GetLineCount,
        EM_GETSELTEXT => Message::GetSelText,
        EM_GETTEXTRANGE => Message::GetTextRange,
        EM_HIDESELECTION => Message::HideSelection,
        EM_LINEINDEX => Message::PositionFromLine,
        EM_LINESCROLL => Message::LineScroll,
        EM_REPLACESEL => Message::ReplaceSel,
        EM_SCROLLCARET => Message::ScrollCaret,
        EM_SETREADONLY => Message::SetReadOnly,
        WM_CLEAR => Message::Clear,
        WM_COPY => Message::Copy,
        WM_CUT => Message::Cut,
        WM_SETTEXT => Message::SetText,
        WM_PASTE => Message::Paste,
        WM_UNDO => Message::Undo,
        _ => Message(message as i32),
    }
}

const fn low_word(value: usize) -> u32 {
    (value & 0xffff) as u32
}

impl ScintillaWin {
    /// `DefWndProc`, and `DefWindowProc` for this window.
    pub(super) fn def_window_proc(&self, message: u32, w_param: usize, l_param: isize) -> isize {
        unsafe { super::system::def_window_proc(self.main_hwnd(), message, w_param, l_param) }
    }

    /// `WndProc`: an error becomes the status of the editor, and the result is 0.
    ///
    /// # Safety
    /// The parameters are as the message asks for.
    pub(super) unsafe fn wnd_proc(&self, message: Message, w_param: usize, l_param: isize) -> isize {
        // SAFETY: the caller's promise.
        unsafe { self.dispatch(message.0 as u32, w_param, l_param) }.unwrap_or_else(|error| {
            self.base.error_status.set(error.status());
            0
        })
    }

    /// # Safety
    /// As for `wnd_proc`.
    unsafe fn dispatch(&self, message: u32, w_param: usize, l_param: isize) -> EditorResult<isize> {
        let base = &self.base;
        match message {
            WM_CREATE => {
                base.ctrl_id.set(unsafe { GetDlgCtrlID(self.main_hwnd()) });
                base.update_base_elements();
                // Get Intellimouse scroll line parameters
                self.get_mouse_parameters();
                if let Some(this) = self.me.upgrade() {
                    self.drag_and_drop.register(self.main_hwnd(), &this);
                }
            }
            WM_COMMAND => base.command(low_word(w_param) as i32)?,
            WM_PAINT => {
                self.wnd_paint();
                return Ok(0);
            }
            WM_PRINTCLIENT => {
                let hdc = ptr::with_exposed_provenance_mut(w_param);
                if !self.is_compatible_dc(hdc) {
                    return Ok(self.def_window_proc(message, w_param, l_param));
                }
                self.full_paint_dc(hdc);
            }
            WM_VSCROLL => self.scroll_message(w_param),
            WM_HSCROLL => self.horizontal_scroll_message(w_param),
            WM_SIZE => self.size_window(),
            WM_TIMER => self.timer_message(w_param),
            SC_WIN_IDLE | SC_WORK_IDLE => {
                self.idle_message(message, w_param, l_param);
                return Ok(0);
            }
            WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_MOUSEMOVE | WM_MOUSELEAVE | WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                return self.mouse_message(message, w_param, l_param);
            }
            WM_SETCURSOR if low_word(l_param as usize) == HTCLIENT => {
                self.set_cursor_message();
                return Ok(1);
            }
            WM_SYSKEYDOWN | WM_KEYDOWN | WM_KEYUP | WM_CHAR | WM_UNICHAR => return self.key_message(message, w_param, l_param),
            WM_SETTINGCHANGE => {
                if base.technology.get() != Technology::Default {
                    self.update_rendering_params(true);
                }
                base.update_base_elements();
                // Get Intellimouse scroll line parameters
                self.get_mouse_parameters();
                base.invalidate_style_redraw();
            }
            WM_GETDLGCODE => return Ok((DLGC_HASSETSEL | DLGC_WANTALLKEYS) as isize),
            WM_KILLFOCUS | WM_SETFOCUS => {
                self.focus_message(message, w_param);
                return Ok(0);
            }
            WM_SYSCOLORCHANGE => {
                base.update_base_elements();
                base.invalidate_style_data();
            }
            WM_DPICHANGED => self.change_dpi((w_param >> 16) as u16 as u32),
            WM_DPICHANGED_AFTERPARENT => {
                let dpi = dpi_for_window(self.main_hwnd());
                if self.dpi.get() != dpi {
                    self.change_dpi(dpi);
                }
            }
            WM_CONTEXTMENU => return self.show_context_menu(message, w_param, l_param),
            WM_ERASEBKGND => return Ok(1), // Avoid any background erasure as whole window painted.
            WM_SETREDRAW => {
                self.def_window_proc(message, w_param, l_param);
                if w_param != 0 {
                    base.set_scroll_bars();
                    base.set_vertical_scroll_pos();
                    base.set_horizontal_scroll_pos();
                }
                return Ok(0);
            }
            WM_CAPTURECHANGED => {
                self.captured_mouse.set(false);
                return Ok(0);
            }

            // These are not handled in Scintilla and its faster to dispatch them here.
            // Also moves time out to here so profile doesn't count lots of empty message calls.
            WM_GETMINMAXINFO | WM_SETCURSOR | WM_MOVE | WM_MOUSEACTIVATE | WM_NCHITTEST | WM_NCCALCSIZE | WM_NCMOUSEMOVE | WM_NCLBUTTONDOWN
            | WM_SYSCOMMAND | WM_WINDOWPOSCHANGING => return Ok(self.def_window_proc(message, w_param, l_param)),
            WM_NCPAINT | WM_WINDOWPOSCHANGED => {
                self.window_moved();
                return Ok(self.def_window_proc(message, w_param, l_param));
            }

            WM_GETTEXTLENGTH => return Ok(self.get_text_length()),
            // SAFETY: the caller's promise, here and below.
            WM_GETTEXT => return unsafe { self.get_text(w_param, l_param) },
            WM_INPUTLANGCHANGE | WM_INPUTLANGCHANGEREQUEST | WM_IME_KEYDOWN | WM_IME_REQUEST | WM_IME_STARTCOMPOSITION | WM_IME_ENDCOMPOSITION
            | WM_IME_COMPOSITION | WM_IME_SETCONTEXT | WM_IME_NOTIFY => return unsafe { self.ime_message(message, w_param, l_param) },
            EM_LINEFROMCHAR | EM_EXLINEFROMCHAR | EM_GETSEL | EM_EXGETSEL | EM_SETSEL | EM_EXSETSEL => {
                return Ok(unsafe { self.edit_message(message, w_param, l_param) });
            }
            _ => {}
        }
        // Also for the messages above that do not return: they reach the default window
        // procedure after what is done here.
        unsafe { self.sci_message(message_from_em(message), w_param, l_param) }
    }

    fn change_dpi(&self, dpi: u32) {
        self.dpi.set(dpi);
        self.reverse_arrow_cursor.invalidate();
        self.base.invalidate_style_redraw();
    }

    /// `EditMessage`.
    ///
    /// # Safety
    /// As for `wnd_proc`.
    unsafe fn edit_message(&self, message: u32, w_param: usize, l_param: isize) -> isize {
        let base = &self.base;
        match message {
            EM_LINEFROMCHAR => {
                let position = if (w_param as Position) < 0 { base.selection_start().position() } else { w_param as Position };
                base.doc().line_from_position(position)
            }
            EM_EXLINEFROMCHAR => base.doc().line_from_position(l_param),
            EM_GETSEL => {
                let (start, end) = (base.selection_start().position(), base.selection_end().position());
                for (address, position) in [(w_param, start), (l_param as usize, end)] {
                    let destination: *mut u32 = ptr::with_exposed_provenance_mut(address);
                    if !destination.is_null() {
                        unsafe { destination.write_unaligned(position as u32) };
                    }
                }
                super::mouse::make_l_param(start as i32, end as i32)
            }
            EM_EXGETSEL => {
                let destination: *mut CharRange = ptr::with_exposed_provenance_mut(l_param as usize);
                if !destination.is_null() {
                    let range = CharRange { min: base.selection_start().position() as i32, max: base.selection_end().position() as i32 };
                    unsafe { destination.write_unaligned(range) };
                }
                0
            }
            EM_SETSEL => {
                let mut start = w_param as Position;
                let mut end = l_param;
                if start == 0 && end == -1 {
                    end = base.doc().length();
                }
                if start == -1 {
                    start = end; // Remove selection
                }
                base.set_selection(end, start);
                base.ensure_caret_visible();
                0
            }
            // EM_EXSETSEL
            _ => {
                let source: *const CharRange = ptr::with_exposed_provenance(l_param as usize);
                if source.is_null() {
                    return 0;
                }
                let range = unsafe { source.read_unaligned() };
                base.model_mut().sel.sel_type = SelTypes::Stream;
                if range == (CharRange { min: 0, max: -1 }) {
                    base.set_selection(0, base.doc().length());
                } else {
                    base.set_selection(range.min as Position, range.max as Position);
                }
                base.ensure_caret_visible();
                base.doc().line_from_position(base.selection_start().position())
            }
        }
    }

    /// `SciMessage`, and what is left to the layers below.
    ///
    /// # Safety
    /// As for `wnd_proc`.
    unsafe fn sci_message(&self, message: Message, w_param: usize, l_param: isize) -> EditorResult<isize> {
        let base = &self.base;
        match message {
            Message::GetDirectFunction => return Ok(direct_function as *const () as isize),
            Message::GetDirectStatusFunction => return Ok(direct_status_function as *const () as isize),
            Message::GetDirectPointer => return Ok(self.pointer().expose_provenance() as isize),
            Message::GetBoostRegexErrmsg => return Ok(unsafe { copy_regex_error(w_param, l_param) }),
            Message::GrabFocus => {
                unsafe { SetFocus(self.main_hwnd()) };
            }
            Message::SetTechnology => self.set_technology(Technology(w_param as i32)),
            Message::SetBidirectional => {
                let requested = w_param as i32;
                let value = if base.technology.get() == Technology::Default {
                    bidirectional::DISABLED
                } else if requested <= bidirectional::R2L {
                    requested
                } else {
                    return Ok(0);
                };
                let changed = base.model().bidirectional != value;
                if changed {
                    base.model_mut().bidirectional = value;
                    base.invalidate_style_redraw();
                }
            }
            // SAFETY: the caller's promise.
            Message::TargetAsUTF8 => return Ok(unsafe { self.target_as_utf8(ptr::with_exposed_provenance_mut(l_param as usize)) }),
            Message::EncodedFromUTF8 => {
                let utf8: *const c_char = ptr::with_exposed_provenance(w_param);
                return Ok(unsafe { self.encoded_from_utf8_message(utf8, ptr::with_exposed_provenance_mut(l_param as usize)) });
            }
            _ => return unsafe { base.base_wnd_proc(message, w_param, l_param) },
        }
        Ok(0)
    }

    fn set_technology(&self, technology: Technology) {
        let known = matches!(
            technology,
            Technology::Default | Technology::DirectWriteRetain | Technology::DirectWriteDC | Technology::DirectWrite | Technology::DirectWrite1
        );
        if !known || self.base.technology.get() == technology {
            return;
        }
        if technology == Technology::Default {
            self.base.model_mut().bidirectional = bidirectional::DISABLED;
        } else {
            if !self.targets.load() {
                // Failed to load Direct2D or DirectWrite so no effect
                return;
            }
            self.update_rendering_params(true);
        }
        self.drop_render_target();
        self.base.technology.set(technology);
        self.base.view_mut().buffered_draw = technology == Technology::Default;
        // Invalidate all cached information including layout.
        self.base.invalidate_style_redraw();
    }
}

/// `SCI_GETBOOSTREGEXERRMSG`: copies behavior of SCI_GETTEXT.
///
/// # Safety
/// `l_param` is null or has room for `w_param` bytes.
unsafe fn copy_regex_error(w_param: usize, l_param: isize) -> isize {
    let message = exception_message();
    if l_param == 0 {
        return message.len() as isize + 1;
    }
    if w_param == 0 {
        return 0;
    }
    let length = message.len().min(w_param - 1);
    // SAFETY: the caller's promise.
    unsafe {
        let destination: *mut u8 = ptr::with_exposed_provenance_mut(l_param as usize);
        ptr::copy_nonoverlapping(message.as_ptr(), destination, length);
        destination.add(length).write(0);
    }
    length as isize
}
