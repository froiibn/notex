// Rust port of the messages of Scintilla's Editor.cxx for how things look: styles,
// colours of elements, margins, marker and indicator definitions, carets, edges.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use std::ffi::c_char;
use std::slice;

use super::super::params::{check_allocation, Params};
use super::super::{Editor, EditorResult, Message};
use super::Reply::{self, Done, Elsewhere, Value};
use crate::sci::document::{DocumentError, Status};
use crate::sci::geometry::{lround, trunc_i32, ColourRGBA};
use crate::sci::indicator::{Indicator, STROKE_WIDTH_MAX, STROKE_WIDTH_SCALE};
use crate::sci::line_marker::LineMarker;
use crate::sci::scintilla_types::{
    Alpha, CaretStyle, CharacterSet, CursorShape, EdgeVisualStyle, Element, FontQuality, FontStretch, FontWeight, IndentView, IndicFlag, IndicatorStyle, Layer, MarginType,
    MarkerSymbol, TabDrawMode, WhiteSpace, Wrap, WrapIndentMode, WrapVisualFlag, WrapVisualLocation, FONT_SIZE_MULTIPLIER,
};
use crate::sci::style::{CaseForce, Style};
use crate::sci::uni_conversion::{utf8_classify, UTF8_MASK_INVALID, UTF8_MASK_WIDTH};
use crate::sci::view_style::{optional_colour, MarginStyle, ViewStyle};
use crate::sci::xpm::{Xpm, XpmError};

/// Colour values from applications are opaque and have their bytes in this order.
fn rgb(value: isize) -> ColourRGBA {
    ColourRGBA::from_ip_rgb(value)
}

fn valid_alpha(alpha: isize) -> bool {
    (0..=0xff).contains(&alpha)
}

/// Where something with an alpha is drawn.
fn layer_for(alpha: i32) -> Layer {
    if Alpha(alpha) == Alpha::NoAlpha { Layer::Base } else { Layer::OverText }
}

impl Editor {
    /// Set a variable controlling appearance to a value and invalidates the display
    /// if a change was made. Avoids extra text and the possibility of mistyping.
    pub(super) fn set_appearance<T: PartialEq>(&self, value: T, variable: impl FnOnce(&mut ViewStyle) -> &mut T) -> bool {
        let changed = {
            let vs = &mut *self.vs_mut();
            let variable = variable(vs);
            let changed = *variable != value;
            *variable = value;
            changed
        };
        if changed {
            self.invalidate_style_redraw();
        }
        changed
    }

    /// Changes the styles and invalidates the display.
    fn restyle(&self, change: impl FnOnce(&mut ViewStyle)) -> Reply {
        change(&mut self.vs_mut());
        self.invalidate_style_redraw();
        Done
    }

    /// Changes the styles and invalidates the display when `change` says it did.
    fn restyle_if(&self, change: impl FnOnce(&mut ViewStyle) -> bool) -> Reply {
        let changed = change(&mut self.vs_mut());
        if changed {
            self.invalidate_style_redraw();
        }
        Done
    }

    /// The same for what may need other scroll bars.
    fn rewrap_if(&self, change: impl FnOnce(&mut ViewStyle) -> bool) -> Reply {
        let changed = change(&mut self.vs_mut());
        if changed {
            self.invalidate_style_redraw();
            self.reconfigure_scroll_bars();
        }
        Done
    }

    /// Changes the styles and draws everything again without measuring it again.
    fn repaint(&self, change: impl FnOnce(&mut ViewStyle)) -> Reply {
        change(&mut self.vs_mut());
        self.redraw();
        Done
    }

    /// Changes the definition of a marker. The margin is drawn again in any case.
    fn change_marker(&self, p: Params, change: impl FnOnce(&mut LineMarker)) -> Reply {
        if let Some(marker) = self.vs_mut().markers.get_mut(p.w) {
            change(marker);
        }
        self.invalidate_style_data();
        self.redraw_sel_margin();
        Done
    }

    /// The same for what may change its height.
    fn change_marker_symbol(&self, p: Params, change: impl FnOnce(&mut LineMarker) -> EditorResult) -> EditorResult<Reply> {
        {
            let vs = &mut *self.vs_mut();
            if let Some(marker) = vs.markers.get_mut(p.w) {
                change(marker)?;
                vs.calc_largest_marker_height();
            }
        }
        self.invalidate_style_data();
        self.redraw_sel_margin();
        Ok(Done)
    }

    fn set_marker_appearance<T: PartialEq>(&self, p: Params, value: T, variable: impl FnOnce(&mut LineMarker) -> &mut T) {
        if p.w < self.vs().markers.len() {
            self.set_appearance(value, |vs| variable(&mut vs.markers[p.w]));
        }
    }

