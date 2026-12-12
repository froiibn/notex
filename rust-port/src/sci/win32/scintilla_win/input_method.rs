//! Input methods (IME): composition in the window of the input method or inline in the
//! document, Hanja, and the text around the caret for reconversion and prediction.

use std::ffi::c_void;
use std::ptr;

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Globalization::LOCALE_IDEFAULTANSICODEPAGE;
use windows_sys::Win32::Graphics::Gdi::{DEFAULT_CHARSET, LOGFONTW};
use windows_sys::Win32::System::WindowsProgramming::MulDiv;
use windows_sys::Win32::UI::Input::Ime::{
    CANDIDATEFORM, CFS_EXCLUDE, CFS_POINT, COMPOSITIONFORM, CPS_CANCEL, CPS_COMPLETE, CS_NOMOVECARET, GCS_COMPATTR, GCS_COMPSTR, GCS_CURSORPOS, GCS_RESULTSTR,
    HIMC, IME_ESC_HANJA_MODE, IMR_DOCUMENTFEED, IMR_RECONVERTSTRING, ISC_SHOWUICOMPOSITIONWINDOW, NI_COMPOSITIONSTR, RECONVERTSTRING,
    SCS_QUERYRECONVERTSTRING,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_HANJA;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION, WM_IME_KEYDOWN, WM_IME_REQUEST, WM_IME_SETCONTEXT, WM_IME_STARTCOMPOSITION,
};

use super::encoding::{string_decode, string_encode, utf16_characters, utf16_from_utf8};
use super::{system, ScintillaWin};
use crate::scintilla_windows_input_tables::notex_windows_korean_ime;
use crate::sci::document::{DocumentError, Status, UndoGroup};
use crate::sci::edit_model::ime_interaction;
use crate::sci::editor::EditorResult;
use crate::sci::geometry::{trunc_i32, PRectangle, Point};
use crate::sci::scintilla_base::ImeIndicator;
use crate::sci::scintilla_types::{CharacterSource, FONT_SIZE_MULTIPLIER};
use crate::sci::selection::SelectionRange;
use crate::sci::uni_conversion::UTF8_MAX_BYTES;
use crate::sci::win32::{win_point_from_point, POINTS_PER_INCH};
use crate::sci::Position;

const WIDE: usize = size_of::<u16>();

/// What the exceptions of the original become.
const FAILURE: DocumentError = DocumentError::Failure(Status::FAILURE);

/// `IMContext`: the input context of a window while something is done with it.
pub(super) struct ImContext {
    hwnd: HWND,
    himc: HIMC,
}

impl Drop for ImContext {
    fn drop(&mut self) {
        unsafe { system::imm_release_context(self.hwnd, self.himc) };
    }
}

impl ImContext {
    /// None when the window has no context, as without an input method.
    pub fn new(hwnd: HWND) -> Option<Self> {
        let himc = unsafe { system::imm_get_context(hwnd) };
        (!himc.is_null()).then_some(Self { hwnd, himc })
    }

    /// The size of a part of the composition in bytes, or an error of the input method.
    fn byte_length(&self, index: u32) -> i32 {
        unsafe { system::imm_get_composition_string(self.himc, index, ptr::null_mut(), 0) }
    }

    /// `GetImeCaretPos`.
    fn caret_pos(&self) -> u32 {
        self.byte_length(GCS_CURSORPOS) as u32
    }

    /// `GetImeAttributes`. An error of the input method is a length that the original
    /// cannot allocate.
    fn attributes(&self) -> EditorResult<Vec<u8>> {
        let mut attributes = vec![0u8; usize::try_from(self.byte_length(GCS_COMPATTR)).map_err(|_| FAILURE)?];
        unsafe { system::imm_get_composition_string(self.himc, GCS_COMPATTR, attributes.as_mut_ptr().cast(), attributes.len() as u32) };
        Ok(attributes)
    }

    /// `GetCompositionStringLength`. The division is unsigned, so an error gives a huge
    /// length.
    fn composition_length(&self) -> u32 {
        (i64::from(self.byte_length(GCS_COMPSTR)) as u64 / WIDE as u64) as u32
    }

