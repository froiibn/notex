// Unit tests of the Rust document layer. The expected values follow the original
// Scintilla classes; tests/native_sci_document_reference.rs compares long random
// operation sequences with the original C++ directly.

use super::case_folder::{CaseFolder, CaseFolderTable, CaseFolderUnicode};
use super::char_classify::{CharClassify, CharacterClass};
use super::contraction_state::ContractionState;
use super::dbcs::*;
use super::decoration::DecorationList;
use super::cell_buffer::PerLine;
use super::partitioning::Partitioning;
use super::per_line::*;
use super::run_styles::RunStyles;
use super::sparse_vector::SparseVector;
use super::split_vector::SplitVector;

#[test]
fn split_vector_moves_the_gap_and_ignores_out_of_range_access() {
    let mut vector = SplitVector::<i32>::new();
    for value in 0..20 {
        vector.insert(vector.length(), value);
    }
    vector.insert(3, 100);
    vector.insert(15, 200);
    vector.delete_range(0, 2);
    vector.insert_value(1, 3, 7);
    let values: Vec<i32> = (0..vector.length()).map(|index| *vector.get(index)).collect();
    assert_eq!(values, [2, 7, 7, 7, 100, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 200, 14, 15, 16, 17, 18, 19]);
    assert_eq!(*vector.value_at(-1), 0);
    assert_eq!(*vector.value_at(vector.length()), 0);
    vector.insert(vector.length() + 1, 5);
    vector.set_value_at(-1, 9);
    assert_eq!(vector.length(), 23);
    vector.delete_all();
    assert_eq!(vector.length(), 0);
}

#[test]
fn partitioning_keeps_positions_through_deferred_steps() {
    let mut partitioning = Partitioning::<isize>::default();
    partitioning.insert_text(0, 10);
    for (partition, position) in [(1, 2), (2, 5), (3, 7)] {
        partitioning.insert_partition(partition, position);
    }
    partitioning.insert_text(1, 3);
    partitioning.insert_text(0, -1);
    let starts: Vec<isize> = (0..=partitioning.partitions()).map(|p| partitioning.position_from_partition(p)).collect();
    assert_eq!(starts, [0, 1, 7, 9, 12]);
    assert_eq!(partitioning.partition_from_position(-5), 0);
    assert_eq!(partitioning.partition_from_position(7), 2);
    assert_eq!(partitioning.partition_from_position(8), 2);
    assert_eq!(partitioning.partition_from_position(100), 3);
    partitioning.remove_partition(2);
    assert_eq!(partitioning.position_from_partition(2), 9);
    assert_eq!(partitioning.position_from_partition(9), 0);
}

#[test]
fn run_styles_trim_fills_and_merge_runs() {
    let mut runs = RunStyles::<isize, i32>::new();
    runs.insert_space(0, 10);
    let result = runs.fill_range(2, 5, 4);
    assert!(result.changed && result.position == 2 && result.fill_length == 4);
    assert_eq!(runs.runs(), 3);
    let result = runs.fill_range(1, 5, 7);
    assert_eq!((result.changed, result.position, result.fill_length), (true, 1, 7));
    let result = runs.fill_range(3, 5, 2);
    assert!(!result.changed);
    assert_eq!((runs.start_run(4), runs.end_run(4)), (1, 8));
    runs.delete_range(0, 9);
    assert_eq!((runs.length(), runs.runs()), (1, 1));
    assert!(runs.all_same_as(0));
}

#[test]
fn sparse_vector_holds_values_at_single_positions() {
    let mut sparse = SparseVector::<Option<Box<[u8]>>>::new();
    sparse.insert_space(0, 5);
    sparse.set_value_at(2, Some(b"two".as_slice().into()));
    assert_eq!(sparse.value_at(2).as_deref(), Some(b"two".as_slice()));
    assert_eq!(sparse.value_at(3), &None);
    sparse.insert_space(1, 1);
    assert_eq!(sparse.value_at(3).as_deref(), Some(b"two".as_slice()));
    sparse.delete_position(3).unwrap();
    assert_eq!(sparse.elements(), 1);
    assert_eq!(sparse.length(), 5);
}