    /// Changes a margin and invalidates the display, when there is such a margin.
    fn change_margin(&self, p: Params, change: impl FnOnce(&mut MarginStyle)) -> Reply {
        self.restyle_if(|vs| vs.ms.get_mut(p.w).map(change).is_some())
    }

    /// A value of a margin, or 0 when there is no such margin.
    fn margin_value(&self, p: Params, value: impl FnOnce(&MarginStyle) -> i32) -> Reply {
        Reply::int(self.vs().ms.get(p.w).map_or(0, value))
    }

    fn set_indicator_appearance<T: PartialEq>(&self, p: Params, value: T, variable: impl FnOnce(&mut Indicator) -> &mut T) -> Reply {
        if p.w < self.vs().indicators.len() {
            self.set_appearance(value, |vs| variable(&mut vs.indicators[p.w]));
        }
        Done
    }

    fn indicator_value(&self, p: Params, value: impl FnOnce(&Indicator) -> i32) -> Reply {
        Reply::int(self.vs().indicators.get(p.w).map_or(0, value))
    }

    fn ensure_style(&self, style: usize) -> EditorResult {
        check_allocation(style, size_of::<Style>())?;
        self.vs_mut().ensure_style(style);
        Ok(())
    }

    /// `StyleSetMessage`.
    ///
    /// # Safety
    /// As for `wnd_proc`.
    unsafe fn change_style(&self, message: Message, p: Params) -> EditorResult<Reply> {
        self.ensure_style(p.w)?;
        match message {
            Message::StyleSetFont => {
                // SAFETY: null or text with a NUL.
                if let Some(name) = unsafe { p.text() } {
                    self.vs_mut().set_style_font_name(p.w, Some(name));
                }
            }
            Message::StyleSetCharacterSet => {
                self.vs_mut().styles[p.w].spec.character_set = CharacterSet(p.l_int());
                self.doc().set_case_folder(None);
            }
            Message::StyleSetInvisibleRepresentation => {
                // SAFETY: text with a NUL.
                let utf8 = unsafe { p.text() }.unwrap_or_default();
                let style = &mut self.vs_mut().styles[p.w];
                style.invisible_representation = Default::default();
                let classified = utf8_classify(utf8);
                if !utf8.is_empty() && classified & UTF8_MASK_INVALID == 0 {
                    // valid UTF-8
                    let width = ((classified & UTF8_MASK_WIDTH) as usize).min(utf8.len()).min(style.invisible_representation.len() - 1);
                    style.invisible_representation[..width].copy_from_slice(&utf8[..width]);
                }
            }
            _ => {
                let style = &mut self.vs_mut().styles[p.w];
                match message {
                    Message::StyleSetFore => style.fore = rgb(p.l),
                    Message::StyleSetBack => style.back = rgb(p.l),
                    Message::StyleSetBold => style.spec.weight = if p.l_true() { FontWeight::Bold } else { FontWeight::Normal },
                    Message::StyleSetWeight => style.spec.weight = FontWeight(p.l_int()),
                    Message::StyleSetStretch => style.spec.stretch = FontStretch(p.l_int()),
                    Message::StyleSetItalic => style.spec.italic = p.l_true(),
                    Message::StyleSetEOLFilled => style.eol_filled = p.l_true(),
                    Message::StyleSetSize => style.spec.size = p.l_int().wrapping_mul(FONT_SIZE_MULTIPLIER),
                    Message::StyleSetSizeFractional => style.spec.size = p.l_int(),
                    Message::StyleSetUnderline => style.underline = p.l_true(),
                    Message::StyleSetCase => style.case_force = CaseForce(p.l_int()),
                    Message::StyleSetVisible => style.visible = p.l_true(),
                    Message::StyleSetChangeable => style.changeable = p.l_true(),
                    Message::StyleSetHotSpot => style.hotspot = p.l_true(),
                    _ => style.spec.check_monospaced = p.l_true(),
                }
            }
        }
        self.invalidate_style_redraw();
        Ok(Done)
    }

    /// `StyleGetMessage`.
    ///
    /// # Safety
    /// As for `wnd_proc`.
    unsafe fn style_value(&self, message: Message, p: Params) -> EditorResult<Reply> {
        self.ensure_style(p.w)?;
        let vs = self.vs();
        let style = &vs.styles[p.w];
        Ok(match message {
            // SAFETY (both): null or a buffer for the text and a NUL.
            Message::StyleGetFont => Value(unsafe { p.write_string(style.spec.font_name.as_deref().unwrap_or_default()) }),
            Message::StyleGetInvisibleRepresentation => Value(unsafe { p.write_string(style.invisible_representation_text()) }),
            Message::StyleGetFore => Reply::int(style.fore.opaque_rgb()),
            Message::StyleGetBack => Reply::int(style.back.opaque_rgb()),
            Message::StyleGetBold => Reply::flag(style.spec.weight > FontWeight::Normal),
            Message::StyleGetWeight => Reply::int(style.spec.weight.0),
            Message::StyleGetStretch => Reply::int(style.spec.stretch.0),
            Message::StyleGetItalic => Reply::flag(style.spec.italic),
            Message::StyleGetEOLFilled => Reply::flag(style.eol_filled),
            Message::StyleGetSize => Reply::int(style.spec.size / FONT_SIZE_MULTIPLIER),
            Message::StyleGetSizeFractional => Reply::int(style.spec.size),
            Message::StyleGetUnderline => Reply::flag(style.underline),
            Message::StyleGetCase => Reply::int(style.case_force.0),
            Message::StyleGetCharacterSet => Reply::int(style.spec.character_set.0),
            Message::StyleGetVisible => Reply::flag(style.visible),
            Message::StyleGetChangeable => Reply::flag(style.changeable),
            Message::StyleGetHotSpot => Reply::flag(style.hotspot),
            _ => Reply::flag(style.spec.check_monospaced),
        })
    }

