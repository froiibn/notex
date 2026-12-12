// Unit tests of the Rust editor model (stage 4b). The expected values follow the original
// Scintilla classes; tests/sci_edit_model_oracle_reference.rs compares long random
// operation sequences with the original C++ directly.

use std::rc::Rc;

use super::case_convert::{case_convert, case_convert_string, case_convert_string_owned, converter_for, CaseConversion, ICaseConverter};
use super::document::ViewState;
use super::edit_model::{
    bidirectional, change_history_option, fold_display_text_style, undo_selection_history_option, EditModel, UndoRedo,
    STYLE_BRACE_BAD,
};
use super::key_map::{key_mod, keys, message, KeyMap, KeyModifiers, MAP_DEFAULT};
use super::selection::{InSelection, SelTypes, Selection, SelectionPosition, SelectionRange, SelectionSegment};

fn sp(position: isize, virtual_space: isize) -> SelectionPosition {
    SelectionPosition::new(position, virtual_space)
}

fn range(caret: isize, anchor: isize) -> SelectionRange {
    SelectionRange::from_positions(caret, anchor)
}

#[test]
fn selection_position_orders_and_moves_like_the_original() {
    assert_eq!(SelectionPosition::default().position(), -1);
    assert_eq!(sp(4, -3).virtual_space(), 0);
    assert!(sp(3, 9) < sp(4, 0));
    assert!(sp(4, 1) > sp(4, 0));
    // Insertion at the position consumes virtual space first.
    let mut p = sp(10, 3);
    p.move_for_insert_delete(true, 10, 5, false);
    assert_eq!((p.position(), p.virtual_space()), (13, 0));
    let mut p = sp(10, 3);
    p.move_for_insert_delete(true, 10, 5, true);
    assert_eq!((p.position(), p.virtual_space()), (15, 0));
    let mut p = sp(10, 2);
    p.move_for_insert_delete(false, 4, 3, false);
    assert_eq!((p.position(), p.virtual_space()), (7, 2));
    let mut p = sp(10, 2);
    p.move_for_insert_delete(false, 8, 5, false);
    assert_eq!((p.position(), p.virtual_space()), (8, 0));
    let mut p = sp(10, 2);
    p.set_virtual_space(-1);
    assert_eq!(p.virtual_space(), 2);
    p.add_virtual_space(-5);
    assert_eq!(p.virtual_space(), 2);
    assert_eq!(p.virtual_space_width(1.5), 3.0);
    assert_eq!(sp(5, 0).to_string(), "5");
    assert_eq!(sp(5, 7).to_string(), "5v7");
}

#[test]
fn selection_range_trims_contains_and_intersects() {
    let r = range(10, 4);
    assert_eq!(r.length(), 6);
    assert!(r.contains(4) && r.contains(10) && !r.contains(11));
    assert!(r.contains_character(9) && !r.contains_character(10));
    assert_eq!(r.start().position(), 4);
    assert_eq!(r.end().position(), 10);
    assert_eq!(r.intersect(SelectionSegment::from_positions(8, 20)), SelectionSegment::from_positions(8, 10));
    assert_eq!(r.intersect(SelectionSegment::from_positions(11, 20)), SelectionSegment::default());
    // Trim end, trim start, cover and covered.
    let mut t = range(10, 4);
    assert!(!t.trim(range(8, 12)));
    assert_eq!((t.anchor.position(), t.caret.position()), (4, 8));
    let mut t = range(4, 10);
    assert!(!t.trim(range(2, 6)));
    assert_eq!((t.caret.position(), t.anchor.position()), (6, 10));
    let mut t = range(5, 8);
    assert!(t.trim(range(2, 12)));
    let mut t = range(2, 12);
    assert!(t.trim(range(5, 8)));
    assert_eq!(t.caret.position(), 2);
    // Moving keeps the selected length for insertion at the start.
    let mut m = range(10, 4);
    m.move_for_insert_delete(true, 4, 3);
    assert_eq!((m.anchor.position(), m.caret.position()), (7, 13));
    let mut v = SelectionRange::new(sp(5, 4), sp(5, 2));
    v.minimize_virtual_space();
    assert_eq!((v.caret.virtual_space(), v.anchor.virtual_space()), (2, 2));
    assert!(v.back_space_virtual());
    assert_eq!(v.caret.virtual_space(), 1);
    assert_eq!(range(3, 3).to_string(), "3");
    assert_eq!(range(9, 3).to_string(), "3-9");
    assert_eq!(SelectionRange::new(sp(9, 2), sp(3, 0)).to_string(), "3-9v2");
}