#[test]
fn marker_handles_are_sequential_and_listed_newest_first() {
    let mut markers = LineMarkers::new();
    assert_eq!(markers.add_mark(2, 4, 5), 1);
    assert_eq!(markers.add_mark(2, 7, 5), 2);
    assert_eq!(markers.add_mark(5, 1, 5), -1, "beyond the allocated lines");
    assert_eq!(markers.add_mark(0, 1, 5), 4, "a failed add still consumes a handle");
    assert_eq!(markers.mark_value(2), (1 << 4) | (1 << 7));
    assert_eq!((markers.handle_from_line(2, 0), markers.number_from_line(2, 0)), (2, 7));
    assert_eq!((markers.handle_from_line(2, 1), markers.number_from_line(2, 1)), (1, 4));
    assert_eq!(markers.handle_from_line(2, 2), -1);
    assert_eq!(markers.handle_from_line(2, -1), -1);
    assert_eq!(markers.marker_next(-3, 1 << 7), 2);
    assert_eq!(markers.marker_next(3, !0), -1);

    markers.insert_line(1);
    assert_eq!(markers.line_from_handle(1), 3);
    markers.remove_line(3);
    assert_eq!(markers.line_from_handle(2), 2, "markers of a removed line move to the line before");
    assert_eq!(markers.mark_value(3), 0);

    assert_eq!(markers.add_mark(2, 4, 5), 5);
    assert!(markers.delete_mark(2, 4, false));
    assert_eq!(markers.mark_value(2), (1 << 4) | (1 << 7), "only the first marker 4 went");
    assert!(markers.delete_mark(2, 4, true));
    assert_eq!(markers.mark_value(2), 1 << 7);
    markers.delete_mark_from_handle(2);
    assert_eq!(markers.mark_value(2), 0);
    assert!(!markers.delete_mark(2, -1, false));
    assert!(markers.delete_mark(0, -1, false));
    markers.init();
    assert_eq!(markers.add_mark(0, 0, 1), 6, "init keeps the handle counter");
}

#[test]
fn merge_markers_puts_the_next_line_first() {
    let mut markers = LineMarkers::new();
    markers.add_mark(0, 1, 3);
    markers.add_mark(1, 2, 3);
    markers.add_mark(1, 3, 3);
    markers.merge_markers(0);
    let handles: Vec<i32> = (0..3).map(|which| markers.handle_from_line(0, which)).collect();
    assert_eq!(handles, [3, 2, 1]);
    assert_eq!(markers.mark_value(1), 0);
}

#[test]
fn fold_levels_inherit_and_keep_headers() {
    let mut levels = LineLevels::new();
    assert_eq!(levels.level(0), FOLD_LEVEL_BASE);
    levels.insert_line(0);
    assert_eq!(levels.set_level(3, 1, 3), 1, "outside the document");
    let header = FOLD_LEVEL_BASE | FOLD_LEVEL_HEADER_FLAG;
    assert_eq!(levels.set_level(1, header, 4), FOLD_LEVEL_BASE);
    levels.set_level(2, FOLD_LEVEL_BASE + 1, 4);
    levels.set_level(3, FOLD_LEVEL_BASE + 1, 4);
    assert_eq!(levels.fold_parent(3), 1);
    assert_eq!(levels.fold_parent(1), -1);
    levels.insert_line(2);
    assert_eq!(levels.level(2), FOLD_LEVEL_BASE + 1, "a new line copies the level it displaces");
    levels.insert_lines(5, 2);
    assert_eq!(levels.level(6), FOLD_LEVEL_BASE);

    levels.set_level(2, FOLD_LEVEL_BASE | FOLD_LEVEL_HEADER_FLAG, 8);
    levels.set_level(1, FOLD_LEVEL_BASE, 8);
    levels.remove_line(2);
    assert_eq!(levels.level(1), header, "the header flag moves to the line before");

    let mut levels = LineLevels::new();
    levels.set_level(0, header, 2);
    levels.remove_line(1);
    assert_eq!(levels.level(0), FOLD_LEVEL_BASE, "a header followed only by the last line loses its flag");
    levels.set_level(0, header, 2);
    levels.clear_levels();
    assert_eq!(levels.level(0), FOLD_LEVEL_BASE);
}