    /// Changes the layer of the selection or the caret line.
    fn change_layer(&self, layer: Layer, variable: impl Fn(&mut ViewStyle) -> &mut Layer) -> bool {
        let changed = {
            let vs = &mut *self.vs_mut();
            let variable = variable(vs);
            std::mem::replace(variable, layer) != layer
        };
        if changed {
            self.update_base_elements();
        }
        changed
    }

    /// The alpha of an element, or `NoAlpha` when it is drawn on the base layer.
    fn alpha_value(layer: Layer, colour: ColourRGBA) -> Reply {
        Reply::int(if layer == Layer::Base { Alpha::NoAlpha.0 } else { i32::from(colour.get_alpha()) })
    }

    pub(super) unsafe fn appearance_message(&self, message: Message, p: Params) -> EditorResult<Reply> {
        Ok(match message {
            // Styles
            Message::StyleClearAll => self.restyle(ViewStyle::clear_styles),
            Message::StyleResetDefault => self.restyle(ViewStyle::reset_default_style),
            Message::StyleSetFore
            | Message::StyleSetBack
            | Message::StyleSetBold
            | Message::StyleSetWeight
            | Message::StyleSetStretch
            | Message::StyleSetItalic
            | Message::StyleSetEOLFilled
            | Message::StyleSetSize
            | Message::StyleSetSizeFractional
            | Message::StyleSetFont
            | Message::StyleSetUnderline
            | Message::StyleSetCase
            | Message::StyleSetCharacterSet
            | Message::StyleSetVisible
            | Message::StyleSetChangeable
            | Message::StyleSetHotSpot
            | Message::StyleSetCheckMonospaced
            | Message::StyleSetInvisibleRepresentation => {
                // SAFETY: the caller's promise.
                unsafe { self.change_style(message, p)? }
            }
            Message::StyleGetFore
            | Message::StyleGetBack
            | Message::StyleGetBold
            | Message::StyleGetWeight
            | Message::StyleGetStretch
            | Message::StyleGetItalic
            | Message::StyleGetEOLFilled
            | Message::StyleGetSize
            | Message::StyleGetSizeFractional
            | Message::StyleGetFont
            | Message::StyleGetUnderline
            | Message::StyleGetCase
            | Message::StyleGetCharacterSet
            | Message::StyleGetVisible
            | Message::StyleGetChangeable
            | Message::StyleGetHotSpot
            | Message::StyleGetCheckMonospaced
            | Message::StyleGetInvisibleRepresentation => {
                // SAFETY: the caller's promise.
                unsafe { self.style_value(message, p)? }
            }
            Message::ReleaseAllExtendedStyles => {
                self.vs_mut().release_all_extended_styles();
                Done
            }
            Message::AllocateExtendedStyles => {
                let last = self.vs().next_extended_style.wrapping_add(p.w_int());
                check_allocation(usize::try_from(last).unwrap_or(0), size_of::<Style>())?;
                Reply::int(self.vs_mut().allocate_extended_styles(p.w_int()))
            }
            Message::SetFontLocale => {
                // SAFETY: null or text with a NUL.
                match unsafe { p.text() } {
                    Some(name) => self.restyle(|vs| vs.set_font_locale_name(name)),
                    None => Done,
                }
            }
            // SAFETY: null or a buffer for the text and a NUL.
            Message::GetFontLocale => Value(unsafe { p.write_string(&self.vs().locale_name) }),
            Message::SetFontQuality => {
                let others = self.vs().extra_font_flag.0 & !FontQuality::QualityMask.0;
                self.set_appearance(FontQuality(others | (p.w_int() & FontQuality::QualityMask.0)), |vs| &mut vs.extra_font_flag);
                Done
            }
            Message::GetFontQuality => Reply::int(self.vs().extra_font_flag.0 & FontQuality::QualityMask.0),
            Message::SetExtraAscent => self.restyle(|vs| vs.extra_ascent = p.w_int()),
            Message::GetExtraAscent => Reply::int(self.vs().extra_ascent),
            Message::SetExtraDescent => self.restyle(|vs| vs.extra_descent = p.w_int()),
            Message::GetExtraDescent => Reply::int(self.vs().extra_descent),
            Message::MarginSetStyleOffset => self.restyle(|vs| vs.margin_style_offset = p.w_int()),
            Message::MarginGetStyleOffset => Reply::int(self.vs().margin_style_offset),
            Message::AnnotationSetStyleOffset => self.restyle(|vs| vs.annotation_style_offset = p.w_int()),
            Message::AnnotationGetStyleOffset => Reply::int(self.vs().annotation_style_offset),
            Message::EOLAnnotationSetStyleOffset => self.restyle(|vs| vs.eol_annotation_style_offset = p.w_int()),
            Message::EOLAnnotationGetStyleOffset => Reply::int(self.vs().eol_annotation_style_offset),
            Message::SetZoom => {
                if self.set_appearance(p.w_int(), |vs| &mut vs.zoom_level) {
                    self.notify_zoom();
                }
                Done
            }
            Message::GetZoom => Reply::int(self.vs().zoom_level),
            Message::TextWidth => {
                // SAFETY: text with a NUL.
                Reply::int(self.text_width(p.w, unsafe { p.text() }.unwrap_or_default()))
            }
            Message::TextHeight => {
                self.refresh_style_data();
                Reply::int(self.vs().line_height)
            }

            // Elements
            Message::SetElementColour => self.restyle_if(|vs| vs.set_element_colour(Element(p.w_int()), ColourRGBA::new(p.l_int()))),
            Message::GetElementColour => Reply::int(self.vs().element_colour(Element(p.w_int())).unwrap_or_default().as_integer()),
            Message::ResetElementColour => self.restyle_if(|vs| vs.reset_element(Element(p.w_int()))),
            Message::GetElementIsSet => Reply::flag(self.vs().element_colour(Element(p.w_int())).is_some()),
            Message::GetElementAllowsTranslucent => Reply::flag(self.vs().element_allows_translucent(Element(p.w_int()))),
            // Asking remembers the element, so setting its base is no change later
            Message::GetElementBaseColour => Reply::int(self.vs_mut().element_base_colours.entry(Element(p.w_int())).or_default().unwrap_or_default().as_integer()),
            Message::SetSelFore => self.restyle(|vs| {
                for element in [Element::SelectionText, Element::SelectionAdditionalText] {
                    vs.element_colours.insert(element, optional_colour(p.w, p.l));
                }
            }),
            Message::SetSelBack => self.restyle(|vs| {
                for element in [Element::SelectionBack, Element::SelectionAdditionalBack] {
                    if p.w_true() {
                        vs.set_element_rgb(element, p.l_int());
                    } else {
                        vs.reset_element(element);
                    }
                }
            }),
            Message::SetSelAlpha => {
                self.change_layer(layer_for(p.w_int()), |vs| &mut vs.selection.layer);
                self.restyle(|vs| {
                    for element in [Element::SelectionBack, Element::SelectionAdditionalBack, Element::SelectionSecondaryBack, Element::SelectionInactiveBack] {
                        vs.set_element_alpha(element, p.w_int());
                    }
                })
            }
            Message::GetSelAlpha => {
                let vs = self.vs();
                Self::alpha_value(vs.selection.layer, vs.element_colour_forced(Element::SelectionBack))
            }
            Message::GetSelEOLFilled => Reply::flag(self.vs().selection.eol_filled),
            Message::SetSelEOLFilled => self.restyle(|vs| vs.selection.eol_filled = p.w_true()),
            Message::HideSelection => self.repaint(|vs| vs.selection.visible = !p.w_true()),
            Message::GetSelectionHidden => Reply::flag(!self.vs().selection.visible),
            Message::SetSelectionLayer => {
                if self.change_layer(Layer(p.w_int()), |vs| &mut vs.selection.layer) {
                    self.invalidate_style_redraw();
                }
                Done
            }
            Message::GetSelectionLayer => Reply::int(self.vs().selection.layer.0),
            Message::SetAdditionalSelFore => self.restyle(|vs| {
                vs.element_colours.insert(Element::SelectionAdditionalText, Some(rgb(p.w as isize)));
            }),
            Message::SetAdditionalSelBack => self.restyle(|vs| vs.set_element_rgb(Element::SelectionAdditionalBack, p.w_int())),
            Message::SetAdditionalSelAlpha => self.restyle(|vs| vs.set_element_alpha(Element::SelectionAdditionalBack, p.w_int())),
            Message::GetAdditionalSelAlpha => {
                let vs = self.vs();
                Self::alpha_value(vs.selection.layer, vs.element_colour_forced(Element::SelectionAdditionalBack))
            }
            Message::SetWhitespaceFore => self.restyle_if(|vs| vs.set_element_colour_optional(Element::WhiteSpace, p.w, p.l)),
            Message::SetWhitespaceBack => self.restyle_if(|vs| vs.set_element_colour_optional(Element::WhiteSpaceBack, p.w, p.l)),
            Message::SetHotspotActiveFore => self.restyle_if(|vs| vs.set_element_colour_optional(Element::HotSpotActive, p.w, p.l)),
            Message::GetHotspotActiveFore => Reply::int(self.vs().element_colour(Element::HotSpotActive).unwrap_or_default().opaque_rgb()),
            Message::SetHotspotActiveBack => self.restyle_if(|vs| vs.set_element_colour_optional(Element::HotSpotActiveBack, p.w, p.l)),
            Message::GetHotspotActiveBack => Reply::int(self.vs().element_colour(Element::HotSpotActiveBack).unwrap_or_default().opaque_rgb()),
            Message::SetHotspotActiveUnderline => self.restyle(|vs| vs.hotspot_underline = p.w_true()),
            Message::GetHotspotActiveUnderline => Reply::flag(self.vs().hotspot_underline),
            Message::SetHotspotSingleLine => {
                self.model_mut().hotspot_single_line = p.w_true();
                self.invalidate_style_redraw();
                Done
            }
            Message::GetHotspotSingleLine => Reply::flag(self.model().hotspot_single_line),

            // The caret and its line
            Message::SetCaretFore => self.restyle(|vs| {
                vs.element_colours.insert(Element::Caret, Some(rgb(p.w as isize)));
            }),
            Message::GetCaretFore => Reply::int(self.vs().element_colour_forced(Element::Caret).opaque_rgb()),
            Message::SetAdditionalCaretFore => self.restyle(|vs| {
                vs.element_colours.insert(Element::CaretAdditional, Some(rgb(p.w as isize)));
            }),
            Message::GetAdditionalCaretFore => Reply::int(self.vs().element_colour_forced(Element::CaretAdditional).opaque_rgb()),
            Message::SetCaretStyle => {
                const ALL: i32 = CaretStyle::Block.0 | CaretStyle::OverstrikeBlock.0 | CaretStyle::Curses.0 | CaretStyle::BlockAfter.0;
                // Default to the line caret
                let caret_style = if p.w_int() > ALL { CaretStyle::Line } else { CaretStyle(p.w_int()) };
                self.set_appearance(caret_style, |vs| &mut vs.caret.style);
                Done
            }
            Message::GetCaretStyle => Reply::int(self.vs().caret.style.0),
            Message::SetCaretWidth => {
                self.set_appearance(p.w_int().clamp(0, 20), |vs| &mut vs.caret.width);
                Done
            }
            Message::GetCaretWidth => Reply::int(self.vs().caret.width),
            Message::GetCaretLineVisible => Reply::flag(self.vs().element_colour(Element::CaretLineBack).is_some()),
            Message::SetCaretLineVisible => self.restyle_if(|vs| {
                if !p.w_true() {
                    return vs.reset_element(Element::CaretLineBack);
                }
                let unknown = !vs.element_colours.contains_key(&Element::CaretLineBack);
                if unknown {
                    // Yellow default
                    vs.element_colours.insert(Element::CaretLineBack, Some(ColourRGBA::rgb(0xff, 0xff, 0)));
                }
                unknown
            }),
            Message::GetCaretLineVisibleAlways => Reply::flag(self.vs().caret_line.always_show),
            Message::SetCaretLineVisibleAlways => self.restyle(|vs| vs.caret_line.always_show = p.w_true()),
            Message::GetCaretLineHighlightSubLine => Reply::flag(self.vs().caret_line.sub_line),
            Message::SetCaretLineHighlightSubLine => self.restyle(|vs| vs.caret_line.sub_line = p.w_true()),
            Message::GetCaretLineFrame => Reply::int(self.vs().caret_line.frame),
            Message::SetCaretLineFrame => {
                self.set_appearance(p.w_int(), |vs| &mut vs.caret_line.frame);
                Done
            }
            Message::GetCaretLineBack => Reply::int(self.vs().element_colour_forced(Element::CaretLineBack).opaque_rgb()),
            Message::SetCaretLineBack => self.restyle(|vs| vs.set_element_rgb(Element::CaretLineBack, p.w_int())),
            Message::GetCaretLineLayer => Reply::int(self.vs().caret_line.layer.0),
            Message::SetCaretLineLayer => {
                if self.change_layer(Layer(p.w_int()), |vs| &mut vs.caret_line.layer) {
                    self.invalidate_style_redraw();
                }
                Done
            }
            Message::GetCaretLineBackAlpha => {
                let vs = self.vs();
                Self::alpha_value(vs.caret_line.layer, vs.element_colour(Element::CaretLineBack).unwrap_or_default())
            }
            Message::SetCaretLineBackAlpha => self.restyle(|vs| {
                vs.caret_line.layer = layer_for(p.w_int());
                if vs.element_colour(Element::CaretLineBack).is_some() {
                    vs.set_element_alpha(Element::CaretLineBack, p.w_int());
                }
            }),

            // White space, line ends, indentation and wrapping
            Message::GetViewWS => Reply::int(self.vs().view_whitespace.0),
            Message::SetViewWS => self.repaint(|vs| vs.view_whitespace = WhiteSpace(p.w_int())),
            Message::GetTabDrawMode => Reply::int(self.vs().tab_draw_mode.0),
            Message::SetTabDrawMode => {
                self.set_appearance(TabDrawMode(p.w_int()), |vs| &mut vs.tab_draw_mode);
                self.redraw();
                Done
            }
            Message::GetWhitespaceSize => Reply::int(self.vs().whitespace_size),
            Message::SetWhitespaceSize => self.repaint(|vs| vs.whitespace_size = p.w_int()),
            Message::GetViewEOL => Reply::flag(self.vs().view_eol),
            Message::SetViewEOL => {
                self.set_appearance(p.w_true(), |vs| &mut vs.view_eol);
                Done
            }
            Message::SetIndentationGuides => self.repaint(|vs| vs.view_indentation_guides = IndentView(p.w_int())),
            Message::GetIndentationGuides => Reply::int(self.vs().view_indentation_guides.0),
            Message::SetHighlightGuide => {
                if self.model().highlight_guide_column != p.w_int() || p.w > 0 {
                    self.model_mut().highlight_guide_column = p.w_int();
                    self.redraw();
                }
                Done
            }
            Message::GetHighlightGuide => Reply::int(self.model().highlight_guide_column),
            Message::SetControlCharSymbol => {
                self.set_appearance(p.w_int(), |vs| &mut vs.control_char_symbol);
                Done
            }
            Message::GetControlCharSymbol => Reply::int(self.vs().control_char_symbol),
            Message::SetWrapMode => {
                let changed = self.vs_mut().set_wrap_state(Wrap(p.w_int()));
                if changed {
                    self.model_mut().x_offset = 0;
                    self.container_needs_update(crate::sci::scintilla_types::Update::HScroll);
                    self.invalidate_style_redraw();
                    self.reconfigure_scroll_bars();
                }
                Done
            }
            Message::GetWrapMode => Reply::int(self.vs().wrap.state.0),
            Message::SetWrapVisualFlags => self.rewrap_if(|vs| vs.set_wrap_visual_flags(WrapVisualFlag(p.w_int()))),
            Message::GetWrapVisualFlags => Reply::int(self.vs().wrap.visual_flags.0),
            Message::SetWrapVisualFlagsLocation => self.restyle_if(|vs| vs.set_wrap_visual_flags_location(WrapVisualLocation(p.w_int()))),
            Message::GetWrapVisualFlagsLocation => Reply::int(self.vs().wrap.visual_flags_location.0),
            Message::SetWrapStartIndent => self.rewrap_if(|vs| vs.set_wrap_visual_start_indent(p.w_int())),
            Message::GetWrapStartIndent => Reply::int(self.vs().wrap.visual_start_indent),
            Message::SetWrapIndentMode => self.rewrap_if(|vs| vs.set_wrap_indent_mode(WrapIndentMode(p.w_int()))),
            Message::GetWrapIndentMode => Reply::int(self.vs().wrap.indent_mode.0),

            // Edges
            Message::GetEdgeColumn => Reply::int(self.vs().the_edge.column),
            Message::SetEdgeColumn => {
                self.set_appearance(p.w_int(), |vs| &mut vs.the_edge.column);
                Done
            }
            Message::GetEdgeMode => Reply::int(self.vs().edge_state.0),
            Message::SetEdgeMode => {
                self.set_appearance(EdgeVisualStyle(p.w_int()), |vs| &mut vs.edge_state);
                Done
            }
            Message::GetEdgeColour => Reply::int(self.vs().the_edge.colour.opaque_rgb()),
            Message::SetEdgeColour => {
                self.set_appearance(rgb(p.w as isize), |vs| &mut vs.the_edge.colour);
                Done
            }
            Message::MultiEdgeAddLine => self.restyle(|vs| vs.add_multi_edge(p.w_int(), rgb(p.l))),
            Message::MultiEdgeClearAll => self.restyle(|vs| vs.the_multi_edge = Vec::new()),
            Message::GetMultiEdgeColumn => Reply::int(self.vs().the_multi_edge.get(p.w).map_or(-1, |edge| edge.column)),

            // Marker definitions
            Message::MarkerDefine => self.change_marker_symbol(p, |marker| {
                marker.mark_type = MarkerSymbol(p.l_int());
                Ok(())
            })?,
            Message::MarkerSymbolDefined => Reply::int(self.vs().markers.get(p.w).map_or(0, |marker| marker.mark_type.0)),
            Message::MarkerSetFore => self.change_marker(p, |marker| marker.fore = rgb(p.l)),
            Message::MarkerSetBack => self.change_marker(p, |marker| marker.back = rgb(p.l)),
            Message::MarkerSetBackSelected => self.change_marker(p, |marker| marker.back_selected = rgb(p.l)),
            Message::MarkerSetForeTranslucent => self.change_marker(p, |marker| marker.fore = ColourRGBA::new(p.l_int())),
            Message::MarkerSetBackTranslucent => self.change_marker(p, |marker| marker.back = ColourRGBA::new(p.l_int())),
            Message::MarkerSetBackSelectedTranslucent => self.change_marker(p, |marker| marker.back_selected = ColourRGBA::new(p.l_int())),
            Message::MarkerSetStrokeWidth => self.change_marker(p, |marker| marker.stroke_width = p.l as f64 / 100.0),
            Message::MarkerEnableHighlight => {
                self.margin_view_mut().highlight_delimiter.set_enabled(p.w == 1);
                self.redraw_sel_margin();
                Done
            }
            Message::MarkerSetAlpha => {
                let layer = layer_for(p.l_int());
                let alpha = if layer == Layer::Base { Alpha::Opaque } else { Alpha(p.l_int()) };
                self.set_marker_appearance(p, alpha, |marker| &mut marker.alpha);
                self.set_marker_appearance(p, layer, |marker| &mut marker.layer);
                Done
            }
            Message::MarkerSetLayer => {
                self.set_marker_appearance(p, Layer(p.l_int()), |marker| &mut marker.layer);
                Done
            }
            Message::MarkerGetLayer => Reply::int(self.vs().markers.get(p.w).map_or(0, |marker| marker.layer.0)),
            Message::MarkerDefinePixmap => self.change_marker_symbol(p, |marker| {
                // SAFETY: an image in either of its two forms.
                marker.set_xpm(unsafe { Xpm::from_raw(p.l as *const c_char) }.map_err(|error| {
                    DocumentError::Failure(match error {
                        XpmError::Allocation => Status::BAD_ALLOC,
                        XpmError::Length => Status::FAILURE,
                    })
                })?);
                Ok(())
            })?,
            Message::RGBAImageSetWidth => {
                self.size_rgba_image.update(|size| crate::sci::geometry::Point::new(p.w as f64, size.y));
                Done
            }
            Message::RGBAImageSetHeight => {
                self.size_rgba_image.update(|size| crate::sci::geometry::Point::new(size.x, p.w as f64));
                Done
            }
            Message::RGBAImageSetScale => {
                self.scale_rgba_image.set(p.w as f32);
                Done
            }
            Message::MarkerDefineRGBAImage => {
                let size = self.size_rgba_image.get();
                let bytes = usize::try_from(trunc_i32(size.x).wrapping_mul(trunc_i32(size.y)).wrapping_mul(4)).unwrap_or(0);
                check_allocation(bytes, 1)?;
                self.change_marker_symbol(p, |marker| {
                    // SAFETY: null or four bytes for each pixel of the size set before.
                    let pixels = (p.l != 0).then(|| unsafe { slice::from_raw_parts(p.l as *const u8, bytes) });
                    marker.set_rgba_image(size, self.scale_rgba_image.get() / 100.0, pixels);
                    Ok(())
                })?
            }

            // Margins
            Message::SetMargins => {
                if p.w < 1000 {
                    self.vs_mut().ms.resize(p.w, MarginStyle::default());
                }
                Done
            }
            Message::GetMargins => Value(self.vs().ms.len() as isize),
            Message::SetMarginTypeN => self.change_margin(p, |margin| margin.style = MarginType(p.l_int())),
            Message::GetMarginTypeN => self.margin_value(p, |margin| margin.style.0),
            Message::SetMarginWidthN => {
                let width = self.vs().ms.get(p.w).map(|margin| margin.width);
                // Short-circuit if the width is unchanged, to avoid unnecessary redraw.
                if let Some(width) = width
                    && width as isize != p.l
                {
                    self.last_x_chosen.update(|x| x.wrapping_add(p.l_int().wrapping_sub(width)));
                    self.change_margin(p, |margin| margin.width = p.l_int());
                }
                Done
            }
            Message::GetMarginWidthN => self.margin_value(p, |margin| margin.width),
            Message::SetMarginMaskN => self.change_margin(p, |margin| margin.mask = p.l_int()),
            Message::GetMarginMaskN => self.margin_value(p, |margin| margin.mask),
            Message::SetMarginSensitiveN => self.change_margin(p, |margin| margin.sensitive = p.l_true()),
            Message::GetMarginSensitiveN => self.margin_value(p, |margin| i32::from(margin.sensitive)),
            Message::SetMarginCursorN => {
                if let Some(margin) = self.vs_mut().ms.get_mut(p.w) {
                    margin.cursor = CursorShape(p.l_int());
                }
                Done
            }
            Message::GetMarginCursorN => self.margin_value(p, |margin| margin.cursor.0),
            Message::SetMarginBackN => self.change_margin(p, |margin| margin.back = rgb(p.l)),
            Message::GetMarginBackN => self.margin_value(p, |margin| margin.back.opaque_rgb()),
            Message::GetMarginLeft => Reply::int(self.vs().left_margin_width),
            Message::GetMarginRight => Reply::int(self.vs().right_margin_width),
            Message::SetMarginLeft => {
                let previous = self.vs().left_margin_width;
                self.last_x_chosen.update(|x| x.wrapping_add(p.l_int().wrapping_sub(previous)));
                self.restyle(|vs| vs.left_margin_width = p.l_int())
            }
            Message::SetMarginRight => self.restyle(|vs| vs.right_margin_width = p.l_int()),
            Message::SetFoldMarginColour => {
                self.set_appearance(optional_colour(p.w, p.l), |vs| &mut vs.foldmargin_colour);
                Done
            }
            Message::SetFoldMarginHiColour => {
                self.set_appearance(optional_colour(p.w, p.l), |vs| &mut vs.foldmargin_highlight_colour);
                Done
            }

            // Indicator definitions
            Message::IndicSetStyle => self.restyle_if(|vs| vs.indicators.get_mut(p.w).is_some_and(|indicator| indicator.set_style(IndicatorStyle(p.l_int())))),
            Message::IndicGetStyle => self.indicator_value(p, |indicator| indicator.sac_normal.style.0),
            Message::IndicSetFore => self.restyle_if(|vs| vs.indicators.get_mut(p.w).is_some_and(|indicator| indicator.set_fore(rgb(p.l)))),
            Message::IndicGetFore => self.indicator_value(p, |indicator| indicator.sac_normal.fore.opaque_rgb()),
            Message::IndicSetHoverStyle => self.set_indicator_appearance(p, IndicatorStyle(p.l_int()), |indicator| &mut indicator.sac_hover.style),
            Message::IndicGetHoverStyle => self.indicator_value(p, |indicator| indicator.sac_hover.style.0),
            Message::IndicSetHoverFore => self.set_indicator_appearance(p, rgb(p.l), |indicator| &mut indicator.sac_hover.fore),
            Message::IndicGetHoverFore => self.indicator_value(p, |indicator| indicator.sac_hover.fore.opaque_rgb()),
            Message::IndicSetFlags => self.set_indicator_appearance(p, IndicFlag(p.l_int()), |indicator| &mut indicator.attributes),
            Message::IndicGetFlags => self.indicator_value(p, |indicator| indicator.flags().0),
            Message::IndicSetUnder => self.set_indicator_appearance(p, p.l_true(), |indicator| &mut indicator.under),
            Message::IndicGetUnder => self.indicator_value(p, |indicator| i32::from(indicator.under)),
            Message::IndicSetAlpha if valid_alpha(p.l) => self.set_indicator_appearance(p, p.l_int(), |indicator| &mut indicator.fill_alpha),
            Message::IndicGetAlpha => self.indicator_value(p, |indicator| indicator.fill_alpha),
            Message::IndicSetOutlineAlpha if valid_alpha(p.l) => self.set_indicator_appearance(p, p.l_int(), |indicator| &mut indicator.outline_alpha),
            Message::IndicGetOutlineAlpha => self.indicator_value(p, |indicator| indicator.outline_alpha),
            Message::IndicSetStrokeWidth if (0..=STROKE_WIDTH_MAX as isize).contains(&p.l) => {
                self.set_indicator_appearance(p, p.l as f64 / f64::from(STROKE_WIDTH_SCALE), |indicator| &mut indicator.stroke_width)
            }
            Message::IndicSetAlpha | Message::IndicSetOutlineAlpha | Message::IndicSetStrokeWidth => Done,
            // The only value of an indicator that does not return at once when there is none
            Message::IndicGetStrokeWidth if p.w >= self.vs().indicators.len() => Done,
            Message::IndicGetStrokeWidth => self.indicator_value(p, |indicator| lround(indicator.stroke_width * f64::from(STROKE_WIDTH_SCALE))),
            Message::BraceHighlightIndicator => {
                if (0..self.vs().indicators.len() as isize).contains(&p.l) {
                    let mut vs = self.vs_mut();
                    vs.brace_highlight_indicator_set = p.w_true();
                    vs.brace_highlight_indicator = p.l_int();
                }
                Done
            }
            Message::BraceBadLightIndicator => {
                if (0..self.vs().indicators.len() as isize).contains(&p.l) {
                    let mut vs = self.vs_mut();
                    vs.brace_bad_light_indicator_set = p.w_true();
                    vs.brace_bad_light_indicator = p.l_int();
                }
                Done
            }
            _ => Elsewhere,
        })
    }
}
