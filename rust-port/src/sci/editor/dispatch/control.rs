// Rust port of the messages of Scintilla's Editor.cxx for the control itself: its
// documents, events, keys, caches, scroll bars, printing and representations.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::super::params::{check_allocation, Params, RangeToFormat, RangeToFormatFull};
use super::super::{Editor, EditorResult, Message};
use super::Reply::{self, Done, Elsewhere, Value};
use crate::sci::contraction_state::ContractionState;
use crate::sci::document::{Document, DocumentRef, IDocumentEditable, Status};
use crate::sci::geometry::ColourRGBA;
use crate::sci::platform_window::Cursor;
use crate::sci::position_cache::Representation;
use crate::sci::scintilla_types::{CursorShape, IdleStyling, LineCache, MarginOption, PrintOption, RepresentationAppearance, Supports, Wrap};
use crate::sci::view_style::{STYLE_BRACE_BAD, STYLE_BRACE_LIGHT};

impl Editor {
    /// A new document for an application, which owns the one reference to it.
    fn create_document(&self, p: Params) -> EditorResult<DocumentRef> {
        check_allocation(p.position().max(0) as usize, 2)?;
        let mut document = DocumentRef::new(Document::new(p.l_int()));
        document.allocate(p.position())?;
        // As the original does, though the lines shown here are those of another document
        self.model_mut().pcs = ContractionState::new();
        Ok(document)
    }

    /// A value of the representation of the character at the first parameter, or 0.
    ///
    /// # Safety
    /// The first parameter is null or text with a NUL.
    unsafe fn representation_value(&self, p: Params, value: impl FnOnce(&Representation) -> isize) -> Reply {
        // SAFETY: the caller's promise.
        Value(self.model().reprs.representation_from_character(unsafe { p.w_text() }).map_or(0, value))
    }