#[test]
fn line_states_grow_when_read() {
    let mut states = LineState::new();
    states.insert_line(3);
    assert_eq!(states.max_line_state(), 0);
    assert_eq!(states.line_state(-1), 0);
    assert_eq!(states.line_state(4), 0);
    assert_eq!(states.max_line_state(), 5);
    assert_eq!(states.set_line_state(1, 9, 3), 0);
    assert_eq!(states.set_line_state(3, 2, 3), 2);
    states.insert_line(1);
    assert_eq!(states.line_state(2), 9);
    assert_eq!(states.line_state(1), 9);
    states.insert_lines(8, 2);
    assert_eq!(states.max_line_state(), 10);
    states.remove_line(1);
    assert_eq!(states.line_state(1), 9);
}

#[test]
fn annotations_store_style_lines_and_individual_styles() {
    let mut annotations = LineAnnotation::new();
    assert!(annotations.is_empty());
    annotations.set_style(1, 70000);
    assert_eq!(annotations.style(1), 70000 - 65536, "styles are 16-bit");
    assert_eq!((annotations.text(1), annotations.lines(1)), (Some(b"".as_slice()), 0));
    annotations.set_text(1, Some(b"one\ntwo\0ignored"));
    assert_eq!(annotations.text(1), Some(b"one\ntwo".as_slice()));
    assert_eq!((annotations.length(1), annotations.lines(1), annotations.style(1)), (7, 2, 4464));
    assert_eq!(annotations.styles(1), None);

    annotations.set_styles(1, b"1234567");
    assert!(annotations.multiple_styles(1));
    assert_eq!(annotations.styles(1), Some(b"1234567".as_slice()));
    annotations.set_style(1, 3);
    assert_eq!(annotations.styles(1), None);
    annotations.set_style(1, ANNOTATION_INDIVIDUAL_STYLES);
    assert_eq!(annotations.styles(1), Some(b"1234567".as_slice()), "the allocation keeps its styles");
    annotations.set_text(1, Some(b"abc"));
    assert_eq!(annotations.styles(1), Some([0u8; 3].as_slice()));

    annotations.set_text(3, Some(b""));
    assert_eq!((annotations.length(3), annotations.lines(3)), (0, 1));
    annotations.insert_line(2);
    assert_eq!(annotations.length(4), 0);
    assert_eq!(annotations.lines(4), 1);
    annotations.remove_line(2);
    assert_eq!(annotations.text(1), None, "removing a line drops the annotation of the line before");
    assert_eq!((annotations.lines(2), annotations.lines(3)), (0, 1));
    annotations.set_text(3, None);
    assert_eq!(annotations.text(3), None);
    annotations.init();
    assert!(annotations.is_empty());
}

#[test]
fn tabstops_stay_sorted_without_duplicates() {
    let mut tabstops = LineTabstops::new();
    assert!(!tabstops.clear_tabstops(0));
    assert!(tabstops.add_tabstop(2, 40));
    assert!(tabstops.add_tabstop(2, 10));
    assert!(!tabstops.add_tabstop(2, 40));
    assert_eq!(tabstops.next_tabstop(2, 0), 10);
    assert_eq!(tabstops.next_tabstop(2, 10), 40);
    assert_eq!(tabstops.next_tabstop(2, 40), 0);
    tabstops.insert_line(0);
    assert_eq!(tabstops.next_tabstop(3, 0), 10);
    tabstops.remove_line(3);
    assert_eq!(tabstops.next_tabstop(3, 0), 0);
    tabstops.add_tabstop(1, 5);
    assert!(tabstops.clear_tabstops(1));
    assert!(tabstops.clear_tabstops(1), "an emptied list still exists");
    assert_eq!(tabstops.next_tabstop(1, 0), 0);
}