    /// `GetCompositionString`. As for the attributes, except for the error "no data".
    fn composition(&self, index: u32) -> EditorResult<Vec<u16>> {
        let mut text = vec![0u16; usize::try_from(self.byte_length(index) / WIDE as i32).map_err(|_| FAILURE)?];
        if !text.is_empty() {
            unsafe { system::imm_get_composition_string(self.himc, index, text.as_mut_ptr().cast(), (text.len() * WIDE) as u32) };
        }
        Ok(text)
    }

    fn set_composition_window(&self, pos: Point) {
        let form = COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: win_point_from_point(pos), rcArea: RECT::default() };
        unsafe { system::imm_set_composition_window(self.himc, &form) };
    }

    /// `SetCandidateWindowPos`.
    fn set_candidate_window(&self, pos: Point, rc_client: PRectangle, line_height: i32) {
        let mut form = CANDIDATEFORM { dwIndex: 0, dwStyle: CFS_EXCLUDE, ..Default::default() };
        form.ptCurrentPos.x = trunc_i32(pos.x);
        form.ptCurrentPos.y = trunc_i32(pos.y + f64::from((line_height / 4).max(4)));
        // Exclude the area of the whole caret line
        form.rcArea.top = trunc_i32(pos.y);
        form.rcArea.bottom = trunc_i32(pos.y + f64::from(line_height));
        form.rcArea.left = trunc_i32(rc_client.left);
        form.rcArea.right = trunc_i32(rc_client.right);
        unsafe { system::imm_set_candidate_window(self.himc, &form) };
    }

    fn set_composition_font(&self, font: &LOGFONTW) {
        unsafe { system::imm_set_composition_font(self.himc, font) };
    }

    /// `Notify`: end the composition with its text as the result, or without any.
    pub fn notify(&self, complete: bool) {
        unsafe { system::imm_notify_ime(self.himc, NI_COMPOSITIONSTR, if complete { CPS_COMPLETE } else { CPS_CANCEL }, 0) };
    }
}

/// `InputCodePage`: the code page of the language that is typed, 0 when it has none.
fn input_code_page() -> i32 {
    let input_lang = unsafe { system::get_keyboard_layout(0) } as usize as u16;
    let mut code_page = [0u8; 10];
    let length = unsafe { system::get_locale_info_a(input_lang.into(), LOCALE_IDEFAULTANSICODEPAGE, code_page.as_mut_ptr(), code_page.len() as i32) };
    if length == 0 {
        return 0;
    }
    // `atoi`
    code_page.iter().take_while(|digit| digit.is_ascii_digit()).fold(0i32, |value, digit| value.wrapping_mul(10).wrapping_add(i32::from(digit - b'0')))
}

/// `KoreanIME`.
fn korean_ime() -> bool {
    notex_windows_korean_ime(input_code_page())
}

/// `MapImeIndicators` for one attribute.
const fn ime_indicator(attribute: u8) -> ImeIndicator {
    // ATTR_INPUT, ATTR_TARGET_CONVERTED, ATTR_CONVERTED and ATTR_TARGET_NOTCONVERTED
    match attribute {
        0 => ImeIndicator::Input,
        1 | 3 => ImeIndicator::Target,
        2 => ImeIndicator::Converted,
        _ => ImeIndicator::Unknown,
    }
}

/// The size of `RECONVERTSTRING` followed by a text and a NUL.
fn reconvert_size(feed: &[u16]) -> usize {
    size_of::<RECONVERTSTRING>() + (feed.len() + 1) * WIDE
}

/// Puts the text behind the structure that the input method passed. False when the
/// structure tells that it has no room for it; 0 is for a caller that does not tell.
///
/// # Safety
/// `rc` has room for as many bytes as its `dwSize` says, or for the text when that is 0.
unsafe fn write_feed(rc: *mut RECONVERTSTRING, feed: &[u16]) -> bool {
    unsafe {
        let size = (&raw const (*rc).dwSize).read_unaligned() as usize;
        if size != 0 && size < reconvert_size(feed) {
            return false;
        }
        ptr::copy_nonoverlapping(feed.as_ptr().cast::<u8>(), rc.add(1).cast(), feed.len() * WIDE);
    }
    true
}