#[test]
fn selection_adds_trims_drops_and_rotates() {
    let mut sel = Selection::new();
    assert_eq!((sel.count(), sel.main(), sel.sel_type), (1, 0, SelTypes::Stream));
    sel.set_selection(range(5, 2));
    sel.add_selection(range(20, 10));
    sel.add_selection(range(30, 25));
    assert_eq!((sel.count(), sel.main()), (3, 2));
    // A new range covering an additional one removes it.
    sel.add_selection(range(1, 8));
    assert_eq!(sel.count(), 3);
    assert_eq!(sel.to_string(), "#2,10-20,25-30,8-1");
    assert_eq!(sel.character_in_selection(26), InSelection::Additional);
    assert_eq!(sel.character_in_selection(3), InSelection::Main);
    assert_eq!(sel.character_in_selection(40), InSelection::None);
    sel.rotate_main();
    assert_eq!(sel.main(), 0);
    sel.drop_selection(0);
    assert_eq!((sel.count(), sel.main()), (2, 1));
    sel.move_positions(true, 0, 5);
    assert_eq!(sel.to_string(), "#1,30-35,13-6");
    sel.move_positions(false, 0, 10);
    assert_eq!(sel.to_string(), "#1,20-25,3-0");
    assert_eq!(sel.limits(), SelectionSegment::from_positions(0, 25));
    assert_eq!(sel.length(), 8);
    sel.drop_additional_ranges();
    assert_eq!(sel.to_string(), "3-0");
    sel.clear();
    assert_eq!(sel.to_string(), "0");
}

#[test]
fn selection_tentative_and_duplicates() {
    let mut sel = Selection::new();
    sel.set_selection(range(4, 0));
    sel.tentative_selection(range(10, 2));
    assert!(sel.tentative());
    assert_eq!(sel.to_string(), "#1,0-2,2-10");
    sel.tentative_selection(range(12, 8));
    assert_eq!(sel.to_string(), "#1,0-4,8-12");
    sel.commit_tentative();
    assert!(!sel.tentative());
    let mut dup = Selection::new();
    dup.add_selection_without_trim(SelectionRange::at(0));
    dup.add_selection_without_trim(SelectionRange::at(3));
    dup.add_selection_without_trim(SelectionRange::at(0));
    dup.remove_duplicates();
    assert_eq!((dup.count(), dup.main()), (2, 1));
    let mut short = Selection::from_serialized(b"40-50,60").unwrap();
    short.truncate(45);
    assert_eq!(short.to_string(), "40-45,45");
}

#[test]
fn selection_serialization_round_trips_and_rejects_bad_input() {
    for text in ["0", "5-9", "#1,3-1,7v2-9v4", "R#2,4v1-10v3", "T7-2", "L3-9,12"] {
        let sel = Selection::from_serialized(text.as_bytes()).unwrap();
        assert_eq!(sel.to_string(), text, "{text}");
    }
    let rect = Selection::from_serialized(b"R#2,4-10,99").unwrap();
    assert!(rect.is_rectangular());
    assert_eq!((rect.count(), rect.main()), (3, 2));
    assert_eq!(rect.rectangular_copy(), range(10, 4));
    // Main clamped to the ranges present.
    assert_eq!(Selection::from_serialized(b"#9,1,2").unwrap().main(), 1);
    // Parse failures after the first range give an empty selection at 0.
    for text in ["1,x", "1-", "3v", "#1,2,-", "1,99999999999999999999"] {
        let sel = Selection::from_serialized(text.as_bytes()).unwrap();
        assert_eq!((sel.to_string().as_str(), sel.count()), ("0", 1), "{text}");
    }
    // Where the original keeps no range at all, one empty range at 0 remains.
    for (text, kind) in [("", SelTypes::Stream), ("L", SelTypes::Lines), ("#3,", SelTypes::Stream), ("x", SelTypes::Stream), ("R", SelTypes::Stream)] {
        let sel = Selection::from_serialized(text.as_bytes()).unwrap();
        assert_eq!((sel.count(), sel.main(), sel.main_caret(), sel.sel_type), (1, 0, 0, kind), "{text:?}");
    }
    // Signed values and negative virtual space are read as the original reads them.
    let negative = Selection::from_serialized(b"-4v-2--1").unwrap();
    assert_eq!(negative.range(0).anchor.position(), -4);
    assert_eq!(negative.range(0).anchor.virtual_space(), -2);
    assert_eq!(negative.range(0).caret.position(), -1);
    assert!(Selection::from_serialized(b"R#18446744073709551615,1").is_err());
}