    pub(super) unsafe fn control_message(&self, message: Message, p: Params) -> EditorResult<Reply> {
        let doc = self.doc();
        Ok(match message {
            // Documents
            Message::GetDocPointer => {
                let mut doc = doc;
                Value(doc.as_document_editable() as isize)
            }
            Message::SetDocPointer => {
                self.cancel_modes();
                // SAFETY: null or a live document.
                self.set_doc_pointer(unsafe { DocumentRef::from_editable(p.l as *mut IDocumentEditable) });
                Value(0)
            }
            Message::CreateDocument => {
                let mut document = self.create_document(p)?;
                let pointer = document.as_document_editable();
                std::mem::forget(document); // The reference is the application's
                Value(pointer as isize)
            }
            Message::CreateLoader => {
                let mut document = self.create_document(p)?;
                document.set_undo_collection(false);
                let pointer = document.as_iloader();
                std::mem::forget(document); // The reference is the application's
                Value(pointer as isize)
            }
            Message::AddRefDocument => {
                // SAFETY: null or a live document.
                std::mem::forget(unsafe { DocumentRef::from_editable(p.l as *mut IDocumentEditable) });
                Done
            }
            Message::ReleaseDocument => {
                // SAFETY: null or a live document with a reference of the application.
                unsafe { DocumentRef::release_editable(p.l as *mut IDocumentEditable) };
                Done
            }
            Message::GetDocumentOptions => Reply::int(doc.options()),
            Message::SetCodePage => {
                let mut doc = doc;
                if self.valid_code_page(p.w_int()) && doc.set_dbcs_code_page(p.w_int()) {
                    self.show_all_lines();
                    self.set_representations();
                }
                Done
            }
            Message::GetCodePage => Reply::int(doc.dbcs_code_page),

            // Events
            Message::SetModEventMask => {
                self.mod_event_mask.set(p.w_int());
                Value(0)
            }
            Message::GetModEventMask => Reply::int(self.mod_event_mask.get()),
            Message::SetCommandEvents => {
                self.command_events.set(p.w_true());
                Value(0)
            }
            Message::GetCommandEvents => Reply::flag(self.command_events.get()),
            Message::StartRecord => {
                self.recording_macro.set(true);
                Value(0)
            }
            Message::StopRecord => {
                self.recording_macro.set(false);
                Value(0)
            }
            Message::SetIdentifier => {
                self.set_ctrl_id(p.w_int());
                Done
            }
            Message::GetIdentifier => Reply::int(self.get_ctrl_id()),
            Message::SetStatus => {
                self.error_status.set(Status(p.w_int()));
                Done
            }
            Message::GetStatus => Reply::int(self.error_status.get().0),
            Message::SetLengthForEncode => {
                self.length_for_encode.set(p.position());
                Value(0)
            }

            // Focus, the mouse and keys
            Message::SetFocus => {
                self.set_focus_state(p.w_true());
                Done
            }
            Message::GetFocus => Reply::flag(self.model().has_focus),
            Message::SetMouseDownCaptures => {
                self.mouse_down_captures.set(p.w_true());
                Done
            }
            Message::GetMouseDownCaptures => Reply::flag(self.mouse_down_captures.get()),
            Message::SetMouseWheelCaptures => {
                self.mouse_wheel_captures.set(p.w_true());
                Done
            }
            Message::GetMouseWheelCaptures => Reply::flag(self.mouse_wheel_captures.get()),
            Message::SetCursor => {
                self.cursor_mode.set(CursorShape(p.w_int()));
                self.display_cursor(Cursor::Text);
                Done
            }
            Message::GetCursor => Reply::int(self.cursor_mode.get().0),
            Message::SetMouseDwellTime => {
                self.dwell_delay.set(p.w_int());
                self.ticks_to_dwell.set(p.w_int());
                Done
            }
            Message::GetMouseDwellTime => Reply::int(self.dwell_delay.get()),
            Message::GetDragDropEnabled => Reply::flag(self.drag_drop_enabled.get()),
            Message::SetDragDropEnabled => {
                self.drag_drop_enabled.set(p.w_true());
                Done
            }
            Message::SetMarginOptions => {
                self.margin_options.set(MarginOption(p.w_int()));
                Done
            }
            Message::GetMarginOptions => Reply::int(self.margin_options.get().0),
            Message::AssignCmdKey | Message::ClearCmdKey => {
                let command = if message == Message::AssignCmdKey { p.l_int() } else { 0 };
                self.kmap_mut().assign_cmd_key((p.w & 0xffff) as i32, (p.w >> 16) as i32, command);
                Done
            }
            Message::ClearAllCmdKeys => {
                self.kmap_mut().clear();
                Done
            }
            Message::SetIMEInteraction => {
                self.model_mut().ime_interaction = p.w_int();
                Done
            }
            Message::GetIMEInteraction => Reply::int(self.model().ime_interaction),

            // Drawing
            Message::SetBufferedDraw => {
                self.view_mut().buffered_draw = p.w_true();
                Done
            }
            Message::GetBufferedDraw => Reply::flag(self.view().buffered_draw),
            Message::GetPhasesDraw => Reply::int(self.view().phases_draw.0),
            Message::SetPhasesDraw => {
                let changed = self.view_mut().set_phases_draw(p.w_int());
                if changed {
                    self.invalidate_style_redraw();
                }
                Done
            }
            Message::SetIdleStyling => {
                self.idle_styling.set(IdleStyling(p.w_int()));
                Done
            }
            Message::GetIdleStyling => Reply::int(self.idle_styling.get().0),
            Message::SetLayoutCache => {
                if LineCache(p.w_int()) <= LineCache::Document {
                    self.view_mut().llc.set_level(LineCache(p.w_int()));
                }
                Done
            }
            Message::GetLayoutCache => Reply::int(self.view().llc.get_level().0),
            Message::SetPositionCache => {
                // About the size of an entry
                check_allocation(p.w, 64)?;
                self.view().pos_cache.set_size(p.w);
                Done
            }
            Message::GetPositionCache => Value(self.view().pos_cache.get_size() as isize),
            Message::SetLayoutThreads => {
                self.view_mut().set_layout_threads(p.w as u32);
                Done
            }
            Message::GetLayoutThreads => Value(self.view().get_layout_threads() as isize),
            // Implemented on platform subclasses that support it
            Message::SetBidirectional | Message::SetAccessibility | Message::SetTechnology => Done,
            Message::GetBidirectional => Reply::int(self.model().bidirectional),
            Message::GetAccessibility => Value(0),
            Message::GetTechnology => Reply::int(self.technology.get().0),
            Message::SupportsFeature => Reply::int(self.supports_feature(Supports(p.w_int()))),
            Message::BraceHighlight => {
                self.set_brace_highlight(p.position(), p.l, STYLE_BRACE_LIGHT as i32);
                Done
            }
            Message::BraceBadLight => {
                self.set_brace_highlight(p.position(), -1, STYLE_BRACE_BAD as i32);
                Done
            }

            // Scroll bars
            Message::SetScrollWidth => {
                if p.w > 0 && p.w != self.scroll_width.get() as u32 as usize {
                    self.view_mut().line_width_max_seen = 0;
                    self.scroll_width.set(p.w_int());
                    self.set_scroll_bars();
                }
                Done
            }
            Message::GetScrollWidth => Reply::int(self.scroll_width.get()),
            Message::SetScrollWidthTracking => {
                self.model_mut().track_line_width = p.w_true();
                Done
            }
            Message::GetScrollWidthTracking => Reply::flag(self.model().track_line_width),
            Message::SetEndAtLastLine => {
                if self.end_at_last_line.replace(p.w_true()) != p.w_true() {
                    self.set_scroll_bars();
                }
                Done
            }
            Message::GetEndAtLastLine => Reply::flag(self.end_at_last_line.get()),
            Message::SetHScrollBar => {
                if self.horizontal_scroll_bar_visible.replace(p.w_true()) != p.w_true() {
                    self.set_scroll_bars();
                    self.reconfigure_scroll_bars();
                }
                Done
            }
            Message::GetHScrollBar => Reply::flag(self.horizontal_scroll_bar_visible.get()),
            Message::SetVScrollBar => {
                if self.vertical_scroll_bar_visible.replace(p.w_true()) != p.w_true() {
                    self.set_scroll_bars();
                    self.reconfigure_scroll_bars();
                    if self.vertical_scroll_bar_visible.get() {
                        self.set_vertical_scroll_pos();
                    }
                }
                Done
            }
            Message::GetVScrollBar => Reply::flag(self.vertical_scroll_bar_visible.get()),

            // Printing
            Message::FormatRange => {
                // SAFETY: null or the structure, with surfaces of the platform.
                let range = unsafe { (p.l as *const RangeToFormat).as_ref() }.copied();
                Value(range.map_or(0, |range| self.format_range(p.w_true(), range.chrg.full(), range.rc, range.hdc, range.hdc_target)))
            }
            Message::FormatRangeFull => {
                // SAFETY: null or the structure, with surfaces of the platform.
                let range = unsafe { (p.l as *const RangeToFormatFull).as_ref() }.copied();
                Value(range.map_or(0, |range| self.format_range(p.w_true(), range.chrg, range.rc, range.hdc, range.hdc_target)))
            }
            Message::SetPrintMagnification => {
                self.view_mut().print_parameters.magnification = p.w_int();
                Done
            }
            Message::GetPrintMagnification => Reply::int(self.view().print_parameters.magnification),
            Message::SetPrintColourMode => {
                self.view_mut().print_parameters.colour_mode = PrintOption(p.w_int());
                Done
            }
            Message::GetPrintColourMode => Reply::int(self.view().print_parameters.colour_mode.0),
            Message::SetPrintWrapMode => {
                self.view_mut().print_parameters.wrap_state = if Wrap(p.w_int()) == Wrap::Word { Wrap::Word } else { Wrap::None };
                Done
            }
            Message::GetPrintWrapMode => Reply::int(self.view().print_parameters.wrap_state.0),

            // Representations
            Message::SetRepresentation => {
                // SAFETY: two texts with a NUL.
                unsafe { self.model_mut().reprs.set_representation(p.w_text(), p.text().unwrap_or_default()) };
                Done
            }
            Message::GetRepresentation => {
                // SAFETY: text with a NUL, and null or a buffer for the text and a NUL.
                unsafe { self.representation_value(p, |repr| p.write_string(&repr.string_rep)) }
            }
            Message::ClearRepresentation => {
                // SAFETY: text with a NUL.
                unsafe { self.model_mut().reprs.clear_representation(p.w_text()) };
                Done
            }
            Message::ClearAllRepresentations => {
                self.set_representations();
                Done
            }
            Message::SetRepresentationAppearance => {
                // SAFETY: text with a NUL.
                unsafe { self.model_mut().reprs.set_representation_appearance(p.w_text(), RepresentationAppearance(p.l_int())) };
                Done
            }
            // SAFETY: text with a NUL.
            Message::GetRepresentationAppearance => unsafe { self.representation_value(p, |repr| repr.appearance.0 as isize) },
            Message::SetRepresentationColour => {
                // SAFETY: text with a NUL.
                unsafe { self.model_mut().reprs.set_representation_colour(p.w_text(), ColourRGBA::new(p.l_int())) };
                Done
            }
            // SAFETY: text with a NUL.
            Message::GetRepresentationColour => unsafe { self.representation_value(p, |repr| repr.colour.as_integer() as isize) },
            _ => Elsewhere,
        })
    }
}
