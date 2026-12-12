//! Differential tests of the Rust port of Scintilla's EditView and MarginView
//! (`src/sci/edit_view.rs` and its modules, `src/sci/margin_view.rs`) against the
//! originals compiled unchanged (`tests/native_sci_edit_view_oracle.cxx`).
//!
//! A seeded generator builds scripts of operations on one document, view style, model and
//! view: state changes as `Editor` makes them, then positions asked for, wrapping,
//! painting and printing. The port runs while the script is generated, so positions and
//! lines stay in range as the text changes; the original then runs the same script. Both
//! draw on the recording surface of `sci_view_oracle_reference`, and the logs, every
//! surface call with its arguments and every result, must agree bit for bit.
//!
//! Scintilla is Copyright 1998-2024 by Neil Hodgson <neilh@scintilla.org>; its
//! License.txt describes the conditions under which it may be distributed.

use std::cell::Cell;
use std::sync::Arc;

use super::sci_view_oracle_reference::{
    byte_width, compare_outcomes, font_id, l, lb, lcolour, li, log_len, log_truncate, lrect, ltext, metrics_of, name_nameless_styles, oracle_outcome,
    selection_from_script, set_default_font, Outcome, Reader, RecordingSurface, Rng, Script, SurfacePlatform, TestPlatform, ALLOCATIONS, LOG, PIXEL_DIVISIONS, PLATFORM,
};
use crate::sci::cell_buffer::LineEndType;
use crate::sci::document::{ForwardRange, StyledText};
use crate::sci::edit_model::{EditModel, EditModelViewport};
use crate::sci::edit_view::{draw_styled_text, draw_text_no_clip_phase, valid_styled_text, widest_line_width, CharacterRangeFull, DrawPhase, EditView, ModelView, Rectangle};
use crate::sci::geometry::{ColourRGBA, Interval, PRectangle, Point, Stroke, XYPosition};
use crate::sci::margin_view::MarginView;
use crate::sci::position_cache::{PointDocument, PointEnd, ValidLevel};
use crate::sci::scintilla_types::{
    Alpha, AnnotationVisible, CaretStyle, EOLAnnotationVisible, EdgeVisualStyle, Element, FontWeight, IndentView, IndicFlag, IndicatorStyle, Layer, LineCache, MarginType,
    MarkerSymbol, PrintOption, RepresentationAppearance, TabDrawMode, WhiteSpace, Wrap, WrapIndentMode, WrapVisualFlag, WrapVisualLocation,
};
use crate::sci::selection::{SelTypes, SelectionPosition};
use crate::sci::style::CaseForce;
use crate::sci::surface::{set_platform, IScreenLine, IScreenLineLayout, Surface};
use crate::sci::view_style::ViewStyle;
use crate::sci::{Line, Position};

unsafe extern "C" {
    fn notex_edit_view_oracle_run(ints: *const i64, n_ints: usize, reals: *const f64, n_reals: usize, text: *const u8, n_text: usize) -> i32;
}

/// The same fake layout of a screen line as the oracle's.
pub(super) struct FakeScreenLineLayout {
    x: Vec<XYPosition>,
}

impl FakeScreenLineLayout {
    pub(super) fn create(screen_line: &dyn IScreenLine) -> Box<dyn IScreenLineLayout> {
        let text = screen_line.text();
        ltext(text);
        li(screen_line.length() as i64);
        li(screen_line.representation_count() as i64);
        l(screen_line.width());
        l(screen_line.height());
        l(screen_line.tab_width());
        l(screen_line.tab_width_minimum_pixels());
        let mut x = vec![0.0];
        let mut end = 0.0;
        for (i, &byte) in text.iter().enumerate() {
            let width = screen_line.representation_width(i);
            let font = screen_line.font_of_position(i);
            l(width);
            l(font_id(font));
            end = if width > 0.0 {
                end + width
            } else if byte == b'\t' {
                screen_line.tab_position_after(end)
            } else {
                end + byte_width(&metrics_of(font), byte)
            };
            x.push(end);
        }
        Box::new(Self { x })
    }
}

impl IScreenLineLayout for FakeScreenLineLayout {
    fn position_from_x(&mut self, x_distance: XYPosition, char_position: bool) -> usize {
        l(17.0);
        l(x_distance);
        lb(char_position);
        let inside = |pair: &[f64]| x_distance < if char_position { pair[1] } else { (pair[0] + pair[1]) / 2.0 };
        self.x.windows(2).position(inside).unwrap_or(self.x.len() - 1)
    }
    fn x_from_position(&mut self, caret_position: usize) -> XYPosition {
        l(18.0);
        li(caret_position as i64);
        self.x[caret_position.min(self.x.len() - 1)]
    }
    fn find_range_intervals(&mut self, start: usize, end: usize) -> Vec<Interval> {
        l(19.0);
        li(start as i64);
        li(end as i64);
        let first = start.min(self.x.len() - 1);
        let last = end.min(self.x.len() - 1);
        if last > first + 2 {
            let middle = (first + last) / 2;
            return vec![Interval::new(self.x[middle], self.x[last]), Interval::new(self.x[first], self.x[middle])];
        }
        vec![Interval::new(self.x[first], self.x[last])]
    }
}

fn custom_tab_arrow(_surface: &mut dyn Surface, rc_tab: PRectangle, ymid: i32, vs_draw: &ViewStyle, stroke: Stroke) {
    l(200.0);
    lrect(rc_tab);
    li(i64::from(ymid));
    li(i64::from(vs_draw.line_height));
    lcolour(stroke.colour);
    l(stroke.width);
}

fn custom_wrap_marker(_surface: &mut dyn Surface, rc_place: PRectangle, is_end_marker: bool, wrap_colour: ColourRGBA) {
    l(201.0);
    lrect(rc_place);
    lb(is_end_marker);
    lcolour(wrap_colour);
}

struct Viewport {
    top_line: Line,
    origin: Point,
    lines_on_screen: Line,
}

impl EditModelViewport for Viewport {
    fn top_line_of_main(&self) -> Line {
        self.top_line
    }
    fn get_visible_origin_in_main(&self) -> Point {
        self.origin
    }
    fn lines_on_screen(&self) -> Line {
        self.lines_on_screen
    }
}

fn l_selection_position(sp: SelectionPosition) {
    li(sp.position() as i64);
    li(sp.virtual_space() as i64);
}

/// `std::string::c_str()`: text up to its first NUL.
fn c_str(text: &[u8]) -> &[u8] {
    text.split(|&b| b == 0).next().unwrap_or_default()
}

struct Run {
    model: Box<EditModel>,
    viewport: Viewport,
    vs: ViewStyle,
    view: EditView,
    margin_view: MarginView,
    null_surface: bool,
}

impl Run {
    fn new() -> Self {
        let mut model = EditModel::new();
        let code_page = model.pdoc().dbcs_code_page;
        model.reprs.set_default_representations(code_page);
        Self {
            model,
            viewport: Viewport { top_line: 0, origin: Point::default(), lines_on_screen: 10 },
            vs: ViewStyle::new(ViewStyle::BASIC_STYLE_SIZE),
            view: EditView::new(),
            margin_view: MarginView::new(),
            null_surface: false,
        }
    }

    fn invalidate_style_data(&mut self) {
        self.view.drop_graphics();
        self.margin_view.drop_graphics();
        self.view.llc.invalidate(ValidLevel::Invalid);
        self.view.pos_cache.clear();
    }

    fn lines_changed(&mut self, position: Position, lines_added: Line) {
        if lines_added == 0 {
            return;
        }
        let mut line_of_pos = self.model.pdoc().sci_line_from_position(position);
        if position > self.model.pdoc().line_start(line_of_pos) {
            line_of_pos += 1;
        }
        if lines_added > 0 {
            self.model.pcs.insert_lines(line_of_pos, lines_added);
        } else {
            self.model.pcs.delete_lines(line_of_pos, -lines_added);
        }
        self.view.lines_added_or_removed(line_of_pos, lines_added);
    }