#[test]
fn decorations_are_created_and_removed_with_their_values() {
    let mut list = DecorationList::new();
    list.insert_space(0, 20);
    list.set_current_indicator(9);
    let result = list.fill_range(5, 3, 4);
    assert!(result.changed);
    list.set_current_indicator(2);
    list.fill_range(7, 1, 6);
    let indicators: Vec<i32> = list.view().iter().map(|deco| deco.indicator()).collect();
    assert_eq!(indicators, [2, 9]);
    assert_eq!(list.all_on_for(7), (1 << 2) | (1 << 9));
    assert_eq!((list.value_at(9, 6), list.start(9, 6), list.end(9, 6)), (3, 5, 9));
    assert_eq!((list.value_at(4, 6), list.start(4, 6), list.end(4, 6)), (0, 0, 0));

    list.insert_space(20, 5);
    assert_eq!(list.value_at(2, 22), 0);
    list.insert_space(9, 2);
    assert_eq!(list.end(9, 6), 9, "space inserted at a run end does not extend it");

    list.delete_lexer_decorations();
    assert_eq!(list.view().len(), 1);
    list.set_current_indicator(9);
    list.fill_range(0, 0, 27);
    assert!(list.view().is_empty(), "an indicator without values is removed");

    list.set_current_value(0);
    assert_eq!(list.current_value(), 1);
    list.fill_range(1, 4, 2);
    list.delete_range(0, 5);
    assert!(list.view().is_empty());
    list.set_click_notified(true);
    assert!(list.click_notified());
}

#[test]
fn contraction_maps_document_and_display_lines() {
    let mut state = ContractionState::new();
    state.insert_lines(0, 9);
    assert_eq!((state.lines_in_doc(), state.lines_displayed()), (10, 10));
    assert_eq!(state.display_from_doc(20), 10);
    assert!(!state.set_visible(2, 3, true));
    assert!(!state.set_expanded(2, true));
    assert_eq!(state.fold_display_text(2), None);

    assert!(state.set_visible(2, 4, false));
    assert!(state.hidden_lines());
    assert_eq!(state.lines_displayed(), 7);
    assert_eq!(state.display_from_doc(5), 2);
    assert_eq!(state.doc_from_display(2), 5);
    assert_eq!(state.doc_from_display(-1), 0);
    assert_eq!(state.doc_from_display(50), 10, "beyond the end maps to the line after the last");

    assert!(state.set_height(6, 3));
    assert!(!state.set_height(6, 3));
    assert!(!state.set_height(10, 2));
    assert_eq!(state.lines_displayed(), 9);
    assert_eq!((state.display_from_doc_sub(6, 1), state.display_from_doc_sub(6, 7)), (4, 5));
    assert_eq!(state.display_last_from_doc(6), 5);

    assert!(state.set_expanded(1, false));
    assert_eq!(state.contracted_next(0), 1);
    assert_eq!(state.contracted_next(2), -1);
    assert!(state.set_fold_display_text(1, Some(b"...")));
    assert!(!state.set_fold_display_text(1, Some(b"...\0x")));
    assert_eq!(state.fold_display_text(1), Some(b"...".as_slice()));
    assert!(state.set_fold_display_text(1, Some(b"")));
    assert_eq!(state.fold_display_text(1), None);

    state.delete_lines(2, 3);
    assert_eq!((state.lines_in_doc(), state.lines_displayed()), (7, 9));
    assert!(!state.hidden_lines());
    assert!(state.expand_all());
    state.show_all();
    assert_eq!((state.lines_in_doc(), state.lines_displayed(), state.height(3)), (7, 7, 1));
    state.clear();
    assert_eq!(state.lines_in_doc(), 1);
}