/// Fills the structure in, except for its size, with the target the same as the
/// composition.
///
/// # Safety
/// `rc` can be written to.
unsafe fn write_reconvert_string(rc: *mut RECONVERTSTRING, feed: &[u16], composition_length: u32, composition_offset: u32) {
    unsafe {
        let mut value = rc.read_unaligned();
        value.dwVersion = 0; // It should be absolutely 0.
        value.dwStrLen = feed.len() as u32;
        value.dwStrOffset = size_of::<RECONVERTSTRING>() as u32;
        value.dwCompStrLen = composition_length;
        value.dwCompStrOffset = composition_offset;
        value.dwTargetStrLen = composition_length;
        value.dwTargetStrOffset = composition_offset;
        rc.write_unaligned(value);
    }
}

impl ScintillaWin {
    /// `IMEMessage`.
    ///
    /// # Safety
    /// The parameters are as the system or an input method sends them.
    pub(super) unsafe fn ime_message(&self, message: u32, w_param: usize, mut l_param: isize) -> EditorResult<isize> {
        let inline = || korean_ime() || self.base.model().ime_interaction == ime_interaction::INLINE;
        match message {
            // On US keyboards with Korean Microsoft IME, VK_HANJA is right Ctrl
            WM_IME_KEYDOWN if w_param == usize::from(VK_HANJA) => self.toggle_hanja()?,
            // SAFETY: the caller's promise.
            WM_IME_REQUEST if w_param == IMR_RECONVERTSTRING as usize => return unsafe { self.ime_on_reconvert(l_param) },
            WM_IME_REQUEST if w_param == IMR_DOCUMENTFEED as usize => return Ok(unsafe { self.ime_on_document_feed(l_param) }),
            WM_IME_STARTCOMPOSITION => {
                if inline() {
                    return Ok(0);
                }
                self.ime_start_composition()?;
            }
            WM_IME_ENDCOMPOSITION => self.ime_end_composition()?,
            WM_IME_COMPOSITION => {
                if inline() {
                    self.handle_composition_inline(l_param as u32)?;
                    return Ok(0);
                }
                if l_param as u32 & GCS_RESULTSTR != 0 {
                    self.handle_result_windowed()?;
                    return Ok(0);
                }
            }
            WM_IME_SETCONTEXT if inline() && w_param != 0 => l_param &= !(ISC_SHOWUICOMPOSITIONWINDOW as isize),
            _ => {}
        }
        Ok(self.def_window_proc(message, w_param, l_param))
    }

    /// The part of `HandleCompositionWindowed` that is not left to the system.
    fn handle_result_windowed(&self) -> EditorResult {
        if let Some(imc) = ImContext::new(self.main_hwnd()) {
            self.add_wide(&imc.composition(GCS_RESULTSTR)?, CharacterSource::ImeResult)?;

            // Set new position after converted
            imc.set_composition_window(self.base.point_main_caret());
        }
        Ok(())
    }

    /// `SetCandidateWindowPos`.
    fn set_candidate_window_pos(&self, imc: &ImContext) {
        let pos = self.base.point_main_caret();
        let rc_client = self.base.get_text_rectangle();
        let line_height = self.base.vs().line_height;
        imc.set_candidate_window(pos, rc_client, line_height);
    }

    /// `SelectionToHangul`: convert every hanja to hangul within the main range.
    fn selection_to_hangul(&self) -> EditorResult {
        let range = self.base.range_main();
        let (start, end) = (range.start().position(), range.end().position());
        if self.base.doc().count_utf16(start, end) <= 0 {
            return Ok(());
        }
        let mut text = string_decode(&self.base.range_text(start, end), self.code_page_of_document());
        if self.hanja.get_hangul_of_hanja(&mut text) {
            let hangul = string_encode(&text, self.code_page_of_document());
            let _group = UndoGroup::new(self.base.doc(), true);
            self.base.clear_selection();
            self.base.insert_paste(&hangul)?;
        }
        Ok(())
    }