    fn step(&mut self, s: &mut Reader<'_>) {
        let op = s.int();
        li(-1000 - i64::from(op));
        match op {
            ..30 => self.set_style(op, s),
            30..60 => {
                self.change_document(op, s);
                self.view.llc.invalidate(ValidLevel::CheckTextAndStyle);
            }
            60..80 => self.change_model(op, s),
            80..100 => self.change_view(op, s),
            _ => self.ask(op, s),
        }
    }

    fn set_style(&mut self, op: i32, s: &mut Reader<'_>) {
        let vs = &mut self.vs;
        match op {
            0 => {
                let style = &mut vs.styles[s.int() as usize];
                style.spec.size = s.int();
                style.spec.weight = FontWeight(s.int());
                style.spec.italic = s.b();
                style.fore = s.colour();
                style.back = s.colour();
                style.eol_filled = s.b();
                style.underline = s.b();
                style.case_force = match s.int() {
                    0 => CaseForce::Mixed,
                    1 => CaseForce::Upper,
                    2 => CaseForce::Lower,
                    _ => CaseForce::Camel,
                };
                style.visible = s.b();
                style.hotspot = s.b();
                style.spec.check_monospaced = s.b();
                let representation = s.t();
                style.invisible_representation = Default::default();
                let length = representation.len().min(style.invisible_representation.len() - 1);
                style.invisible_representation[..length].copy_from_slice(&representation[..length]);
            }
            1 => {
                let index = s.int() as usize;
                let name = s.t();
                vs.set_style_font_name(index, Some(name));
            }
            2 => {
                let margin = &mut vs.ms[s.int() as usize];
                margin.style = MarginType(s.int());
                margin.width = s.int();
                margin.mask = s.int();
                margin.back = s.colour();
            }
            3 => {
                let marker = &mut vs.markers[s.int() as usize];
                marker.mark_type = MarkerSymbol(s.int());
                marker.fore = s.colour();
                marker.back = s.colour();
                marker.back_selected = s.colour();
                marker.layer = Layer(s.int());
                marker.alpha = Alpha(s.int());
                marker.stroke_width = s.r();
            }
            4 => {
                let indicator = &mut vs.indicators[s.int() as usize];
                indicator.sac_normal.style = IndicatorStyle(s.int());
                indicator.sac_normal.fore = s.colour();
                indicator.sac_hover.style = IndicatorStyle(s.int());
                indicator.sac_hover.fore = s.colour();
                indicator.under = s.b();
                indicator.fill_alpha = s.int();
                indicator.outline_alpha = s.int();
                indicator.attributes = IndicFlag(s.int());
                indicator.stroke_width = s.r();
            }
            5 => {
                let element = Element(s.int());
                vs.set_element_colour(element, s.colour());
            }
            6 => {
                vs.reset_element(Element(s.int()));
            }
            7 => {
                vs.selection.visible = s.b();
                vs.selection.layer = Layer(s.int());
                vs.selection.eol_filled = s.b();
            }
            8 => {
                vs.caret.style = CaretStyle(s.int());
                vs.caret.width = s.int();
                vs.caret_line.layer = Layer(s.int());
                vs.caret_line.always_show = s.b();
                vs.caret_line.sub_line = s.b();
                vs.caret_line.frame = s.int();
            }
            9 => {
                vs.view_whitespace = WhiteSpace(s.int());
                vs.tab_draw_mode = TabDrawMode(s.int());
                vs.whitespace_size = s.int();
                vs.view_indentation_guides = IndentView(s.int());
                vs.view_eol = s.b();
            }
            10 => {
                vs.set_wrap_state(Wrap(s.int()));
                vs.set_wrap_visual_flags(WrapVisualFlag(s.int()));
                vs.set_wrap_visual_flags_location(WrapVisualLocation(s.int()));
                vs.set_wrap_visual_start_indent(s.int());
                vs.set_wrap_indent_mode(WrapIndentMode(s.int()));
            }
            11 => {
                vs.edge_state = EdgeVisualStyle(s.int());
                vs.the_edge.column = s.int();
                vs.the_edge.colour = s.colour();
                vs.the_multi_edge.clear();
                for _ in 0..s.int() {
                    let column = s.int();
                    vs.add_multi_edge(column, s.colour());
                }
            }
            12 => {
                vs.annotation_visible = AnnotationVisible(s.int());
                vs.annotation_style_offset = s.int();
                vs.eol_annotation_visible = EOLAnnotationVisible(s.int());
                vs.eol_annotation_style_offset = s.int();
                vs.margin_style_offset = s.int();
            }
            13 => {
                vs.brace_highlight_indicator_set = s.b();
                vs.brace_highlight_indicator = s.int();
                vs.brace_bad_light_indicator_set = s.b();
                vs.brace_bad_light_indicator = s.int();
            }
            14 => {
                vs.extra_ascent = s.int();
                vs.extra_descent = s.int();
                vs.zoom_level = s.int();
                vs.margin_number_padding = s.int();
                vs.ctrl_char_padding = s.int();
                vs.last_seg_italics_offset = s.int();
                vs.control_char_symbol = s.int();
            }
            15 => {
                vs.margin_inside = s.b();
                vs.left_margin_width = s.int();
                vs.right_margin_width = s.int();
            }
            16 => {
                let colour_set = s.b();
                let colour = s.colour();
                let highlight_set = s.b();
                let highlight = s.colour();
                vs.foldmargin_colour = colour_set.then_some(colour);
                vs.foldmargin_highlight_colour = highlight_set.then_some(highlight);
                vs.hotspot_underline = s.b();
            }
            17 => {
                let before = log_len();
                self.invalidate_style_data();
                name_nameless_styles(&mut self.vs);
                let tab_in_chars = self.model.pdoc().tab_in_chars;
                self.vs.refresh(&mut RecordingSurface, tab_in_chars);
                log_truncate(before);
                li(i64::from(self.vs.line_height));
                li(i64::from(self.vs.fixed_column_width));
                li(i64::from(self.vs.text_start));
                li(i64::from(self.vs.mask_in_line));
            }
            _ => {}
        }
    }

    fn change_document(&mut self, op: i32, s: &mut Reader<'_>) {
        let pdoc = self.model.pdoc_mut();
        match op {
            30 => {
                let position = s.i() as Position;
                let text = s.t();
                let lines = pdoc.lines_total();
                pdoc.insert_string(position, text).unwrap();
                let added = pdoc.lines_total() - lines;
                self.lines_changed(position, added);
            }
            31 => {
                let position = s.i() as Position;
                let length = s.i() as Position;
                let lines = pdoc.lines_total();
                pdoc.delete_chars(position, length);
                let added = pdoc.lines_total() - lines;
                self.lines_changed(position, added);
            }
            32 => {
                pdoc.start_styling(s.i() as Position);
                let styles = s.t();
                pdoc.set_styles(styles.len() as Position, styles);
            }
            33 => {
                let line = s.i() as Line;
                pdoc.set_level(line, s.int());
            }
            34 => {
                let line = s.i() as Line;
                pdoc.add_mark(line, s.int());
            }
            35 | 37 => {
                let line = s.i() as Line;
                let text = c_str(s.t());
                let kind = s.int();
                let style = s.int();
                let styles = s.t();
                if op == 35 {
                    pdoc.annotation_set_text(line, Some(text));
                    match kind {
                        1 => pdoc.annotation_set_style(line, style),
                        2 => pdoc.annotation_set_styles(line, styles),
                        _ => {}
                    }
                } else {
                    pdoc.margin_set_text(line, Some(text));
                    match kind {
                        1 => pdoc.margin_set_style(line, style),
                        2 => pdoc.margin_set_styles(line, styles),
                        _ => {}
                    }
                }
            }
            36 => {
                let line = s.i() as Line;
                pdoc.eol_annotation_set_text(line, Some(c_str(s.t())));
                pdoc.eol_annotation_set_style(line, s.int());
            }
            38 => {
                pdoc.decoration_set_current_indicator(s.int());
                let position = s.i() as Position;
                let value = s.int();
                pdoc.decoration_fill_range(position, value, s.i() as Position);
            }
            39 => {
                let line = s.i() as Line;
                pdoc.set_line_state(line, s.int());
            }
            40 => match s.int() {
                0 => {
                    pdoc.set_undo_collection(s.b());
                }
                1 => pdoc.change_history_set(s.b()),
                2 => pdoc.set_save_point(),
                3 => {
                    pdoc.undo().unwrap();
                    let lines = pdoc.lines_total();
                    self.model.pcs.clear();
                    self.model.pcs.insert_lines(0, lines - 1);
                    self.view.clear_all_tabstops();
                }
                4 => pdoc.begin_undo_action(false),
                5 => pdoc.end_undo_action(),
                6 => pdoc.delete_undo_history(),
                _ => {}
            },
            41 => {
                pdoc.tab_in_chars = s.int();
                pdoc.indent_in_chars = s.int();
            }
            42 => {
                let code_page = s.int();
                pdoc.set_dbcs_code_page(code_page);
                pdoc.set_line_end_types_allowed(if s.b() { LineEndType::Unicode } else { LineEndType::Default });
                self.model.reprs.set_default_representations(code_page);
            }
            _ => {}
        }
    }

