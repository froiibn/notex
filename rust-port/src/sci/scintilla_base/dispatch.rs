// Rust port of `WndProc` of Scintilla's ScintillaBase.cxx.
// Copyright 1998-2003 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

//! The messages for completion lists, call tips and lexers. The editor's macro recording
//! does not see them, as in the original.

use std::ffi::{c_char, c_void};
use std::slice;

use super::ScintillaBase;
use crate::sci::document::{DocumentError, Status};
use crate::sci::editor::params::{check_allocation, Params};
use crate::sci::editor::{EditorResult, Message};
use crate::sci::geometry::{trunc_i32, ColourRGBA};
use crate::sci::scintilla_types::{AutoCompleteOption, CaseInsensitiveBehaviour, CompletionMethods, MultiAutoComplete, Ordering, PopUp};
use crate::sci::view_style::STYLE_CALL_TIP;
use crate::sci::xpm::{Xpm, XpmError};

impl ScintillaBase {
    /// `ScintillaBase::WndProc`.
    ///
    /// # Safety
    /// As for `Editor::wnd_proc`. A lexer given with `SetILexer` is null or an `ILexer5`
    /// that belongs to the document from then on.
    pub unsafe fn base_wnd_proc(&self, message: Message, w_param: usize, l_param: isize) -> EditorResult<isize> {
        let p = Params { w: w_param, l: l_param };
        // SAFETY: the caller's promise.
        unsafe {
            if let Some(result) = self.list_message(message, p)? {
                return Ok(result);
            }
            if let Some(result) = self.call_tip_message(message, p) {
                return Ok(result);
            }
            if let Some(result) = self.lexer_message(message, p) {
                return Ok(result);
            }
            self.editor.base_wnd_proc(message, w_param, l_param)
        }
    }