    /// `EscapeHanja`: the candidate box pops up to user to select a hanja.
    /// It comes into WM_IME_COMPOSITION with GCS_RESULTSTR.
    /// The existing hangul or hanja is replaced with it.
    fn escape_hanja(&self) {
        let current_pos = self.base.current_position();
        let one_char_len = self.base.doc().len_char(current_pos) as Position;
        if one_char_len < 2 {
            return; // No need to handle SBCS.
        }

        // The input method may overwrite the character with a null terminated string.
        // So enlarge it enough to Maximum 4 as in UTF-8.
        let mut character = string_decode(&self.base.range_text(current_pos, current_pos + one_char_len), self.code_page_of_document());
        character.resize(UTF8_MAX_BYTES, 0);

        if let Some(imc) = ImContext::new(self.main_hwnd()) {
            // Set the candidate box position since IME may show it.
            self.set_candidate_window_pos(&imc);
            // IME_ESC_HANJA_MODE appears to receive the first character only.
            let chosen = unsafe {
                let layout = system::get_keyboard_layout(0);
                system::imm_escape(layout, imc.himc, IME_ESC_HANJA_MODE, character.as_mut_ptr().cast::<c_void>()) != 0
            };
            if chosen {
                self.base.set_selection(current_pos, current_pos + one_char_len);
            }
        }
    }

    /// `ToggleHanja`: if selection, convert every hanja to hangul within the main range.
    /// If no selection, commit to IME.
    fn toggle_hanja(&self) -> EditorResult {
        if self.base.selection_count() > 1 {
            return Ok(()); // Do not allow multi carets.
        }
        if self.base.selection_empty() {
            self.escape_hanja();
            Ok(())
        } else {
            self.selection_to_hangul()
        }
    }

    /// `HandleCompositionInline`. Copy & paste by johnsonj with a lot of helps of Neil.
    /// Great thanks for my foreruners, jiniya and BLUEnLIVE.
    fn handle_composition_inline(&self, flags: u32) -> EditorResult {
        let base = &self.base;
        let Some(imc) = ImContext::new(self.main_hwnd()) else {
            return Ok(());
        };
        if base.doc().is_read_only() || base.selection_contains_protected() {
            imc.notify(false);
            return Ok(());
        }

        // No tentative undo means start of this composition so
        // fill in any virtual spaces.
        let initial_compose = !base.doc().tentative_active();
        if !initial_compose {
            base.doc().tentative_undo()?;
        }

        base.view_mut().ime_caret_block_override = false;
        self.hide_cursor_if_preferred();

        if flags & GCS_RESULTSTR != 0 {
            self.add_wide(&imc.composition(GCS_RESULTSTR)?, CharacterSource::ImeResult)?;
        }

        if flags & GCS_COMPSTR != 0 {
            let text = imc.composition(GCS_COMPSTR)?;
            if text.is_empty() {
                base.show_caret_at_current_position();
                return Ok(());
            }

            if initial_compose {
                base.clear_before_tentative_start()?;
            }

            // Set candidate window left aligned to beginning of preedit string.
            self.set_candidate_window_pos(&imc);
            base.doc().tentative_start(); // tentative_active from now on.

            let attributes = imc.attributes()?;
            let indicators: Vec<_> = attributes.iter().map(|&attribute| ime_indicator(attribute)).collect();

            let code_page = self.code_page_of_document();
            let mut unit = 0;
            for character in utf16_characters(&text) {
                let doc_char = string_encode(character, code_page);
                base.insert_character(&doc_char, CharacterSource::TentativeInput)?;

                // The original reads on behind the attributes when there are too few
                let indicator = indicators.get(unit).copied().unwrap_or(ImeIndicator::Unknown);
                base.draw_ime_indicator(indicator.0, doc_char.len() as Position);
                unit += character.len();
            }

            // Japanese IME after pressing Tab replaces input string with first candidate item (target string);
            // when selecting other candidate item, previous item will be replaced with current one.
            // After candidate item been added, it's looks like been full selected, it's better to keep caret
            // at end of "selection" (end of input) instead of jump to beginning of input ("selection").
            let only_target = indicators.iter().all(|&indicator| indicator == ImeIndicator::Target);
            if !only_target {
                // CS_NOMOVECARET: keep caret at beginning of composition string which already moved in insert_character().
                // GCS_CURSORPOS: current caret position is provided by IME.
                let mut ime_end_to_ime_caret_u16 = -(text.len() as Position);
                if flags & CS_NOMOVECARET == 0 && flags & GCS_CURSORPOS != 0 {
                    ime_end_to_ime_caret_u16 += imc.caret_pos() as Position;
                }
                if ime_end_to_ime_caret_u16 != 0 {
                    // Move back IME caret from current last position to imeCaretPos.
                    let current_pos = base.current_position();
                    let ime_caret_pos_doc = base.doc().get_relative_position_utf16(current_pos, ime_end_to_ime_caret_u16);
                    base.move_ime_carets(ime_caret_pos_doc - current_pos);
                }
            }

            if korean_ime() {
                base.view_mut().ime_caret_block_override = true;
            }
        }
        base.ensure_caret_visible();
        base.show_caret_at_current_position();
        Ok(())
    }