#[test]
fn key_map_holds_the_default_table() {
    assert_eq!(MAP_DEFAULT.len(), 77);
    let mut map = KeyMap::new();
    assert_eq!(map.get_key_map().len(), 77);
    assert_eq!(map.find(keys::DOWN, key_mod::NORM), message::LINE_DOWN);
    assert_eq!(map.find(i32::from(b'Y'), key_mod::CTRL), message::REDO);
    assert_eq!(map.find(i32::from(b'U'), key_mod::CSHIFT), message::UPPER_CASE);
    assert_eq!(map.find(keys::BACK, key_mod::ALT), message::UNDO);
    assert_eq!(map.find(keys::DOWN, key_mod::META), 0);
    map.assign_cmd_key(keys::DOWN, key_mod::NORM, 9999);
    assert_eq!(map.find(keys::DOWN, key_mod::NORM), 9999);
    let first = *map.get_key_map().keys().next().unwrap();
    assert_eq!(first, KeyModifiers::new(keys::ESCAPE, key_mod::NORM));
    map.clear();
    assert!(map.get_key_map().is_empty());
    assert_eq!(map.find(keys::DOWN, key_mod::NORM), 0);
}

#[test]
fn case_convert_matches_known_conversions() {
    assert_eq!(case_convert(i32::from(b'A'), CaseConversion::Lower), Some(&b"a"[..]));
    assert_eq!(case_convert(i32::from(b'a'), CaseConversion::Upper), Some(&b"A"[..]));
    assert_eq!(case_convert(i32::from(b'a'), CaseConversion::Lower), None);
    assert_eq!(case_convert(-1, CaseConversion::Fold), None);
    assert_eq!(case_convert(0xDF, CaseConversion::Upper), Some("SS".as_bytes()));
    assert_eq!(case_convert(0x390, CaseConversion::Fold), Some("\u{3b9}\u{308}\u{301}".as_bytes()));
    let mut buffer = [0u8; 16];
    let length = case_convert_string(&mut buffer, "Straße\u{130}".as_bytes(), CaseConversion::Upper);
    assert_eq!(&buffer[..length], "STRASSE\u{130}".as_bytes());
    assert_eq!(converter_for(CaseConversion::Lower).case_convert_string(&mut buffer, b"AB\xff\xc3"), 4);
    assert_eq!(&buffer[..4], b"ab\xff\xc3");
    // A result that exactly fills the buffer reports no space, as in the original.
    assert_eq!(case_convert_string(&mut buffer[..2], b"AB", CaseConversion::Lower), 0);
    assert_eq!(case_convert_string_owned(b"Hello", CaseConversion::Upper), b"HELLO");
    assert_eq!(case_convert_string_owned("\u{390}".as_bytes(), CaseConversion::Upper), b"");
}

#[test]
fn edit_model_starts_like_the_original() {
    let model = EditModel::new();
    assert!(!model.in_overstrike && !model.has_focus && model.primary_selection && model.hotspot_single_line);
    assert_eq!(model.braces, [-1, -1]);
    assert_eq!(model.braces_match_style, STYLE_BRACE_BAD);
    assert_eq!(model.pos_drag.position(), -1);
    assert_eq!(model.hover_indicator_pos, -1);
    assert_eq!(model.wrap_width, super::position_cache::LineLayout::WRAP_WIDTH_INFINITE);
    assert_eq!(model.caret.period, 500);
    assert_eq!(model.pdoc().ref_count(), 1);
    assert!(model.get_default_fold_display_text().is_none());
    assert!(!model.bidirectional_enabled());
}

