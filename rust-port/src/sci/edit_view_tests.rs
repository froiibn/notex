// Unit tests for the Rust port of Scintilla's EditView and MarginView (stage 4d).
// Ported from Scintilla source code by Neil Hodgson <neilh@scintilla.org>.
// The Scintilla License.txt file describes the conditions under which this software
// may be distributed.
//
// The differential tests against the original C++ are in
// tests/sci_edit_view_oracle_reference.rs; these check behaviour that can be stated by
// hand. Every byte is 10 pixels wide on their surface.

use std::sync::Arc;

use super::edit_model::{EditModel, EditModelViewport};
use super::edit_view::{valid_styled_text, CharacterRangeFull, DrawPhase, EditView, ModelView, Rectangle};
use super::geometry::{PRectangle, Point};
use super::margin_view::MarginView;
use super::position_cache::{PointDocument, PointEnd};
use super::scintilla_types::{AnnotationVisible, MarginType, PhasesDraw, Wrap};
use super::selection::{SelectionPosition, SelectionRange};
use super::surface::{set_platform, DefaultPlatform};
use super::view_layer_tests::CallLog;
use super::view_style::ViewStyle;
use super::{Line, Position};

#[derive(Default)]
struct Viewport {
    top_line: Line,
    origin: Point,
}

impl EditModelViewport for Viewport {
    fn top_line_of_main(&self) -> Line {
        self.top_line
    }
    fn get_visible_origin_in_main(&self) -> Point {
        self.origin
    }
    fn lines_on_screen(&self) -> Line {
        10
    }
}

struct Fixture {
    model: Box<EditModel>,
    viewport: Viewport,
    vs: ViewStyle,
    view: EditView,
}

const CLIENT: PRectangle = PRectangle::new(0.0, 0.0, 400.0, 200.0);

impl Fixture {
    fn new(text: &str) -> Self {
        set_platform(Arc::new(DefaultPlatform));
        let mut model = EditModel::new();
        model.reprs.set_default_representations(0);
        model.pdoc_mut().insert_string(0, text.as_bytes()).unwrap();
        let lines = model.pdoc().lines_total();
        model.pcs.insert_lines(0, lines - 1);
        let mut vs = ViewStyle::new(ViewStyle::BASIC_STYLE_SIZE);
        for margin in &mut vs.ms {
            margin.width = 0;
        }
        vs.left_margin_width = 0;
        vs.right_margin_width = 0;
        vs.refresh(&mut CallLog::default(), 4);
        let mut view = EditView::new();
        view.buffered_draw = false;
        Self { model, viewport: Viewport::default(), vs, view }
    }

    fn wrap(&mut self, width: i32) {
        self.vs.set_wrap_state(Wrap::Word);
        self.model.wrap_width = width;
        for line in 0..self.model.pdoc().lines_total() {
            let model = ModelView::new(&self.model, &self.viewport);
            let shared = self.view.retrieve_line_layout(line, &model);
            let mut ll = shared.lock().unwrap();
            self.view.layout_line(&model, &mut CallLog::default(), &self.vs, &mut ll, width);
            let height = ll.lines + self.model.pdoc().annotation_lines(line);
            drop(ll);
            self.model.pcs.set_height(line, height);
        }
    }

    fn paint(&mut self) -> CallLog {
        let mut window = CallLog::default();
        self.view.refresh_pix_maps(&mut CallLog::default(), &self.vs);
        self.view.paint_text(&mut window, &ModelView::new(&self.model, &self.viewport), &self.vs, CLIENT, CLIENT);
        window
    }

    fn location(&mut self, position: Position) -> Point {
        let model = ModelView::new(&self.model, &self.viewport);
        self.view.location_from_position(Some(&mut CallLog::default()), &model, SelectionPosition::at(position), 0, &self.vs, PointEnd::start, CLIENT)
    }