    /// `ImeStartComposition`. DBCS: support Input Method Editor (IME).
    /// Called when IME Window opened.
    fn ime_start_composition(&self) -> EditorResult {
        let base = &self.base;
        if !base.model().caret.active {
            return Ok(());
        }
        // Move IME Window to current caret position
        let Some(imc) = ImContext::new(self.main_hwnd()) else {
            return Ok(());
        };
        imc.set_composition_window(base.point_main_caret());

        // Set font of IME window to same as surrounded text.
        if base.styles_valid.get() {
            // Since the style creation code has been made platform independent,
            // The logfont for the IME is recreated here.
            let main_caret = base.model().sel.main_caret();
            let style = base.doc().style_index_at(main_caret);
            imc.set_composition_font(&self.composition_font(style as usize)?);
        }
        // Caret is displayed in IME window. So, caret in Scintilla is useless.
        base.drop_caret();
        Ok(())
    }

    /// The font of `IMContext::SetCompositionFont`.
    fn composition_font(&self, style: usize) -> EditorResult<LOGFONTW> {
        let vs = self.base.vs();
        let style = &vs.styles[style].spec;
        // Hangs if font height <= 1, so force minimum value
        let size_zoomed = (style.size + vs.zoom_level * FONT_SIZE_MULTIPLIER).max(2 * FONT_SIZE_MULTIPLIER);
        let mut lf = LOGFONTW {
            // The negative is to allow for leading
            lfHeight: -unsafe { MulDiv(size_zoomed, self.dpi.get() as i32, POINTS_PER_INCH * FONT_SIZE_MULTIPLIER) },
            lfWeight: style.weight.0,
            lfItalic: u8::from(style.italic),
            lfCharSet: DEFAULT_CHARSET,
            ..Default::default()
        };
        if let Some(font_name) = &style.font_name {
            utf16_from_utf8(font_name, &mut lf.lfFaceName)?;
        }
        Ok(lf)
    }

    /// `ImeEndComposition`. Called when IME Window closed.
    fn ime_end_composition(&self) -> EditorResult {
        // clear IME composition state.
        self.base.view_mut().ime_caret_block_override = false;
        self.base.doc().tentative_undo()?;
        self.base.show_caret_at_current_position();
        Ok(())
    }

