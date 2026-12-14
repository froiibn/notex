//! The keyboard, the focus and the system caret, which is there for the input method and
//! for programs that follow the caret.

use std::ptr;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_MENU, VK_SHIFT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateCaret, DestroyCaret, HideCaret, IsChild, SetCaretPos, ShowCaret, UNICODE_NOCHAR, WM_CHAR, WM_KEYDOWN, WM_KILLFOCUS, WM_SETFOCUS, WM_SYSKEYDOWN,
    WM_UNICHAR,
};

use super::encoding::{string_encode, utf16_characters};
use super::input_method::ImContext;
use super::mouse::keyboard_is_key_down;
use super::ScintillaWin;
use crate::scintilla_windows_input_tables::notex_windows_visual_character;
use crate::scintilla_windows_policy::{notex_windows_numeric_keypad, notex_windows_translate_key};
use crate::sci::editor::EditorResult;
use crate::sci::geometry::trunc_i32;
use crate::sci::key_map::key_mod;
use crate::sci::scintilla_types::{CharacterSource, Technology};
use crate::sci::uni_conversion::utf16_from_utf32_character;

impl ScintillaWin {
    /// `KeyMessage`.
    pub(super) fn key_message(&self, message: u32, w_param: usize, l_param: isize) -> EditorResult<isize> {
        match message {
            WM_SYSKEYDOWN | WM_KEYDOWN => {
                self.last_key_down_consumed.set(false);
                let alt_down = keyboard_is_key_down(VK_MENU);
                if alt_down && notex_windows_numeric_keypad(w_param, l_param) {
                    // Don't interpret these as they may be characters entered by number.
                    return Ok(self.def_window_proc(message, w_param, l_param));
                }
                let key = notex_windows_translate_key(w_param);
                let mut modifiers = key_mod::NORM;
                for (down, modifier) in [
                    (keyboard_is_key_down(VK_SHIFT), key_mod::SHIFT),
                    (keyboard_is_key_down(VK_CONTROL), key_mod::CTRL),
                    (alt_down, key_mod::ALT),
                ] {
                    if down {
                        modifiers |= modifier;
                    }
                }
                // The original's command already finds the key consumed while it runs
                self.base.dwell_end(false);
                let bound = self.base.kmap().find(key, modifiers) != 0;
                self.last_key_down_consumed.set(bound);
                let (result, consumed) = self.base.key_down_with_modifiers(key, modifiers)?;
                if !bound {
                    self.last_key_down_consumed.set(consumed);
                }
                if result == 0 && !self.last_key_down_consumed.get() {
                    return Ok(self.def_window_proc(message, w_param, l_param));
                }
            }
            WM_CHAR => {
                self.hide_cursor_if_preferred();
                let unit = w_param as u16;
                if notex_windows_visual_character(unit) || !self.last_key_down_consumed.get() {
                    match unit {
                        // If this is a high surrogate character, we need a second one
                        0xD800..=0xDBFF => self.last_high_surrogate_char.set(unit),
                        0xDC00..=0xDFFF => {
                            self.add_wide(&[self.last_high_surrogate_char.get(), unit], CharacterSource::DirectInput)?;
                            self.last_high_surrogate_char.set(0);
                        }
                        _ => {
                            self.add_wide(&[unit], CharacterSource::DirectInput)?;
                            self.last_high_surrogate_char.set(0);
                        }
                    }
                }
            }
            WM_UNICHAR => {
                if w_param == UNICODE_NOCHAR as usize || self.last_key_down_consumed.get() {
                    return Ok(1);
                }
                let (units, length) = utf16_from_utf32_character(w_param as u32);
                self.add_wide(&units[..length], CharacterSource::DirectInput)?;
            }
            // WM_KEYUP
            _ => return Ok(self.def_window_proc(message, w_param, l_param)),
        }
        Ok(0)
    }

    /// `AddWString`: type a text, one character at a time.
    pub(super) fn add_wide(&self, wide: &[u16], char_source: CharacterSource) -> EditorResult {
        let code_page = self.code_page_of_document();
        for character in utf16_characters(wide) {
            self.base.insert_character(&string_encode(character, code_page), char_source)?;
        }
        Ok(())
    }

    /// `FocusMessage`.
    pub(super) fn focus_message(&self, message: u32, w_param: usize) {
        match message {
            WM_KILLFOCUS => {
                let other: HWND = ptr::with_exposed_provenance_mut(w_param);
                let call_tip = self.base.ct().w_call_tip.get_id();
                if other.is_null() || (unsafe { IsChild(self.main_hwnd(), other) } == 0 && other != call_tip) {
                    self.base.set_focus_state(false);
                    self.destroy_system_caret();
                }
                // Explicitly complete any IME composition
                if let Some(imc) = ImContext::new(self.main_hwnd()) {
                    imc.notify(true);
                }
            }
            WM_SETFOCUS => {
                self.base.set_focus_state(true);
                self.destroy_system_caret();
                self.create_system_caret();
            }
            _ => {}
        }
    }

    /// The override of `UpdateSystemCaret`.
    pub(super) fn move_system_caret(&self) {
        if !self.base.model().has_focus || self.base.doc().tentative_active() {
            // ongoing inline mode IME composition, don't inform IME of system caret position.
            // fix candidate window for Google Japanese IME moved on typing on Win7.
            return;
        }
        if self.has_caret_size_changed() {
            self.destroy_system_caret();
            self.create_system_caret();
        }
        let pos = self.base.point_main_caret();
        unsafe { SetCaretPos(trunc_i32(pos.x), trunc_i32(pos.y)) };
    }

    /// The width of the caret and the height of a line, which the system caret follows.
    fn caret_size(&self) -> (i32, i32) {
        let vs = self.base.vs();
        (vs.caret.width, vs.line_height)
    }

    /// `HasCaretSizeChanged`.
    fn has_caret_size_changed(&self) -> bool {
        let (width, height) = self.caret_size();
        (width != 0 && self.sys_caret_width.get() != width) || (height != 0 && self.sys_caret_height.get() != height)
    }

    /// `CreateSystemCaret`: a caret that cannot be seen, as its bitmap changes no pixel.
    fn create_system_caret(&self) {
        let (width, height) = self.caret_size();
        let width = if width == 0 { 1 } else { width };
        self.sys_caret_width.set(width);
        self.sys_caret_height.set(height);
        let bitmap_size = ((width + 15) & !15) / 8 * height;
        let bits = vec![0u8; usize::try_from(bitmap_size).unwrap_or(0)];
        unsafe {
            let bitmap = CreateBitmap(width, height, 1, 1, bits.as_ptr().cast());
            self.sys_caret_bitmap.set(bitmap);
            CreateCaret(self.main_hwnd(), bitmap, width, height);
            if self.base.technology.get() == Technology::Default {
                // System caret interferes with Direct2D drawing so only show it for GDI.
                ShowCaret(self.main_hwnd());
            }
        }
    }

    /// `DestroySystemCaret`.
    fn destroy_system_caret(&self) {
        unsafe {
            HideCaret(self.main_hwnd());
            DestroyCaret();
            let bitmap = self.sys_caret_bitmap.replace(ptr::null_mut());
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
        }
    }
}