    fn position(&mut self, x: f64, y: f64) -> SelectionPosition {
        let model = ModelView::new(&self.model, &self.viewport);
        self.view.s_position_from_location(Some(&mut CallLog::default()), &model, PointDocument::new(x, y), false, false, true, &self.vs, CLIENT)
    }
}

#[test]
fn positions_and_points_correspond() {
    let mut f = Fixture::new("abcdef\nxyz\n");
    let height = f64::from(f.vs.line_height);
    assert_eq!(f.location(0), Point::new(0.0, 0.0));
    assert_eq!(f.location(3), Point::new(30.0, 0.0));
    assert_eq!(f.location(9), Point::new(20.0, height));
    for position in 0..11 {
        let at = f.location(position);
        assert_eq!(f.position(at.x + 1.0, at.y + 1.0), SelectionPosition::at(position));
    }
    // Past the end of a line there is virtual space, one space character at a time.
    let beyond = f.position(60.0 + 3.0 * f.vs.space_width, 1.0);
    assert_eq!((beyond.position(), beyond.virtual_space()), (6, 3));
}

#[test]
fn wrapped_lines_have_display_lines() {
    let mut f = Fixture::new("aaaa bbbb cccc\nd");
    f.wrap(60);
    assert_eq!(f.model.pcs.lines_displayed(), 4);
    let model = ModelView::new(&f.model, &f.viewport);
    let surface = &mut CallLog::default();
    let range = f.view.range_display_line(Some(surface), &model, 1, &f.vs);
    assert_eq!((range.start, range.end), (5, 10));
    assert_eq!(f.view.display_from_position(Some(surface), &model, 11, &f.vs), 2);
    assert_eq!(f.view.start_end_display_line(Some(surface), &model, 7, true, &f.vs), 5);
    assert_eq!(f.view.start_end_display_line(Some(surface), &model, 7, false, &f.vs), 9);
    assert_eq!(f.location(5), Point::new(0.0, f64::from(f.vs.line_height)));
}

#[test]
fn painting_draws_each_visible_line_once() {
    let mut f = Fixture::new("one\ntwo\nthree");
    for phases in [PhasesDraw::One, PhasesDraw::Two, PhasesDraw::Multiple] {
        f.view.phases_draw = phases;
        assert_eq!(f.paint().texts, [&b"one"[..], b"two", b"three"], "{phases:?}");
    }
    f.viewport.top_line = 2;
    assert_eq!(f.paint().texts, [b"three"]);
    f.viewport.top_line = 0;
    f.model.pcs.set_visible(1, 1, false);
    assert_eq!(f.paint().texts, [&b"one"[..], b"three"]);
    assert_eq!(f.view.line_width_max_seen, 50);
}

#[test]
fn buffered_painting_copies_the_lines() {
    let mut f = Fixture::new("one\ntwo\n");
    f.view.buffered_draw = true;
    assert!(f.paint().calls.is_empty(), "nothing can be drawn before the pixmap exists");
    f.view.pixmap_line = Some(Box::new(CallLog::default()));
    let window = f.paint();
    assert_eq!(window.count("copy"), 3);
    assert!(window.texts.is_empty());
    assert!(f.view.pixmap_line.is_some());
}

#[test]
fn folded_lines_and_annotations_show_their_text() {
    let mut f = Fixture::new("head\nbody\ntail");
    f.model.fold_display_text_style = super::edit_model::fold_display_text_style::STANDARD;
    f.model.set_default_fold_display_text(Some(b"..."));
    f.model.pcs.set_expanded(0, false);
    f.model.pcs.set_visible(1, 1, false);
    f.vs.annotation_visible = AnnotationVisible::Standard;
    f.model.pdoc_mut().annotation_set_text(2, Some(b"note\nmore"));
    f.model.pcs.set_height(2, 3);
    assert_eq!(f.paint().texts, [&b"head"[..], b"...", b"tail", b"note", b"more"]);
}