    /// `ImeOnReconvert`: the line around the selection, which is made ready to be replaced
    /// by the next composition. Returns the size of the structure with its text.
    ///
    /// # Safety
    /// `l_param` is null or as `write_feed` asks for.
    unsafe fn ime_on_reconvert(&self, l_param: isize) -> EditorResult<isize> {
        let base = &self.base;
        // Reconversion on windows limits within one line without eol.
        // Look around:   baseStart  <--  (|mainStart|  -- mainEnd)  --> baseEnd.
        let main_range = base.range_main();
        let (main_start, main_end) = (main_range.start().position(), main_range.end().position());
        let doc = base.doc();
        let cur_line = doc.sci_line_from_position(main_start);
        if cur_line != doc.sci_line_from_position(main_end) {
            return Ok(0);
        }
        let (base_start, base_end) = (doc.line_start(cur_line), doc.line_end(cur_line));
        if base_start == base_end || main_end > base_end {
            return Ok(0);
        }

        let code_page = self.code_page_of_document();
        let feed = string_decode(&base.range_text(base_start, base_end), code_page);
        let size = reconvert_size(&feed);
        let rc: *mut RECONVERTSTRING = ptr::with_exposed_provenance_mut(l_param as usize);
        if rc.is_null() {
            return Ok(size as isize); // Immediately be back with the size of memory block.
        }
        // SAFETY: the caller's promise.
        if !unsafe { write_feed(rc, &feed) } {
            return Ok(0);
        }

        // Map selection to the composition string.
        // No selection assumes current caret as composition string without length.
        let composition = string_decode(&base.range_text(main_start, main_end), code_page);
        let before = base.range_text(base_start, main_start);
        let before_wide = string_decode(&before, code_page);
        // SAFETY: the caller's promise.
        unsafe { write_reconvert_string(rc, &feed, composition.len() as u32, (before_wide.len() * WIDE) as u32) };

        let Some(imc) = ImContext::new(self.main_hwnd()) else {
            return Ok(0);
        };
        if unsafe { system::imm_set_composition_string(imc.himc, SCS_QUERYRECONVERTSTRING, rc.cast(), size as u32, ptr::null(), 0) } == 0 {
            return Ok(0);
        }

        // No selection asks IME to fill target fields with its own value.
        let filled = unsafe { rc.read_unaligned() };
        let target_start = filled.dwTargetStrOffset as usize / WIDE;
        let target = feed.get(target_start..).ok_or(FAILURE)?;
        let target = &target[..target.len().min(filled.dwTargetStrLen as usize)];
        let target_before = string_encode(&feed[..target_start], code_page);

        // No selection needs to adjust reconvert start position for IME set.
        let adjust = target_before.len() as Position - before.len() as Position;
        let doc_comp_len = string_encode(target, code_page).len() as Position;

        // Make place for next composition string to sit in.
        let mut r = 0;
        while r < base.selection_count() {
            let r_base = base.range(r).start().position();
            let doc_comp_start = r_base + adjust;
            if base.model().in_overstrike {
                // the docCompLen of bytes will be overstriked.
                base.set_range(r, SelectionRange::at(doc_comp_start));
            } else {
                // Ensure docCompStart+docCompLen be not beyond lineEnd.
                // since docCompLen by byte might break eol.
                let line_end = base.doc().line_end_position(r_base);
                let overflow = (doc_comp_start + doc_comp_len - line_end).max(0);
                base.doc().delete_chars(doc_comp_start, doc_comp_len - overflow);
            }
            r += 1;
        }
        // Immediately Target Input or candidate box choice with GCS_COMPSTR.
        Ok(size as isize)
    }

    /// `ImeOnDocumentFeed`: the line around the caret and where in it the composition is.
    ///
    /// # Safety
    /// As for `ime_on_reconvert`.
    unsafe fn ime_on_document_feed(&self, l_param: isize) -> isize {
        // This is called while typing preedit string in.
        // So there is no selection.
        // Limit feed within one line without EOL.
        // Look around:   lineStart |<--  |compStart| - caret - compEnd|  -->| lineEnd.
        let cur_pos = self.base.current_position();
        let doc = self.base.doc();
        let cur_line = doc.sci_line_from_position(cur_pos);
        let line_start = doc.line_start(cur_line);
        let line_end = doc.line_end(cur_line);

        let feed = string_decode(&self.base.range_text(line_start, line_end), self.code_page_of_document());
        let size = reconvert_size(&feed) as isize;
        let rc: *mut RECONVERTSTRING = ptr::with_exposed_provenance_mut(l_param as usize);
        if rc.is_null() {
            return size;
        }
        // SAFETY: the caller's promise.
        if !unsafe { write_feed(rc, &feed) } {
            return 0;
        }
        let Some(imc) = ImContext::new(self.main_hwnd()) else {
            return 0;
        };

        let mut comp_str_len = 0;
        let mut comp_start = cur_pos;
        if doc.tentative_active() {
            // The feed contains current composition string
            comp_str_len = imc.composition_length();
            let ime_caret_pos = imc.caret_pos() as i32;
            comp_start = doc.get_relative_position_utf16(cur_pos, ime_caret_pos.wrapping_neg() as Position);
        }
        let comp_str_offset = doc.count_utf16(line_start, comp_start);

        // Fill in reconvert structure.
        // Let IME to decide what the target is.
        // SAFETY: the caller's promise.
        unsafe { write_reconvert_string(rc, &feed, comp_str_len, (comp_str_offset as u32).wrapping_mul(WIDE as u32)) };

        size // MS API says reconv structure to be returned.
    }
}