    fn change_model(&mut self, op: i32, s: &mut Reader<'_>) {
        let model = &mut self.model;
        match op {
            60 => {
                model.in_overstrike = s.b();
                model.x_offset = s.int();
                model.caret.active = s.b();
                model.caret.on = s.b();
                model.has_focus = s.b();
                model.primary_selection = s.b();
                model.track_line_width = s.b();
            }
            61 => {
                let position = s.i() as Position;
                model.pos_drag = SelectionPosition::new(position, s.i() as Position);
            }
            62 => {
                model.braces = [s.i() as Position, s.i() as Position];
                model.braces_match_style = s.int();
                model.highlight_guide_column = s.int();
            }
            63 => {
                let sel_type = match s.int() {
                    0 => SelTypes::None,
                    1 => SelTypes::Stream,
                    2 => SelTypes::Rectangle,
                    3 => SelTypes::Lines,
                    _ => SelTypes::Thin,
                };
                model.sel = selection_from_script(s);
                model.sel.sel_type = sel_type;
            }
            64 => {
                model.bidirectional = s.int();
                self.invalidate_style_data();
            }
            65 => {
                model.fold_flags = s.int();
                model.fold_display_text_style = s.int();
                model.set_default_fold_display_text(Some(s.t()));
            }
            66 => {
                let kind = s.int();
                let line = s.i() as Line;
                match kind {
                    0 => {
                        let line_end = s.i() as Line;
                        model.pcs.set_visible(line, line_end, s.b());
                    }
                    1 => {
                        model.pcs.set_expanded(line, s.b());
                    }
                    2 => {
                        model.pcs.set_fold_display_text(line, Some(c_str(s.t())));
                    }
                    3 => {
                        model.pcs.set_height(line, s.int());
                    }
                    _ => model.pcs.show_all(),
                }
            }
            67 => {
                let start = s.i() as Position;
                model.hotspot = ForwardRange::new(start, s.i() as Position);
                model.hotspot_single_line = s.b();
                model.hover_indicator_pos = s.i() as Position;
                model.change_history_option = s.int();
            }
            68 => {
                model.wrap_width = s.int();
                self.view.llc.invalidate(ValidLevel::Positions);
            }
            69 => {
                let kind = s.int();
                let bytes = s.t();
                match kind {
                    0 => model.reprs.set_representation(bytes, s.t()),
                    1 => model.reprs.set_representation_appearance(bytes, RepresentationAppearance(s.int())),
                    2 => model.reprs.set_representation_colour(bytes, s.colour()),
                    3 => model.reprs.clear_representation(bytes),
                    _ => {
                        let code_page = model.pdoc().dbcs_code_page;
                        model.reprs.set_default_representations(code_page);
                    }
                }
                self.invalidate_style_data();
            }
            70 => {
                self.viewport.top_line = s.i() as Line;
                self.viewport.origin = Point::new(s.r(), s.r());
                self.viewport.lines_on_screen = s.i() as Line;
            }
            _ => {}
        }
    }

    fn change_view(&mut self, op: i32, s: &mut Reader<'_>) {
        let view = &mut self.view;
        let platform = |change: &mut dyn FnMut(&mut SurfacePlatform)| {
            let mut value = PLATFORM.get();
            change(&mut value);
            PLATFORM.set(value);
        };
        match op {
            80 => {
                lb(view.set_phases_draw(s.int()));
                view.buffered_draw = s.b();
                let threads = s.int();
                view.set_layout_threads(threads as u32);
                platform(&mut |platform| platform.quiet_measuring = threads > 1);
                view.additional_carets_blink = s.b();
                view.additional_carets_visible = s.b();
                view.ime_caret_block_override = s.b();
                view.draw_overstrike_caret = s.b();
                lb(view.lines_overlap());
            }
            81 => {
                let kind = s.int();
                let line = s.i() as Line;
                let x = s.int();
                match kind {
                    0 => lb(view.add_tabstop(line, x)),
                    1 => lb(view.clear_tabstops(line)),
                    2 => view.clear_all_tabstops(),
                    _ => {}
                }
                li(i64::from(view.get_next_tabstop(line, x)));
                use crate::sci::position_cache::TabStopProvider;
                l(view.next_tabstop_pos(line, f64::from(x) * 0.75, 37.5));
                view.llc.invalidate(ValidLevel::Positions);
            }
            82 => {
                view.llc.set_level(LineCache(s.int()));
                view.pos_cache.set_size(s.i() as usize);
                if s.b() {
                    view.invalidate_singles();
                }
            }
            83 => {
                view.print_parameters.magnification = s.int();
                view.print_parameters.colour_mode = PrintOption(s.int());
                view.print_parameters.wrap_state = Wrap(s.int());
            }
            84 => {
                view.custom_draw_tab_arrow = if s.b() { Some(custom_tab_arrow) } else { None };
                view.custom_draw_wrap_marker = if s.b() { Some(custom_wrap_marker) } else { None };
                self.margin_view.custom_draw_wrap_marker = if s.b() { Some(custom_wrap_marker) } else { None };
                view.tab_arrow_height = s.int();
                view.tab_width_minimum_pixels = s.int();
                let features = s.i() as u32;
                platform(&mut |platform| platform.features = features);
                PIXEL_DIVISIONS.set(s.int());
            }
            85 => {
                self.margin_view.highlight_delimiter.set_enabled(s.b());
                self.margin_view.wrap_marker_padding_right = s.int();
            }
            86 => self.null_surface = s.b(),
            _ => {}
        }
    }

    fn log_line_layout(&mut self, line: Line, width: i32) {
        let model = ModelView::new(&self.model, &self.viewport);
        let shared = self.view.retrieve_line_layout(line, &model);
        let mut ll = shared.lock().unwrap();
        self.view.layout_line(&model, &mut RecordingSurface, &self.vs, &mut ll, width);
        li(ll.validity as i64);
        li(i64::from(ll.lines));
        li(i64::from(ll.num_chars_in_line));
        li(i64::from(ll.num_chars_before_eol));
        li(i64::from(ll.width_line));
        l(ll.wrap_indent);
        li(i64::from(ll.x_highlight_guide));
        li(i64::from(ll.edge_column));
        for i in 0..=ll.num_chars_in_line as usize {
            l(ll.get_position(i as Position));
            li(i64::from(ll.chars[i]));
            li(i64::from(ll.styles[i]));
        }
        for i in 0..=ll.lines {
            li(i64::from(ll.line_start(i)));
        }
    }

    fn wrap_all(&mut self) {
        for line in 0..self.model.pdoc().lines_total() {
            let model = ModelView::new(&self.model, &self.viewport);
            let shared = self.view.retrieve_line_layout(line, &model);
            let mut ll = shared.lock().unwrap();
            self.view.layout_line(&model, &mut RecordingSurface, &self.vs, &mut ll, model.wrap_width);
            let mut height = ll.lines;
            if self.vs.annotation_visible != AnnotationVisible::Hidden {
                height += model.pdoc().annotation_lines(line);
            }
            li(i64::from(height));
            lb(self.model.pcs.set_height(line, height));
        }
        li(self.model.pcs.lines_displayed() as i64);
    }