#[test]
fn every_selection_has_a_caret() {
    let mut f = Fixture::new("abc\ndef");
    let without = f.paint().count("fill_rectangle_aligned");
    f.model.caret.active = true;
    f.model.caret.on = true;
    f.model.sel.set_selection(SelectionRange::at(1));
    assert_eq!(f.paint().count("fill_rectangle_aligned"), without + 1);
    f.model.sel.add_selection(SelectionRange::at(5));
    assert_eq!(f.paint().count("fill_rectangle_aligned"), without + 2);
    f.view.additional_carets_visible = false;
    assert_eq!(f.paint().count("fill_rectangle_aligned"), without + 1);
}

#[test]
fn printing_gives_the_start_of_the_next_page() {
    let mut f = Fixture::new("1\n2\n3\n4\n5\n");
    let page = Rectangle { left: 0, top: 0, right: 300, bottom: f.vs.line_height * 2 };
    let mut start = 0;
    let mut pages = Vec::new();
    while start < 10 {
        let mut surface = CallLog::default();
        let range = CharacterRangeFull { cp_min: start, cp_max: 10 };
        start = f.view.format_range(true, range, page, &mut surface, &mut CallLog::default(), &mut f.model, &f.viewport, &f.vs);
        pages.push((start, surface.texts.concat()));
    }
    assert_eq!(pages, [(4, b"12".to_vec()), (8, b"34".to_vec()), (10, b"5".to_vec())]);
}

#[test]
fn margins_number_the_first_line_of_wrapped_text() {
    let mut f = Fixture::new("aaaa bbbb\nc");
    f.vs.ms[0].style = MarginType::Number;
    f.vs.ms[0].width = 30;
    f.vs.refresh(&mut CallLog::default(), 4);
    f.wrap(60);
    let mut margin = MarginView::new();
    let mut window = CallLog::default();
    margin.refresh_pix_maps(&mut CallLog::default(), &f.vs);
    margin.paint_margin(&mut window, 0, CLIENT, PRectangle::new(0.0, 0.0, 30.0, 200.0), &mut f.model, &f.viewport, &f.vs);
    assert_eq!(window.texts, [b"1", b"2"]);
}

#[test]
fn tab_stops_are_kept_for_each_line() {
    use super::position_cache::TabStopProvider;
    let mut view = EditView::new();
    assert_eq!(view.next_tabstop_pos(1, 5.0, 40.0), 40.0);
    assert!(view.add_tabstop(1, 25));
    assert_eq!(view.next_tabstop_pos(1, 5.0, 40.0), 25.0);
    assert_eq!(view.next_tabstop_pos(1, 24.0, 40.0), 40.0, "two pixels are kept before a tab stop");
    view.lines_added_or_removed(0, 2);
    assert_eq!((view.get_next_tabstop(1, 0), view.get_next_tabstop(3, 0)), (0, 25));
    view.lines_added_or_removed(0, -2);
    assert_eq!(view.get_next_tabstop(1, 0), 25);
    assert!(view.clear_tabstops(1));
    assert_eq!(view.get_next_tabstop(1, 0), 0);
}

#[test]
fn styled_text_with_unknown_styles_is_invalid() {
    let vs = ViewStyle::new(ViewStyle::BASIC_STYLE_SIZE);
    let mut text = super::document::StyledText { length: 2, text: Some(b"ab"), multiple_styles: false, style: 10, styles: Some(&[0, 20]) };
    assert!(valid_styled_text(&vs, 245, &text));
    assert!(!valid_styled_text(&vs, 246, &text));
    text.multiple_styles = true;
    assert!(valid_styled_text(&vs, 235, &text));
    assert!(!valid_styled_text(&vs, 236, &text));
}

#[test]
fn phases_go_from_back_to_carets() {
    assert!(DrawPhase::ALL.has(DrawPhase::BACK) && DrawPhase::ALL.has(DrawPhase::CARETS));
    assert!(!DrawPhase::TEXT.has(DrawPhase::BACK));
    assert_eq!(DrawPhase::ALL, DrawPhase(DrawPhase::CARETS.0 * 2 - 1));
}