    /// Messages of the completion list and the context menu. `None` for others.
    unsafe fn list_message(&self, message: Message, p: Params) -> EditorResult<Option<isize>> {
        let ac = &self.ac;
        // SAFETY: the text these messages have is null or ends at a NUL.
        let text = || unsafe { p.text() }.unwrap_or_default();
        let flag = isize::from;
        let int = |value: i32| value as isize;
        match message {
            Message::AutoCShow => {
                self.list_type.set(0);
                self.auto_complete_start(p.position(), unsafe { p.text() })?;
            }
            Message::AutoCCancel => ac.cancel(),
            Message::AutoCActive => return Ok(Some(flag(ac.active()))),
            Message::AutoCPosStart => return Ok(Some(ac.pos_start.get())),
            Message::AutoCComplete => self.auto_complete_completed(0, CompletionMethods::Command)?,
            Message::AutoCSetSeparator => ac.set_separator(p.w as u8),
            Message::AutoCGetSeparator => return Ok(Some(ac.get_separator() as i8 as isize)),
            Message::AutoCStops => ac.set_stop_chars(text()),
            Message::AutoCSelect => ac.select(text()),
            Message::AutoCGetCurrent => return Ok(Some(int(self.auto_complete_get_current()))),
            Message::AutoCGetCurrentText => return Ok(Some(unsafe { p.write_string(&self.auto_complete_get_current_text()) })),
            Message::AutoCSetCancelAtStart => ac.cancel_at_start_pos.set(p.w_true()),
            Message::AutoCGetCancelAtStart => return Ok(Some(flag(ac.cancel_at_start_pos.get()))),
            Message::AutoCSetFillUps => ac.set_fill_up_chars(text()),
            Message::AutoCSetChooseSingle => ac.choose_single.set(p.w_true()),
            Message::AutoCGetChooseSingle => return Ok(Some(flag(ac.choose_single.get()))),
            Message::AutoCSetIgnoreCase => ac.ignore_case.set(p.w_true()),
            Message::AutoCGetIgnoreCase => return Ok(Some(flag(ac.ignore_case.get()))),
            Message::AutoCSetCaseInsensitiveBehaviour => ac.ignore_case_behaviour.set(CaseInsensitiveBehaviour(p.w_int())),
            Message::AutoCGetCaseInsensitiveBehaviour => return Ok(Some(int(ac.ignore_case_behaviour.get().0))),
            Message::AutoCSetMulti => self.multi_auto_c_mode.set(MultiAutoComplete(p.w_int())),
            Message::AutoCGetMulti => return Ok(Some(int(self.multi_auto_c_mode.get().0))),
            Message::AutoCSetOrder => ac.auto_sort.set(Ordering(p.w_int())),
            Message::AutoCGetOrder => return Ok(Some(int(ac.auto_sort.get().0))),
            Message::UserListShow => {
                self.list_type.set(p.w_int());
                self.auto_complete_start(0, unsafe { p.text() })?;
            }
            Message::AutoCSetAutoHide => ac.auto_hide.set(p.w_true()),
            Message::AutoCGetAutoHide => return Ok(Some(flag(ac.auto_hide.get()))),
            Message::AutoCSetOptions => ac.options.set(AutoCompleteOption(p.w_int())),
            Message::AutoCGetOptions => return Ok(Some(int(ac.options.get().0))),
            Message::AutoCSetDropRestOfWord => ac.drop_rest_of_word.set(p.w_true()),
            Message::AutoCGetDropRestOfWord => return Ok(Some(flag(ac.drop_rest_of_word.get()))),
            Message::AutoCSetMaxHeight => ac.lb.set_visible_rows(p.w_int()),
            Message::AutoCGetMaxHeight => return Ok(Some(int(ac.lb.get_visible_rows()))),
            Message::AutoCSetMaxWidth => self.max_list_width.set(p.w_int()),
            Message::AutoCGetMaxWidth => return Ok(Some(int(self.max_list_width.get()))),
            Message::AutoCSetStyle => {
                self.vs_mut().autoc_style = p.w_int();
                self.invalidate_style_redraw();
            }
            Message::AutoCGetStyle => return Ok(Some(int(self.vs().autoc_style))),
            Message::AutoCSetImageScale => ac.image_scale.set(p.w as f32 / 100.0),
            Message::AutoCGetImageScale => return Ok(Some(int(trunc_i32(f64::from(ac.image_scale.get() * 100.0))))),
            Message::RegisterImage => {
                // SAFETY: an image in either of its two forms.
                let image = unsafe { Xpm::from_raw(p.l as *const c_char) }.map_err(|error| {
                    DocumentError::Failure(match error {
                        XpmError::Allocation => Status::BAD_ALLOC,
                        XpmError::Length => Status::FAILURE,
                    })
                })?;
                ac.lb.register_image(p.w_int(), &image);
            }
            Message::RegisterRGBAImage => {
                let size = self.size_rgba_image.get();
                let (width, height) = (trunc_i32(size.x), trunc_i32(size.y));
                let bytes = usize::try_from(width.wrapping_mul(height).wrapping_mul(4)).unwrap_or(0);
                check_allocation(bytes, 1)?;
                // SAFETY: null or four bytes for each pixel of the size set before.
                let pixels = if p.l == 0 { &[] } else { unsafe { slice::from_raw_parts(p.l as *const u8, bytes) } };
                ac.lb.register_rgba_image(p.w_int(), width, height, pixels);
            }
            Message::ClearRegisteredImages => ac.lb.clear_registered_images(),
            Message::AutoCSetTypeSeparator => ac.set_typesep(p.w as u8),
            Message::AutoCGetTypeSeparator => return Ok(Some(ac.get_typesep() as i8 as isize)),
            Message::UsePopUp => self.display_popup_menu.set(PopUp(p.w_int())),
            _ => return Ok(None),
        }
        Ok(Some(0))
    }