    fn ask(&mut self, op: i32, s: &mut Reader<'_>) {
        let mut window = RecordingSurface;
        match op {
            100 => return self.wrap_all(),
            110 => {
                let line = s.i() as Line;
                return self.log_line_layout(line, s.int());
            }
            108 => {
                let top_line = s.i() as Line;
                let rc = s.rect();
                let rc_margin = s.rect();
                self.margin_view.refresh_pix_maps(&mut window, &self.vs);
                return self.margin_view.paint_margin(&mut window, top_line, rc, rc_margin, &mut self.model, &self.viewport, &self.vs);
            }
            109 => {
                let draw = s.b();
                let chrg = CharacterRangeFull { cp_min: s.i() as Position, cp_max: s.i() as Position };
                let rc = Rectangle { left: s.int(), top: s.int(), right: s.int(), bottom: s.int() };
                li(self.view.format_range(draw, chrg, rc, &mut window, &mut RecordingSurface, &mut self.model, &self.viewport, &self.vs) as i64);
                return;
            }
            _ => {}
        }
        let (view, vs) = (&mut self.view, &self.vs);
        let model = &ModelView::new(&self.model, &self.viewport);
        let surface: Option<&mut dyn Surface> = if self.null_surface { None } else { Some(&mut window) };
        match op {
            101 => {
                let position = s.i() as Position;
                let pos = SelectionPosition::new(position, s.i() as Position);
                let top_line = s.i() as Line;
                let pe = PointEnd(s.int());
                let pt = view.location_from_position(surface, model, pos, top_line, vs, pe, s.rect());
                l(pt.x);
                l(pt.y);
            }
            102 => {
                let range = view.range_display_line(surface, model, s.i() as Line, vs);
                li(range.start as i64);
                li(range.end as i64);
            }
            103 => {
                let pt = PointDocument::new(s.r(), s.r());
                let (can_return_invalid, char_position, virtual_space) = (s.b(), s.b(), s.b());
                l_selection_position(view.s_position_from_location(surface, model, pt, can_return_invalid, char_position, virtual_space, vs, s.rect()));
            }
            104 => {
                let line = s.i() as Line;
                l_selection_position(view.s_position_from_line_x(surface, model, line, s.int(), vs));
            }
            105 => li(view.display_from_position(surface, model, s.i() as Position, vs) as i64),
            106 => {
                let position = s.i() as Position;
                li(view.start_end_display_line(surface, model, position, s.b(), vs) as i64);
            }
            107 => {
                let rc_area = s.rect();
                let rc_client = s.rect();
                view.refresh_pix_maps(&mut window, vs);
                if view.buffered_draw && view.pixmap_line.is_none() {
                    view.pixmap_line = Some(window.allocate_pix_map(rc_client.width() as i32, vs.line_height));
                }
                view.paint_text(&mut window, model, vs, rc_area, rc_client);
                li(i64::from(view.line_width_max_seen));
                lb(view.pixmap_line.is_some());
            }
            111 => {
                let text = s.t();
                let multiple_styles = s.b();
                let style = s.int() as usize;
                let styles = s.t();
                let st = StyledText { length: text.len(), text: Some(text), multiple_styles, style, styles: Some(styles) };
                let offset = s.int() as usize;
                let valid = valid_styled_text(vs, offset, &st);
                lb(valid);
                let phase = DrawPhase(s.int());
                let rc = s.rect();
                let start = s.i() as usize;
                let length = s.i() as usize;
                if valid {
                    li(i64::from(widest_line_width(&mut window, vs, offset, &st)));
                    draw_styled_text(&mut window, vs, offset, rc, &st, start, length, phase);
                }
                draw_text_no_clip_phase(&mut window, rc, &vs.styles[style], rc.top + 3.5, text, phase);
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------- generator

/// What the scripts of one test vary.
#[derive(Clone, Copy)]
struct Profile {
    /// Percentage of long lines, which are laid out in several parts.
    long_lines: usize,
    threads: i64,
    bidirectional: bool,
    steps: usize,
    /// Share of steps that paint, ask positions, paint margins and print, in order.
    weights: [usize; 4],
}

const PROFILE: Profile = Profile { long_lines: 3, threads: 1, bidirectional: false, steps: 40, weights: [25, 30, 12, 5] };

/// Builds a script while the port runs it.
struct Generator {
    rng: Rng,
    script: Script,
    run: Run,
    cursor: (usize, usize, usize),
    /// Where each step starts in the log, with its operation.
    steps: Vec<(usize, i64)>,
    code_page: i64,
    single_font: bool,
}

thread_local! {
    /// What the last script was, for the message when the port panics.
    static CURRENT: Cell<(u64, i64)> = const { Cell::new((0, 0)) };
}

struct PanicNote;
impl Drop for PanicNote {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let (seed, op) = CURRENT.get();
            eprintln!("seed {seed}, operation {op}");
        }
    }
}

impl Generator {
    fn new(seed: u64) -> Self {
        set_platform(Arc::new(TestPlatform));
        set_default_font(b"Verdana", 8);
        PIXEL_DIVISIONS.set(1);
        PLATFORM.set(SurfacePlatform { features: u32::MAX, quiet_measuring: false, quiet_fonts: false, screen_line_layout: Some(FakeScreenLineLayout::create) });
        LOG.with(|log| log.borrow_mut().clear());
        ALLOCATIONS.with(|allocations| allocations.borrow_mut().clear());
        let mut rng = Rng::new(seed);
        let single_font = rng.chance(60);
        CURRENT.set((seed, 0));
        Self { rng, script: Script::default(), run: Run::new(), cursor: (0, 0, 0), steps: Vec::new(), code_page: 0, single_font }
    }

    /// Runs the operation that was added to the script since the last call.
    fn step(&mut self) {
        let (i, r, t) = self.cursor;
        let mut reader = Reader::new(&self.script);
        (reader.i, reader.r, reader.t) = (i, r, t);
        let op = self.script.ints[i];
        CURRENT.set((CURRENT.get().0, op));
        self.steps.push((log_len(), op));
        self.run.step(&mut reader);
        self.cursor = (reader.i, reader.r, reader.t);
        assert_eq!(self.cursor, (self.script.ints.len(), self.script.reals.len(), self.script.text.len()), "operation {op} read all of its values");
    }

    fn length(&self) -> i64 {
        self.run.model.pdoc().length() as i64
    }
    fn lines(&self) -> i64 {
        self.run.model.pdoc().lines_total() as i64
    }
    fn displayed(&self) -> i64 {
        self.run.model.pcs.lines_displayed() as i64
    }
    fn position(&mut self) -> i64 {
        let length = self.length();
        self.rng.range(0, length)
    }
    /// A position near the lines that are painted.
    fn visible_position(&mut self) -> i64 {
        if self.rng.chance(30) {
            return self.position();
        }
        let line = self.visible_line();
        let pdoc = self.run.model.pdoc();
        let (start, end) = (pdoc.line_start(line as Line) as i64, pdoc.line_start(line as Line + 1) as i64);
        self.rng.range(start, end)
    }
    fn line(&mut self) -> i64 {
        let lines = self.lines();
        self.rng.range(0, lines - 1)
    }
    fn visible_line(&mut self) -> i64 {
        let displayed = self.displayed();
        let top = (self.run.viewport.top_line as i64).min(displayed - 1);
        let line = self.rng.range(top, (top + 10).min(displayed - 1));
        (self.run.model.pcs.doc_from_display(line as Line) as i64).min(self.lines() - 1)
    }
    fn colour(&mut self) -> i64 {
        let colour = self.rng.colour();
        if self.rng.chance(60) { i64::from((colour as u32 | 0xFF00_0000) as i32) } else { colour }
    }
    fn b(&mut self, percent: usize) -> i64 {
        i64::from(self.rng.chance(percent))
    }
    fn style_number(&mut self) -> i64 {
        self.rng.range(0, 7)
    }

    fn text(&mut self, length: usize, line_ends: bool) -> Vec<u8> {
        let mut text = Vec::new();
        while text.len() < length {
            let rng = &mut self.rng;
            match rng.below(22) {
                0 | 1 if line_ends => text.extend_from_slice(b"\r\n"),
                2 if line_ends => text.push(b'\n'),
                3 if line_ends => text.push(b'\r'),
                4..=6 => text.push(b' '),
                7 | 8 => text.push(b'\t'),
                9 => text.push(rng.range(0, 31) as u8),
                10 | 11 if self.code_page == 65001 => {
                    let samples: [&str; 9] = ["é", "한", "😀", "e\u{301}", "\u{2028}", "\u{85}", "ﬁ", "\u{feff}", "שלום"];
                    let sample = samples[rng.below(samples.len())];
                    if line_ends || !(sample == "\u{2028}" || sample == "\u{85}") {
                        text.extend_from_slice(sample.as_bytes());
                    }
                }
                10 | 11 if self.code_page != 0 => {
                    text.push(rng.range(0x81, 0xFE) as u8);
                    text.push(rng.range(0x40, 0xFE) as u8);
                }
                12 => text.push(rng.range(0x80, 0xFF) as u8),
                13 => text.extend_from_slice(b",.;:-"),
                14 => text.extend_from_slice([&b"("[..], b")", b"{", b"}"][rng.below(4)]),
                15 => text.extend(std::iter::repeat_n(b' ', rng.below(9))),
                _ => {
                    for _ in 0..rng.range(1, 12) {
                        text.push(b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJ0123456789"[rng.below(46)]);
                    }
                }
            }
        }
        if !line_ends {
            text.retain(|&b| b != b'\r' && b != b'\n' && b != 0);
        }
        text
    }

    fn insert(&mut self, position: i64, text: &[u8]) {
        self.script.i(30).i(position).t(text);
        self.step();
    }

    /// Styles in runs, as a lexer gives them.
    fn style_range(&mut self, position: i64, length: i64) {
        let mut styles = Vec::new();
        while (styles.len() as i64) < length {
            let style = if self.rng.chance(3) { self.rng.range(32, 39) } else { self.style_number() };
            let count = 1 + self.rng.below(14);
            styles.extend(std::iter::repeat_n(style as u8, count));
        }
        styles.truncate(length as usize);
        self.script.i(32).i(position).t(&styles);
        self.step();
    }

    fn change_style(&mut self) {
        let op = self.rng.range(0, 16);
        self.style_operation(op);
    }

    fn style_operation(&mut self, op: i64) {
        self.script.i(op);
        match op {
            0 => {
                let style = if self.rng.chance(25) { self.rng.range(32, 39) } else { self.style_number() };
                let weight = [400, 700][self.rng.below(2)];
                let representation: &[u8] = [&b""[..], b".", b"...", "…".as_bytes()][self.rng.below(4)];
                let values = [
                    style,
                    self.rng.range(6, 18) * 100,
                    weight,
                    self.b(25),
                    self.colour(),
                    self.colour(),
                    self.b(25),
                    self.b(20),
                    if self.rng.chance(70) { 0 } else { self.rng.range(1, 3) },
                    self.b(88),
                    self.b(15),
                    self.b(20),
                ];
                for value in values {
                    self.script.i(value);
                }
                self.script.t(representation);
            }
            1 => {
                let names: [&[u8]; 3] = [b"Verdana", b"Mono", b"Other"];
                let name = if self.single_font { names[0] } else { names[self.rng.below(3)] };
                let style = if self.rng.chance(40) { 32 } else { self.style_number() };
                self.script.i(style).t(name);
            }
            2 => {
                let (index, kind) = (self.rng.range(0, 4), self.rng.range(0, 6));
                let width = if self.rng.chance(40) { 0 } else { self.rng.range(1, 50) };
                let mask = match self.rng.below(4) {
                    0 => 0,
                    1 => 0xFE00_0000_u32 as i32,
                    2 => -1,
                    _ => self.rng.next() as i32,
                };
                let colour = self.colour();
                self.script.i(index).i(kind).i(width).i(i64::from(mask)).i(colour);
            }
            3 => {
                let index = if self.rng.chance(50) { self.rng.range(21, 31) } else { self.rng.range(0, 31) };
                let kind = if self.rng.chance(5) { 10000 + self.rng.range(33, 126) } else { self.rng.range(0, 35) };
                let (fore, back, selected) = (self.colour(), self.colour(), self.colour());
                let layer = self.rng.range(0, 2);
                let alpha = if self.rng.chance(40) { 256 } else { self.rng.range(0, 255) };
                let stroke = self.rng.real(0.5, 3.0);
                self.script.i(index).i(kind).i(fore).i(back).i(selected).i(layer).i(alpha).r(stroke);
            }
            4 => {
                let index = if self.rng.chance(40) { self.rng.range(36, 43) } else { self.rng.range(0, 7) };
                let style = if self.rng.chance(20) { 17 } else { self.rng.range(0, 22) };
                let hover = if self.rng.chance(50) { style } else { self.rng.range(0, 22) };
                let (fore, hover_fore) = (self.colour(), self.colour());
                let values = [index, style, fore, hover, hover_fore, self.b(40), self.rng.range(0, 255), self.rng.range(0, 255), self.b(20)];
                let stroke = self.rng.real(0.5, 3.0);
                for value in values {
                    self.script.i(value);
                }
                self.script.r(stroke);
            }
            5 | 6 => {
                const ELEMENTS: [i64; 23] = [0, 1, 2, 3, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 40, 41, 50, 60, 61, 70, 71, 80, 81];
                let element = if self.rng.chance(25) { 50 } else { ELEMENTS[self.rng.below(ELEMENTS.len())] };
                self.script.i(element);
                if op == 5 {
                    let colour = self.colour();
                    self.script.i(colour);
                }
            }
            7 => {
                let values = [self.b(92), self.rng.range(0, 2), self.b(40)];
                for value in values {
                    self.script.i(value);
                }
            }
            8 => {
                let style = [0, 1, 1, 2, 2][self.rng.below(5)] | [0, 0x10, 0, 0x20][self.rng.below(4)] | if self.rng.chance(25) { 0x100 } else { 0 };
                let values = [style, self.rng.range(0, 4), self.rng.range(0, 2), self.b(60), self.b(50), if self.rng.chance(50) { 0 } else { self.rng.range(1, 4) }];
                for value in values {
                    self.script.i(value);
                }
            }
            9 => {
                let values = [self.rng.range(0, 3), self.rng.range(0, 2), self.rng.range(0, 4), self.rng.range(0, 3), self.b(50)];
                for value in values {
                    self.script.i(value);
                }
            }
            10 => {
                let values = [self.rng.range(0, 3), self.rng.range(0, 7), self.rng.range(0, 3), self.rng.range(0, 6), self.rng.range(0, 3)];
                for value in values {
                    self.script.i(value);
                }
            }
            11 => {
                let (state, column, colour) = (self.rng.range(0, 3), self.rng.range(0, 60), self.colour());
                let edges = self.rng.range(0, 3);
                self.script.i(state).i(column).i(colour).i(edges);
                for _ in 0..edges {
                    let (column, colour) = (self.rng.range(-1, 60), self.colour());
                    self.script.i(column).i(colour);
                }
            }
            12 => {
                let offset = |rng: &mut Rng| if rng.chance(70) { 0 } else { rng.range(0, 32) };
                let annotation = self.rng.range(0, 3);
                let first = offset(&mut self.rng);
                // The end of line annotation styles combine the shapes of both ends.
                let eol_styles = [0, 1, 2, 0x100, 0x101, 0x102, 0x110, 0x111, 0x112, 0x120, 0x121, 0x122];
                let eol = eol_styles[self.rng.below(eol_styles.len())];
                let (second, third) = (offset(&mut self.rng), offset(&mut self.rng));
                self.script.i(annotation).i(first).i(eol).i(second).i(third);
            }
            13 => {
                let values = [self.b(50), self.rng.range(0, 7), self.b(50), self.rng.range(0, 7)];
                for value in values {
                    self.script.i(value);
                }
            }
            14 => {
                let symbol = if self.rng.chance(80) { 0 } else { self.rng.range(32, 126) };
                let values =
                    [self.rng.range(-1, 4), self.rng.range(-1, 4), self.rng.range(-3, 6), self.rng.range(0, 5), self.rng.range(0, 5), self.rng.range(0, 4), symbol];
                for value in values {
                    self.script.i(value);
                }
            }
            15 => {
                let values = [self.b(80), self.rng.range(0, 5), self.rng.range(0, 5)];
                for value in values {
                    self.script.i(value);
                }
            }
            _ => {
                let values = [self.b(50), self.colour(), self.b(50), self.colour(), self.b(50)];
                for value in values {
                    self.script.i(value);
                }
            }
        }
        self.step();
    }

    fn refresh(&mut self) {
        self.script.i(17);
        self.step();
    }

    fn change_document(&mut self) {
        match self.rng.below(16) {
            0..=2 => {
                let length = self.rng.below(30);
                let text = self.text(length, true);
                let position = self.visible_position();
                self.insert(position, &text);
                if self.rng.chance(70) {
                    self.style_range(position, text.len() as i64);
                }
            }
            3 | 4 => {
                let position = self.visible_position();
                let length = self.rng.range(0, 40).min(self.length() - position);
                self.script.i(31).i(position).i(length);
                self.step();
            }
            5 => {
                let position = self.visible_position();
                let length = self.rng.range(0, 60).min(self.length() - position);
                self.style_range(position, length);
            }
            6 => {
                // Folding: a range of lines with a header
                let line = self.visible_line();
                let mut level = 0x400 + self.rng.range(0, 2);
                for offset in 0..self.rng.range(2, 8) {
                    if line + offset >= self.lines() {
                        break;
                    }
                    let flags = [0, 0, 0x2000, 0x1000][self.rng.below(4)];
                    self.script.i(33).i(line + offset).i(level | flags);
                    self.step();
                    if flags == 0x2000 {
                        level += 1;
                    } else if self.rng.chance(25) {
                        level = (level - 1).max(0x400);
                    }
                }
            }
            7 => {
                for _ in 0..self.rng.range(1, 3) {
                    let (line, marker) = (self.visible_line(), self.rng.range(0, 31));
                    self.script.i(34).i(line).i(marker);
                    self.step();
                }
            }
            8 | 9 => {
                let op = if self.rng.chance(50) { 35 } else { 37 };
                let line = self.visible_line();
                let mut text = Vec::new();
                for part in 0..self.rng.range(0, 3) {
                    if part > 0 {
                        text.push(b'\n');
                    }
                    let length = self.rng.below(24);
                    text.extend(self.text(length, false));
                }
                // The original reads a style after the end of its data when the text is
                // empty or its last line is, and it has individual styles; the port
                // takes style 0.
                let kind = if text.is_empty() || text.ends_with(b"\n") { 1 } else { self.rng.range(0, 2) };
                let style = if self.rng.chance(95) { self.style_number() } else { 255 };
                let styles: Vec<u8> = (0..text.len()).map(|i| ((i / 3) % 8) as u8).collect();
                self.script.i(op).i(line).t(&text).i(kind).i(style).t(&styles);
                self.step();
            }
            10 => {
                let line = self.visible_line();
                let length = self.rng.below(24);
                let text = self.text(length, false);
                let style = self.style_number();
                self.script.i(36).i(line).t(&text).i(style);
                self.step();
            }
            11..=13 => {
                let position = self.visible_position();
                let length = self.rng.range(0, 40).min(self.length() - position);
                let (indicator, value) = (self.rng.range(0, 7), if self.rng.chance(20) { 0 } else { self.rng.range(1, 0x1FF_FFFF) });
                self.script.i(38).i(indicator).i(position).i(value).i(length);
                self.step();
            }
            14 => {
                let (line, state) = (self.visible_line(), self.rng.range(-3, 100_000));
                self.script.i(39).i(line).i(state);
                self.step();
            }
            _ => {
                if self.rng.chance(50) {
                    self.script.i(40).i(2);
                } else {
                    self.script.i(40).i(3);
                }
                self.step();
            }
        }
    }

    fn change_model(&mut self, profile: &Profile) {
        match self.rng.below(14) {
            0 => {
                let x_offset = if self.rng.chance(60) { 0 } else { self.rng.range(1, 60) };
                let values = [60, self.b(30), x_offset, self.b(85), self.b(85), self.b(70), self.b(75), self.b(40)];
                for value in values {
                    self.script.i(value);
                }
            }
            1 => {
                let drag = if self.rng.chance(60) { -1 } else { self.visible_position() };
                let space = self.rng.range(0, 3);
                self.script.i(61).i(drag).i(space);
            }
            2 => {
                let first = self.visible_position();
                let second = if self.rng.chance(30) { -1 } else { self.visible_position() };
                let (style, column) = (self.rng.range(34, 35), self.rng.range(0, 12));
                self.script.i(62).i(first).i(second).i(style).i(column);
            }
            3..=6 => self.selection(),
            7 => {
                let flags = [0, 2, 4, 8, 0x10, 0x1E, 0x40, 0x80][self.rng.below(8)];
                let style = self.rng.range(0, 2);
                let text: &[u8] = [&b""[..], b"...", "접힘".as_bytes()][self.rng.below(3)];
                self.script.i(65).i(flags).i(style).t(text);
            }
            8 | 9 => return self.fold(),
            10 => {
                let start = self.visible_position();
                let end = (start + self.rng.range(0, 30)).min(self.length());
                let hover = if self.rng.chance(40) { -1 } else { self.visible_position() };
                let option = [0, 1, 3, 5, 7, 7][self.rng.below(6)];
                let single = self.b(50);
                self.script.i(67).i(start).i(end).i(single).i(hover).i(option);
            }
            // Line ends without a representation. For a line over 2000 bytes the original
            // needs one for each control character.
            11 if profile.long_lines < 20 && self.rng.chance(25) => {
                let bytes: &[u8] = [&b"\n"[..], b"\r\n", b"\r"][self.rng.below(3)];
                self.script.i(69).i(3).t(bytes);
            }
            11 => {
                let bytes: &[u8] = [&b"\t"[..], b"\x01", b"a", b"\r\n", "é".as_bytes(), b"\x85", b"\n", b"{"][self.rng.below(8)];
                let kind = [0, 1, 2, 4][self.rng.below(4)];
                self.script.i(69).i(kind).t(bytes);
                match kind {
                    0 => {
                        self.script.t(["X", "long", "한", "→"][self.rng.below(4)].as_bytes());
                    }
                    1 => {
                        let appearance = self.rng.range(0, 0x11) & 0x11;
                        self.script.i(appearance);
                    }
                    2 => {
                        let colour = self.colour();
                        self.script.i(colour);
                    }
                    _ => {}
                }
            }
            12 if profile.bidirectional => {
                let value = self.rng.range(0, 2);
                self.script.i(64).i(value);
            }
            _ => self.scroll(),
        }
        self.step();
    }

    fn selection(&mut self) {
        let sel_type = [1, 1, 2, 3, 4][self.rng.below(5)];
        let mut ranges = Vec::new();
        if (sel_type == 2 || sel_type == 4) && self.rng.chance(80) {
            // A rectangle: one range for each line, with virtual space
            let line = self.visible_line();
            let (first, second) = (self.rng.range(0, 20), self.rng.range(0, 20));
            for line in line..(line + self.rng.range(1, 6)).min(self.lines()) {
                let pdoc = self.run.model.pdoc();
                let (start, end) = (pdoc.line_start(line as Line) as i64, pdoc.line_end(line as Line) as i64);
                let place = |column: i64| ((start + column).min(end), (start + column - end).max(0));
                ranges.push((place(first), place(second)));
            }
        } else {
            for _ in 0..[1, 1, 2, 4][self.rng.below(4)] {
                let caret = self.visible_position();
                let anchor = match self.rng.below(4) {
                    0 => caret,
                    1 => self.visible_position(),
                    _ => (caret + self.rng.range(-30, 30)).clamp(0, self.length()),
                };
                let space = |generator: &mut Self, position: i64| {
                    let pdoc = generator.run.model.pdoc();
                    if pdoc.is_line_end_position(position as Position) && generator.rng.chance(30) { generator.rng.range(0, 6) } else { 0 }
                };
                let (caret_space, anchor_space) = (space(self, caret), space(self, anchor));
                ranges.push(((caret, caret_space), (anchor, anchor_space)));
            }
        }
        self.script.i(63).i(sel_type).i(ranges.len() as i64);
        for ((caret, caret_space), (anchor, anchor_space)) in &ranges {
            self.script.i(*caret).i(*caret_space).i(*anchor).i(*anchor_space);
        }
        let main = self.rng.below(ranges.len()) as i64;
        self.script.i(main);
    }

    fn fold(&mut self) {
        let line = self.visible_line();
        match self.rng.below(8) {
            6 | 7 if line + 4 < self.lines() => {
                // A contracted block inside another one, before a line that may be blank,
                // drawn with markers that show which part of a highlighted block they are
                let (after, last) = ([0x1401, 0x1402, 0x401][self.rng.below(3)], [0x400, 0x401][self.rng.below(2)]);
                for marker in [25, 30] {
                    let symbol = [13, 19][self.rng.below(2)]; // BoxPlusConnected, CirclePlusConnected
                    let (fore, back, selected) = (self.colour(), self.colour(), self.colour());
                    self.script.i(3).i(marker).i(symbol).i(fore).i(back).i(selected).i(0).i(256).r(1.0);
                    self.step();
                }
                for (offset, level) in [0x2400, 0x2401, 0x402, after, last].into_iter().enumerate() {
                    self.script.i(33).i(line + offset as i64).i(level);
                    self.step();
                }
                self.script.i(66).i(1).i(line + 1).i(0);
                self.step();
                self.script.i(66).i(0).i(line + 2).i(line + 2).i(0);
                self.step();
                let caret = self.run.model.pdoc().line_start((line + self.rng.range(0, 3)) as Line) as i64;
                self.script.i(63).i(1).i(1).i(caret).i(0).i(caret).i(0).i(0);
            }
            0..=2 if line + 1 < self.lines() => {
                // Contract a header and hide what is below it
                let last = (line + self.rng.range(1, 5)).min(self.lines() - 1);
                let show = self.b(30);
                self.script.i(66).i(1).i(line).i(show);
                self.step();
                self.script.i(66).i(0).i(line + 1).i(last).i(show);
            }
            3 => {
                let length = self.rng.below(12);
                let text = self.text(length, false);
                self.script.i(66).i(2).i(line).t(&text);
            }
            4 => {
                self.script.i(66).i(4).i(0);
            }
            _ => {
                let show = self.b(50);
                self.script.i(66).i(1).i(line).i(show);
            }
        }
        self.step();
    }

    fn scroll(&mut self) {
        let top = if self.rng.chance(40) { 0 } else { self.rng.range(0, self.displayed() - 1) };
        let (x, y) = if self.rng.chance(80) { (0.0, 0.0) } else { (self.rng.real(0.0, 20.0), self.rng.real(0.0, 60.0)) };
        let lines = self.rng.range(1, 30);
        self.script.i(70).i(top).r(x).r(y).i(lines);
    }

    fn wrap(&mut self) {
        let width = match self.rng.below(4) {
            0 => 0x7FF_FFFF,
            1 => self.rng.range(1, 60),
            _ => self.rng.range(60, 400),
        };
        self.script.i(68).i(width);
        self.step();
        self.script.i(100);
        self.step();
    }

    fn change_view(&mut self, profile: &Profile) {
        match self.rng.below(8) {
            0..=2 => {
                let values = [80, self.rng.range(0, 2), self.b(50), profile.threads, self.b(50), self.b(80), self.b(15), self.b(80)];
                for value in values {
                    self.script.i(value);
                }
            }
            3 | 4 => {
                let (kind, line, x) = (self.rng.range(0, 3), self.visible_line(), self.rng.range(1, 300));
                self.script.i(81).i(kind).i(line).i(x);
            }
            5 => {
                let (level, size, invalidate) = (self.rng.range(0, 3), [0, 1, 64, 1024][self.rng.below(4)], self.b(50));
                self.script.i(82).i(level).i(size).i(invalidate);
            }
            6 => {
                let features = if self.rng.chance(50) { 0x3F } else { self.rng.range(0, 0x3F) } | if profile.threads > 1 { 0x20 } else { 0 };
                let values = [84, self.b(20), self.b(20), self.b(20), self.rng.range(1, 6), self.rng.range(1, 4), features, self.rng.range(1, 2)];
                for value in values {
                    self.script.i(value);
                }
            }
            _ => {
                let (enabled, padding) = (self.b(70), self.rng.range(0, 5));
                self.script.i(85).i(enabled).i(padding);
            }
        }
        self.step();
    }

    fn client_rectangle(&mut self) -> PRectangle {
        let (width, height) = (self.rng.range(40, 500), self.rng.range(20, 260));
        PRectangle::new(0.0, 0.0, width as f64, height as f64)
    }

    fn paint(&mut self) {
        let client = self.client_rectangle();
        let area = if self.rng.chance(60) {
            client
        } else {
            let (left, top) = (self.rng.real(0.0, client.right), self.rng.real(0.0, client.bottom));
            PRectangle::new(left, top, left + self.rng.real(1.0, 200.0), top + self.rng.real(1.0, 100.0))
        };
        self.script.i(107).rect(area).rect(client);
        self.step();
    }

    fn ask_position(&mut self) {
        let client = self.client_rectangle();
        match self.rng.below(8) {
            0 | 1 => {
                let position = if self.rng.chance(4) { -1 } else { self.visible_position() };
                let (space, end) = (if self.rng.chance(70) { 0 } else { self.rng.range(1, 5) }, self.rng.range(0, 3));
                let top = self.run.viewport.top_line as i64;
                self.script.i(101).i(position).i(space).i(top).i(end).rect(client);
            }
            2 => {
                let line = self.rng.range(-1, self.displayed());
                self.script.i(102).i(line);
            }
            3 | 4 => {
                let line_height = i64::from(self.run.vs.line_height);
                // Above the first line the original reads before its line starts in
                // bidirectional mode.
                let lowest = if self.run.model.bidirectional_enabled() { 0.0 } else { -20.0 };
                let (x, y) = (self.rng.real(-20.0, 520.0), self.rng.real(lowest, (self.displayed().min(40) * line_height + 40) as f64));
                let values = [self.b(30), self.b(50), self.b(40)];
                self.script.i(103).r(x).r(y);
                for value in values {
                    self.script.i(value);
                }
                self.script.rect(client);
            }
            5 => {
                let (line, x) = (self.visible_line(), self.rng.range(-20, 600));
                self.script.i(104).i(line).i(x);
            }
            6 => {
                let position = self.visible_position();
                self.script.i(105).i(position);
            }
            _ => {
                let (position, start) = (self.visible_position(), self.b(50));
                self.script.i(106).i(position).i(start);
            }
        }
        self.step();
    }

    fn paint_margin(&mut self) {
        let client = self.client_rectangle();
        let width = f64::from(self.run.vs.fixed_column_width) + if self.rng.chance(20) { 5.0 } else { 0.0 };
        let margin = PRectangle::new(0.0, if self.rng.chance(60) { 0.0 } else { self.rng.real(0.0, 60.0) }, width, client.bottom);
        let top = self.run.viewport.top_line as i64;
        self.script.i(108).i(top).rect(client).rect(margin);
        self.step();
    }

    fn print(&mut self) {
        let (magnification, mode, wrap) = (self.rng.range(-3, 4), self.rng.range(0, 5), self.rng.range(0, 3));
        self.script.i(83).i(magnification).i(mode).i(wrap);
        self.step();
        let start = self.position();
        let end = self.rng.range(start, self.length());
        let (left, top) = (self.rng.range(0, 60), self.rng.range(0, 60));
        let (right, bottom) = (left + self.rng.range(100, 600), top + self.rng.range(20, 400));
        let draw = self.b(80);
        self.script.i(109).i(draw).i(start).i(end).i(left).i(top).i(right).i(bottom);
        self.step();
    }

    fn styled_text(&mut self) {
        let length = self.rng.range(1, 30) as usize;
        let mut text = self.text(length, false);
        for _ in 0..self.rng.below(3) {
            let place = self.rng.below(text.len() + 1);
            text.insert(place, b'\n');
        }
        if text.is_empty() {
            text.push(b'x');
        }
        let styles: Vec<u8> = text.iter().map(|_| self.rng.range(0, 7) as u8).collect();
        let (multiple, style) = (self.b(60), self.style_number());
        let offset = if self.rng.chance(80) { self.rng.range(0, 30) } else { self.rng.range(245, 255) };
        let phase = [1, 4, 0x1FF, 0][self.rng.below(4)];
        let rc = self.client_rectangle();
        let start = self.rng.below(text.len());
        let count = self.rng.below(text.len() - start + 1);
        self.script.i(111).t(&text).i(multiple).i(style).t(&styles).i(offset).i(phase).rect(rc).i(start as i64).i(count as i64);
        self.step();
    }

    fn generate(&mut self, profile: &Profile) {
        self.code_page = if profile.bidirectional { 65001 } else { [0, 65001, 65001, 932, 936, 949, 950, 1361][self.rng.below(8)] };
        let line_ends = self.b(50);
        self.script.i(42).i(self.code_page).i(line_ends);
        self.step();
        let (tab, indent) = (self.rng.range(1, 8), self.rng.range(0, 8));
        self.script.i(41).i(tab).i(indent);
        self.step();
        self.script.i(40).i(0).i(0);
        self.step();
        for _ in 0..self.rng.range(1, 14) {
            let length = if self.rng.chance(profile.long_lines) { self.rng.range(500, 6500) } else { self.rng.range(0, 160) };
            let mut text = self.text(length as usize, profile.long_lines < 20);
            text.extend_from_slice([&b"\r\n"[..], b"\n", b"\r"][self.rng.below(3)]);
            let position = if self.rng.chance(80) { self.length() } else { self.position() };
            self.insert(position, &text);
        }
        let length = self.length();
        if self.rng.chance(85) {
            let styled = if self.rng.chance(80) { length } else { self.rng.range(0, length) };
            self.style_range(0, styled);
        }
        self.script.i(40).i(0).i(1);
        self.step();
        if self.rng.chance(60) {
            self.script.i(40).i(1).i(1);
            self.step();
            self.script.i(67).i(0).i(0).i(0).i(-1).i(7);
            self.step();
        }
        for op in 0..17 {
            for _ in 0..self.rng.below(if op <= 5 { 5 } else { 2 }) {
                self.style_operation(op);
            }
        }
        self.refresh();
        for _ in 0..self.rng.below(10) {
            self.change_document();
        }
        if profile.bidirectional {
            let value = self.rng.range(1, 2);
            self.script.i(64).i(value);
            self.step();
        }
        for _ in 0..self.rng.below(12) {
            self.change_model(profile);
        }
        self.script.i(80).i(self.rng.range(0, 2)).i(0).i(profile.threads).i(1).i(1).i(0).i(1);
        self.step();
        for _ in 0..self.rng.below(4) {
            self.change_view(profile);
        }
        if self.rng.chance(60) {
            self.wrap();
        }
        let [paint, position, margin, print] = profile.weights;
        for _ in 0..profile.steps {
            let choice = self.rng.below(100);
            if choice < paint {
                self.paint();
            } else if choice < paint + position {
                self.ask_position();
            } else if choice < paint + position + margin {
                self.paint_margin();
            } else if choice < paint + position + margin + print {
                // Printing realises its fonts again, in an order the original only
                // defines for a single font name.
                if self.single_font {
                    self.print();
                }
            } else {
                match self.rng.below(12) {
                    0 => {
                        self.change_style();
                        self.refresh();
                        if self.rng.chance(50) {
                            self.wrap();
                        }
                    }
                    1..=4 => self.change_document(),
                    5..=7 => self.change_model(profile),
                    8 => self.change_view(profile),
                    9 => self.wrap(),
                    10 => {
                        let (line, width) = (self.line(), if self.rng.chance(50) { 0x7FF_FFFF } else { self.rng.range(1, 400) });
                        self.script.i(110).i(line).i(width);
                        self.step();
                    }
                    _ => self.styled_text(),
                }
            }
        }
        // Without a surface only what needs no layout is answered
        self.script.i(86).i(1);
        self.step();
        for _ in 0..4 {
            self.ask_position();
        }
    }

    fn finish(self) -> (Script, Outcome, Vec<(usize, i64)>) {
        let mut allocations = ALLOCATIONS.with(|allocations| allocations.borrow().clone());
        allocations.sort_by(f64::total_cmp);
        (self.script, Outcome { status: 0, log: LOG.with(|log| log.borrow().clone()), allocations }, self.steps)
    }
}

#[derive(Default)]
struct Totals {
    scripts: usize,
    steps: usize,
    values: usize,
    by_operation: std::collections::BTreeMap<i64, usize>,
}

fn compare_scripts(what: &str, seeds: std::ops::Range<u64>, profile: &Profile) {
    let _note = PanicNote;
    let mut totals = Totals::default();
    for seed in seeds {
        let mut generator = Generator::new(seed);
        generator.generate(profile);
        let (script, actual, steps) = generator.finish();
        let status = unsafe {
            notex_edit_view_oracle_run(script.ints.as_ptr(), script.ints.len(), script.reals.as_ptr(), script.reals.len(), script.text.as_ptr(), script.text.len())
        };
        let expected = oracle_outcome(status);
        let differs = (0..expected.log.len().max(actual.log.len())).find(|&i| expected.log.get(i).map(|v| v.to_bits()) != actual.log.get(i).map(|v| v.to_bits()));
        let place = differs.map_or_else(String::new, |index| {
            let step = steps.partition_point(|&(start, _)| start <= index).saturating_sub(1);
            format!(" step {step} operation {} which starts at {}", steps[step].1, steps[step].0)
        });
        totals.values += compare_outcomes(&expected, &actual, &format!("{what}, seed {seed}{place}"));
        totals.scripts += 1;
        totals.steps += steps.len();
        for (_, op) in steps {
            *totals.by_operation.entry(op).or_default() += 1;
        }
    }
    PLATFORM.set(SurfacePlatform { features: u32::MAX, quiet_measuring: false, quiet_fonts: false, screen_line_layout: None });
    eprintln!("{what}: {} scripts, {} steps, {} values compared; steps by operation {:?}", totals.scripts, totals.steps, totals.values, totals.by_operation);
}

#[test]
fn edit_view_matches_original() {
    compare_scripts("edit view", 0..2000, &PROFILE);
}

#[test]
fn edit_view_hit_testing_matches_original() {
    compare_scripts("hit testing", 10_000..10_800, &Profile { steps: 80, weights: [2, 78, 0, 0], ..PROFILE });
}

#[test]
fn edit_view_bidirectional_matches_original() {
    compare_scripts("bidirectional", 20_000..20_600, &Profile { bidirectional: true, weights: [35, 40, 2, 0], ..PROFILE });
}

#[test]
fn edit_view_with_layout_threads_matches_original() {
    for threads in [2, 4, 16] {
        let seeds = 30_000 + threads as u64 * 1000;
        compare_scripts(&format!("{threads} layout threads"), seeds..seeds + 20, &Profile { long_lines: 30, threads, steps: 12, ..PROFILE });
    }
}

#[test]
fn margin_view_matches_original() {
    compare_scripts("margin view", 40_000..40_600, &Profile { weights: [0, 0, 60, 0], ..PROFILE });
}

#[test]
fn printing_matches_original() {
    compare_scripts("printing", 50_000..50_800, &Profile { steps: 30, weights: [3, 2, 0, 60], ..PROFILE });
}