#[test]
fn char_classes_default_and_change() {
    let mut classify = CharClassify::new();
    assert_eq!(classify.class(b'\n'), CharacterClass::NewLine);
    assert_eq!(classify.class(0x7F), CharacterClass::Space);
    assert_eq!(classify.class(b'_'), CharacterClass::Word);
    assert!(classify.is_word(0xC3));
    assert_eq!(classify.class(b'-'), CharacterClass::Punctuation);
    assert_eq!(classify.count_of_class(CharacterClass::NewLine), 2);
    assert_eq!(classify.chars_of_class(CharacterClass::NewLine), [b'\r', b'\n']);
    classify.set_char_classes(b"-+\0_", CharacterClass::Word);
    assert!(classify.is_word(b'-') && classify.is_word(b'+'));
    classify.set_default_char_classes(false);
    assert_eq!(classify.class(b'a'), CharacterClass::Punctuation);
    assert_eq!(classify.count_of_class(CharacterClass::Word), 0);
    assert_eq!(CharacterClass::from_value(3), Some(CharacterClass::Punctuation));
    assert_eq!(CharacterClass::from_value(4), None);
}

#[test]
fn case_folders_fold_bytes_and_unicode() {
    let mut table = CaseFolderTable::new();
    let mut folded = [0u8; 8];
    assert_eq!(table.fold(&mut folded, b"AbZ\xC9"), 4);
    assert_eq!(&folded[..4], b"abz\xC9");
    table.set_translation(0xC9, 0xE9);
    assert_eq!(table.fold(&mut folded, b"\xC9"), 1);
    assert_eq!(folded[0], 0xE9);
    assert_eq!(table.fold(&mut folded[..2], b"abc"), 0);

    let mut unicode = CaseFolderUnicode::new();
    assert_eq!(unicode.fold(&mut folded, "ÄB".as_bytes()), 3);
    assert_eq!(&folded[..3], "äb".as_bytes());
    unicode.set_translation(b'Q', b'x');
    assert_eq!(unicode.fold(&mut folded, b"Q"), 1);
    assert_eq!(folded[0], b'x');
    assert_eq!(unicode.fold(&mut folded[..2], b"AB"), 0, "the original reports a full buffer as overflow");
    assert_eq!(unicode.fold(&mut [], b"A"), 0);
}

#[test]
fn dbcs_bytes_and_fold_maps() {
    assert!(is_dbcs_code_page(CP949) && !is_dbcs_code_page(65001));
    assert!(dbcs_is_lead_byte(CP932, 0x81) && !dbcs_is_lead_byte(CP932, 0xA0));
    assert!(dbcs_is_lead_byte(CP1361, 0xD8) && !dbcs_is_lead_byte(CP1361, 0xD5));
    assert!(dbcs_is_trail_byte(CP932, 0x80) && !dbcs_is_trail_byte(CP932, 0x7F));
    assert!(dbcs_is_trail_byte(CP949, b'Z') && !dbcs_is_trail_byte(CP949, b'['));
    assert!(!dbcs_is_trail_byte(65001, 0x80));
    assert!(is_dbcs_valid_single_byte(CP932, 0xFF) && !is_dbcs_valid_single_byte(CP932, 0xE0));
    assert!(is_dbcs_valid_single_byte(CP936, 0x80) && !is_dbcs_valid_single_byte(CP950, 0x80));
    assert_eq!(dbcs_index(0x81, 0x40), 0x0140);

    // Code page numbers no real encoding uses, so other tests are not affected.
    assert!(dbcs_get_fold_map(-932).is_none());
    let created = dbcs_create_fold_map(-932, |map| map[usize::from(dbcs_index(0x82, 0x60))].chars = [0x82, 0x81]);
    let found = dbcs_get_fold_map(-932).expect("registered fold map");
    assert_eq!(found[usize::from(dbcs_index(0x82, 0x60))].chars, [0x82, 0x81]);
    dbcs_create_fold_map(-932, |_| {});
    assert!(std::sync::Arc::ptr_eq(&created, &dbcs_get_fold_map(-932).unwrap()), "the first map wins");
}