#[test]
fn edit_model_fold_text_selection_and_marks() {
    let mut model = EditModel::new();
    // Change history starts only while there is nothing to undo.
    model.pdoc_mut().change_history_set(true);
    model.pdoc_mut().insert_string(0, b"one\ntwo\nthree").unwrap();
    model.pcs.insert_lines(1, 2);
    model.set_default_fold_display_text(Some(b"...\0ignored"));
    assert_eq!(model.get_default_fold_display_text(), Some(&b"..."[..]));
    model.pcs.set_expanded(1, false);
    assert_eq!(model.get_fold_display_text(1), None);
    model.fold_display_text_style = fold_display_text_style::BOXED;
    assert_eq!(model.get_fold_display_text(1), Some(&b"..."[..]));
    assert_eq!(model.get_fold_display_text(0), None);
    model.pcs.set_fold_display_text(1, Some(b"{2}"));
    assert_eq!(model.get_fold_display_text(1), Some(&b"{2}"[..]));
    model.set_default_fold_display_text(Some(b""));
    assert!(model.get_default_fold_display_text().is_none());

    model.sel.set_selection(range(6, 2));
    assert_eq!(model.line_end_in_selection(0), InSelection::Main);
    assert_eq!(model.line_end_in_selection(1), InSelection::None);
    model.sel.add_selection(SelectionRange::single(sp(7, 3)));
    assert_eq!(model.virtual_space_for_line(1), 3);

    model.pdoc_mut().add_mark(1, 4);
    assert_eq!(model.get_mark(1), 1 << 4);
    let plain = model.get_mark(1);
    model.change_history_option = change_history_option::MARKERS;
    assert_ne!(model.get_mark(1), plain);

    model.bidirectional = bidirectional::R2L;
    assert!(model.bidirectional_enabled() && model.bidirectional_r2l());
    model.pdoc_mut().set_dbcs_code_page(932);
    assert!(!model.bidirectional_enabled());
    assert_eq!(model.current_surface_mode().code_page, 932);
}

#[test]
fn edit_model_keeps_selection_history_in_the_document() {
    let mut model = EditModel::new();
    model.ensure_model_state();
    assert!(model.model_state.is_none());
    model.change_undo_selection_history(undo_selection_history_option::ENABLED);
    model.ensure_model_state();
    let state = model.model_state.clone().unwrap();
    let key = model.view_key();
    assert!(model.pdoc().get_view_state(key).is_some());

    model.sel.set_selection(range(3, 1));
    state.remember_selection_for_undo(0, &model.sel);
    state.remember_selection_onto_stack(1, 7);
    state.remember_selection_onto_stack(3, 7);
    state.remember_selection_for_redo_onto_stack(1, &model.sel, 9);
    assert_eq!(state.selection_from_stack(1, UndoRedo::Undo).selection, "1-3");
    assert_eq!(state.selection_from_stack(1, UndoRedo::Redo).top_line, 9);
    assert_eq!(state.selection_from_stack(3, UndoRedo::Undo).selection, "");
    // Truncation only from an index that is present.
    state.truncate_undo(0);
    assert_eq!(state.history_for_undo.borrow().stack.len(), 1);
    state.truncate_undo(1);
    assert!(state.history_for_undo.borrow().stack.is_empty());

    // A model whose state was dropped finds the same state in the document again.
    model.model_state = None;
    model.ensure_model_state();
    assert!(Rc::ptr_eq(model.model_state.as_ref().unwrap(), &state));

    // A view state of another type is not taken.
    struct Other;
    impl ViewState for Other {
        fn truncate_undo(&self, _index: i32) {}
    }
    model.model_state = None;
    model.pdoc_mut().set_view_state(key, Some(Rc::new(Other)));
    model.ensure_model_state();
    assert!(model.model_state.is_none());

    model.change_undo_selection_history(undo_selection_history_option::DISABLED);
    assert!(model.pdoc().get_view_state(key).is_none());
}

#[test]
fn edit_model_releases_a_shared_document() {
    let first = EditModel::new();
    let doc = first.pdoc_ptr();
    // Another reference, as a second view holding the same document would add.
    unsafe { (*doc).add_ref() };
    drop(first);
    assert_eq!(unsafe { (*doc).ref_count() }, 1);
    unsafe { super::document::Document::release(doc) };
}