    /// Messages of the call tip. `None` for others.
    unsafe fn call_tip_message(&self, message: Message, p: Params) -> Option<isize> {
        let colour = ColourRGBA::from_ip_rgb(p.w as isize);
        match message {
            Message::CallTipShow => {
                let pt = self.location_from_position(p.position());
                // SAFETY: the text of the tip, up to its NUL.
                self.call_tip_show(pt, unsafe { p.text() }.unwrap_or_default());
            }
            Message::CallTipCancel => self.call_tip_cancel(),
            Message::CallTipActive => return Some(isize::from(self.ct().in_call_tip_mode)),
            Message::CallTipPosStart => return Some(self.ct().pos_start_call_tip),
            Message::CallTipSetPosStart => self.ct_mut().pos_start_call_tip = p.position(),
            Message::CallTipSetHlt => self.ct_mut().set_highlight(p.w, p.l as usize),
            Message::CallTipSetBack => {
                self.ct_mut().colour_bg = colour;
                self.vs_mut().styles[STYLE_CALL_TIP].back = colour;
                self.invalidate_style_redraw();
            }
            Message::CallTipSetFore => {
                self.ct_mut().colour_un_sel = colour;
                self.vs_mut().styles[STYLE_CALL_TIP].fore = colour;
                self.invalidate_style_redraw();
            }
            Message::CallTipSetForeHlt => {
                self.ct_mut().colour_sel = colour;
                self.invalidate_style_redraw();
            }
            Message::CallTipUseStyle => {
                self.ct_mut().set_tab_size(p.w_int());
                self.invalidate_style_redraw();
            }
            Message::CallTipSetPosition => {
                self.ct_mut().set_position(p.w_true());
                self.invalidate_style_redraw();
            }
            _ => return None,
        }
        Some(0)
    }

    /// Messages of the document's lexer. `None` for others.
    unsafe fn lexer_message(&self, message: Message, p: Params) -> Option<isize> {
        // The document gets its place for a lexer with the first of these messages
        let lexer = || self.document_lex_state();
        let (w, l) = (p.w_int(), p.l_int());
        let (w_text, l_text) = (p.w as *const c_char, p.l as *const c_char);
        let int = |value: i32| value as isize;
        // SAFETY: the second parameter of the messages that use this is null or has room.
        let string = |text: Option<Vec<u8>>| unsafe { p.write_string(&text.unwrap_or_default()) };
        Some(match message {
            Message::GetLexer => int(lexer().get_identifier()),
            Message::SetILexer => {
                lexer().set_instance(p.l as *mut c_void);
                0
            }
            Message::Colourise => {
                let lexer = lexer();
                if lexer.use_container_lexing() {
                    self.doc().modified_at(p.position());
                    let end = if p.l == -1 { self.doc().length() } else { p.l };
                    self.notify_style_to_needed(end);
                } else {
                    lexer.colourise(p.position(), p.l);
                }
                self.redraw();
                0
            }
            Message::SetProperty => {
                lexer().prop_set(w_text, l_text);
                0
            }
            Message::GetProperty | Message::GetPropertyExpanded => string(lexer().prop_get(w_text)),
            Message::GetPropertyInt => int(lexer().prop_get_int(w_text, l)),
            Message::SetKeyWords => {
                lexer().set_word_list(w, l_text);
                0
            }
            Message::GetLexerLanguage => string(lexer().get_name()),
            Message::PrivateLexerCall => lexer().private_call(w, p.l as *mut c_void) as isize,
            Message::PropertyNames => string(lexer().property_names()),
            Message::PropertyType => int(lexer().property_type(w_text).0),
            Message::DescribeProperty => string(lexer().describe_property(w_text)),
            Message::DescribeKeyWordSets => string(lexer().describe_word_list_sets()),
            Message::GetLineEndTypesSupported => int(lexer().line_end_types_supported()),
            Message::AllocateSubStyles => int(lexer().allocate_sub_styles(w, l)),
            Message::GetSubStylesStart => int(lexer().sub_styles_start(w)),
            Message::GetSubStylesLength => int(lexer().sub_styles_length(w)),
            Message::GetStyleFromSubStyle => int(lexer().style_from_sub_style(w)),
            Message::GetPrimaryStyleFromStyle => int(lexer().primary_style_from_style(w)),
            Message::FreeSubStyles => {
                lexer().free_sub_styles();
                0
            }
            Message::SetIdentifiers => {
                lexer().set_identifiers(w, l_text);
                0
            }
            Message::DistanceToSecondaryStyles => int(lexer().distance_to_secondary_styles()),
            Message::GetSubStyleBases => string(lexer().get_sub_style_bases()),
            Message::GetNamedStyles => int(lexer().named_styles()),
            Message::NameOfStyle => string(lexer().name_of_style(w)),
            Message::TagsOfStyle => string(lexer().tags_of_style(w)),
            Message::DescriptionOfStyle => string(lexer().description_of_style(w)),
            _ => return None,
        })
    }
}
