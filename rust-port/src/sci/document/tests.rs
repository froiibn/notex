// Unit tests of the Rust port of Scintilla's Document. What the original
// answered is in tests/engine/document.rs.

use std::cell::RefCell;
use std::ffi::{c_char, c_void};
use std::rc::Rc;

use super::*;
use crate::sci::case_folder::CaseFolderTable;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    Attempt,
    Save(bool),
    Modified(i32),
    Style(Position),
    Error(i32),
    Group,
}

struct Recorder(Rc<RefCell<Vec<Event>>>);

impl DocWatcher for Recorder {
    fn notify_modify_attempt(&self, _doc: &mut Document, _user_data: usize) {
        self.0.borrow_mut().push(Event::Attempt);
    }
    fn notify_save_point(&self, _doc: &mut Document, _user_data: usize, at_save_point: bool) {
        self.0.borrow_mut().push(Event::Save(at_save_point));
    }
    fn notify_modified(&self, _doc: &mut Document, mh: &DocModification, _user_data: usize) {
        self.0.borrow_mut().push(Event::Modified(mh.modification_type));
    }
    fn notify_deleted(&self, _doc: &mut Document, _user_data: usize) {}
    fn notify_style_needed(&self, doc: &mut Document, _user_data: usize, end_pos: Position) {
        self.0.borrow_mut().push(Event::Style(end_pos));
        let start = doc.get_end_styled();
        doc.start_styling(start);
        doc.set_style_for(end_pos - start, 7);
    }
    fn notify_error_occurred(&self, _doc: &mut Document, _user_data: usize, status: Status) {
        self.0.borrow_mut().push(Event::Error(status.0));
    }
    fn notify_group_completed(&self, _doc: &mut Document, _user_data: usize) {
        self.0.borrow_mut().push(Event::Group);
    }
}

fn watched(options: i32) -> (Box<Document>, Rc<RefCell<Vec<Event>>>) {
    let mut doc = Document::new(options);
    let events = Rc::new(RefCell::new(Vec::new()));
    assert!(doc.add_watcher(Rc::new(Recorder(events.clone())), 0));
    (doc, events)
}

fn text(doc: &Document) -> Vec<u8> {
    (0..doc.length()).map(|pos| doc.char_at(pos)).collect()
}

fn take(events: &Rc<RefCell<Vec<Event>>>) -> Vec<Event> {
    std::mem::take(&mut *events.borrow_mut())
}

use modification as m;

#[test]
fn edits_notify_and_undo_like_the_original() {
    let (mut doc, events) = watched(document_option::DEFAULT);
    assert_eq!(doc.insert_string(0, b"ab\r\ncd"), Ok(6));
    assert_eq!(doc.lines_total(), 2);
    assert_eq!((doc.line_start(1), doc.line_end(0)), (4, 2));
    assert_eq!(
        take(&events),
        [
            Event::Modified(m::INSERT_CHECK),
            Event::Modified(m::BEFORE_INSERT | m::USER),
            Event::Save(false),
            Event::Modified(m::INSERT_TEXT | m::USER | m::START_ACTION),
        ]
    );
    assert_eq!(doc.undo(), Ok(0));
    assert_eq!(text(&doc), b"");
    assert_eq!(
        take(&events),
        [
            Event::Modified(m::BEFORE_DELETE | m::UNDO),
            Event::Modified(m::DELETE_TEXT | m::UNDO | m::LAST_STEP_IN_UNDO_REDO | m::MULTILINE_UNDO_REDO),
            Event::Save(true),
        ]
    );
    doc.redo();
    assert_eq!(text(&doc), b"ab\r\ncd");
    assert!(doc.can_undo() && !doc.can_redo());

    // A group undoes as one step and reports completion at the outer end.
    doc.undo_group(true, |doc| {
        doc.insert_string(0, b"x").unwrap();
        doc.undo_group(true, |doc| doc.delete_chars(1, 2));
    });
    assert_eq!(text(&doc), b"x\r\ncd");
    assert_eq!(take(&events).iter().filter(|event| **event == Event::Group).count(), 1);
    doc.undo().unwrap();
    assert_eq!(text(&doc), b"ab\r\ncd");

    // Out of range edits.
    assert_eq!(doc.insert_string(7, b"z"), Err(DocumentError::Failure(Status::OUTSIDE_DOCUMENT)));
    assert!(!doc.delete_chars(5, 2));
    assert!(!doc.delete_chars(-1, 1));

    // Read-only documents ask the watchers and refuse the edit.
    take(&events);
    doc.set_read_only(true);
    assert_eq!(doc.insert_string(0, b"q"), Ok(0));
    assert_eq!(take(&events), [Event::Attempt]);
    doc.set_read_only(false);

    doc.set_error_status(Status::REG_EX.0);
    assert_eq!(take(&events), [Event::Error(1001)]);
}

#[test]
fn styling_asks_the_container_and_tracks_the_end() {
    let (mut doc, events) = watched(document_option::DEFAULT);
    doc.insert_string(0, b"one\ntwo\nthree").unwrap();
    take(&events);
    doc.ensure_styled_to(6);
    assert_eq!(take(&events), [Event::Style(6), Event::Modified(m::CHANGE_STYLE | m::USER)]);
    assert_eq!(doc.get_end_styled(), 6);
    assert_eq!((doc.style_at(5), doc.style_at(6)), (7, 0));

    doc.start_styling(4);
    assert!(doc.set_styles(3, &[1, 2, 3]));
    assert_eq!((doc.style_at(4), doc.style_at(6), doc.get_end_styled()), (1, 3, 7));
    // An edit before the styled end moves it back to the edit.
    doc.insert_string(1, b"x").unwrap();
    assert_eq!(doc.get_end_styled(), 1);

    assert_eq!(doc.set_level(1, FOLD_HEADER | 0x400), 0x400);
    doc.set_level(2, 0x401);
    assert_eq!(doc.get_last_child(1, None, -1), 2);
    assert_eq!(doc.get_fold_parent(2), 1);
    assert_eq!(doc.set_line_state(2, 9), 0);
    assert_eq!(doc.get_line_state(2), 9);
}

const FOLD_HEADER: i32 = 0x2000;

#[test]
fn markers_annotations_and_indicators() {
    let (mut doc, events) = watched(document_option::DEFAULT);
    doc.insert_string(0, b"a\nb\nc").unwrap();
    let handle = doc.add_mark(1, 3);
    assert_eq!(doc.get_mark(1, false), 1 << 3);
    assert_eq!(doc.line_from_handle(handle), 1);
    assert_eq!(doc.marker_next(0, 1 << 3), 1);
    doc.insert_string(0, b"\n").unwrap();
    assert_eq!(doc.line_from_handle(handle), 2);
    doc.delete_mark_from_handle(handle);
    assert_eq!(doc.get_mark(2, false), 0);

    take(&events);
    doc.annotation_set_text(1, Some(b"two\nlines"));
    assert_eq!(doc.annotation_lines(1), 2);
    assert_eq!(take(&events), [Event::Modified(m::CHANGE_ANNOTATION)]);
    doc.annotation_set_styles(1, &[5; 9]);
    let styled = doc.annotation_styled_text(1);
    assert_eq!((styled.length, styled.multiple_styles, styled.style_at(3)), (9, true, 5));
    doc.margin_set_text(0, Some(b"m"));
    assert_eq!(doc.margin_styled_text(0).length, 1);
    doc.eol_annotation_set_text(2, Some(b"eol"));
    assert_eq!(doc.eol_annotation_styled_text(2).length, 3);
    doc.annotation_clear_all();
    assert_eq!(doc.annotation_lines(1), 0);

    doc.decoration_set_current_indicator(2);
    doc.decoration_fill_range(1, 5, 3);
    assert_eq!((doc.decorations.value_at(2, 2), doc.decorations.end(2, 1)), (5, 4));
    doc.insert_string(0, b"zz").unwrap();
    assert_eq!(doc.decorations.value_at(2, 3), 5);
}

#[test]
fn utf8_navigation() {
    let mut doc = Document::new(document_option::DEFAULT);
    doc.set_dbcs_code_page(CP_UTF8);
    doc.insert_string(0, "aé😀\r\nb".as_bytes()).unwrap();
    assert_eq!(doc.length(), 10);
    assert_eq!([doc.next_position(1, 1), doc.next_position(3, 1), doc.next_position(7, 1)], [3, 7, 8]);
    assert_eq!(doc.next_position(7, -1), 3);
    assert_eq!([doc.move_position_outside_char(2, 1, false), doc.move_position_outside_char(2, -1, false)], [3, 1]);
    assert_eq!([doc.move_position_outside_char(8, 1, true), doc.move_position_outside_char(8, -1, true)], [9, 7]);
    assert_eq!([doc.len_char(3), doc.len_char(7), doc.len_char(9)], [4, 2, 1]);
    assert_eq!((doc.count_characters(0, 10), doc.count_utf16(0, 10)), (6, 7));
    assert_eq!(doc.get_relative_position(0, 3), 7);
    assert_eq!(doc.get_relative_position(9, -4), 1);
    assert_eq!(doc.character_after(3), CharacterExtracted { character: 0x1F600, width_bytes: 4 });
    assert_eq!(doc.character_before(3), CharacterExtracted { character: 0xE9, width_bytes: 2 });
    assert_eq!(doc.get_character_and_width(1), (0xE9, 2));
    assert_eq!(doc.get_column(7), 3);

    let mut words = Document::new(document_option::DEFAULT);
    words.insert_string(0, b"foo_bar  baz.qux camelCase").unwrap();
    assert_eq!(words.next_word_start(0, 1), 9);
    assert_eq!(words.next_word_end(0, 1), 7);
    assert_eq!(words.extend_word_select(10, -1, false), 9);
    assert_eq!(words.extend_word_select(10, 1, false), 12);
    assert_eq!(words.word_part_right(0), 3);
    assert_eq!(words.word_part_right(17), 22);
    assert_eq!(words.word_part_left(26), 22);
    assert!(words.is_word_at(9, 12) && !words.is_word_at(9, 11));
    assert_eq!(words.brace_match(0, 0, 0, false), -1);
    words.insert_string(0, b"(a[b])").unwrap();
    assert_eq!((words.brace_match(0, 0, 0, false), words.brace_match(4, 0, 0, false)), (5, 2));
}

#[test]
fn dbcs_navigation() {
    let mut doc = Document::new(document_option::DEFAULT);
    doc.set_dbcs_code_page(932);
    doc.insert_string(0, b"a\x82\xA0b\x95\x5Cc").unwrap();
    assert_eq!([doc.next_position(1, 1), doc.next_position(3, 1), doc.next_position(4, 1)], [3, 4, 6]);
    assert_eq!(doc.move_position_outside_char(2, -1, false), 1);
    assert_eq!(doc.move_position_outside_char(5, 1, false), 6);
    assert_eq!([doc.len_char(1), doc.len_char(4)], [2, 2]);
    assert_eq!(doc.character_after(1), CharacterExtracted { character: 0x82A0, width_bytes: 2 });
    assert!(doc.is_dbcs_dual_byte_at(4));
    assert_eq!(doc.count_characters(0, 7), 5);
    assert_eq!(doc.code_page_family(), EncodingFamily::Dbcs);
    assert_eq!(doc.dbcs_draw_bytes(b"\x95\x5C"), 2);
}

#[test]
fn find_plain_case_insensitive_and_regex() {
    let mut doc = Document::new(document_option::DEFAULT);
    doc.set_case_folder(Some(Box::new(CaseFolderTable::new())));
    doc.insert_string(0, b"Hello world, hello World\nwords").unwrap();
    let length = doc.length();
    let find = |doc: &mut Document, min: Position, max: Position, s: &[u8], flags: i32| {
        let mut len = s.len() as Position;
        let pos = doc.find_text(min, max, s, flags, &mut len).unwrap();
        (pos, len)
    };
    assert_eq!(find(&mut doc, 0, length, b"hello", find_option::MATCH_CASE), (13, 5));
    assert_eq!(find(&mut doc, 0, length, b"hello", 0), (0, 5));
    assert_eq!(find(&mut doc, length, 0, b"hello", 0), (13, 5));
    assert_eq!(find(&mut doc, 0, length, b"World", find_option::MATCH_CASE | find_option::WHOLE_WORD), (19, 5));
    assert_eq!(find(&mut doc, 0, length, b"word", find_option::WHOLE_WORD).0, -1);
    assert_eq!(find(&mut doc, 0, length, b"wor", find_option::WORD_START | find_option::MATCH_CASE).0, 6);
    assert_eq!(find(&mut doc, 0, length, b"w[a-z]+d", find_option::REG_EXP | find_option::MATCH_CASE), (6, 5));
    assert_eq!(find(&mut doc, 0, length, b"^w", find_option::REG_EXP), (25, 1));
    assert_eq!(find(&mut doc, 0, length, b"(H)ello", find_option::REG_EXP | find_option::MATCH_CASE), (0, 5));
    let mut len = 3;
    assert_eq!(doc.substitute_by_position(b"\\1i", &mut len), Ok(Some(b"Hi".to_vec())));
    assert_eq!(len, 2);
}

#[test]
fn line_ends_and_indentation() {
    let mut doc = Document::new(document_option::DEFAULT);
    doc.insert_string(0, b"a\nb\rc\r\nd").unwrap();
    doc.convert_line_ends(EndOfLine::CrLf).unwrap();
    assert_eq!(text(&doc), b"a\r\nb\r\nc\r\nd");
    doc.convert_line_ends(EndOfLine::Lf).unwrap();
    assert_eq!(text(&doc), b"a\nb\nc\nd");
    assert_eq!(transform_line_ends(b"a\rb\r\nc\n", EndOfLine::Cr), b"a\rb\rc\r");

    let mut doc = Document::new(document_option::DEFAULT);
    doc.tab_in_chars = 4;
    doc.indent_in_chars = 4;
    doc.actual_indent_in_chars = 4;
    doc.use_tabs = false;
    doc.insert_string(0, b"x\n\ty").unwrap();
    assert_eq!(doc.get_line_indentation(1), 4);
    assert_eq!(doc.get_line_indent_position(1), 3);
    assert_eq!(doc.set_line_indentation(1, 2), Ok(4));
    assert_eq!(text(&doc), b"x\n  y");
    doc.indent(true, 1, 1).unwrap();
    assert_eq!(text(&doc), b"x\n      y");
    doc.backspace_unindents = true;
    doc.back_space(8, false).unwrap();
    assert_eq!(text(&doc), b"x\n    y");
    assert_eq!(doc.find_column(1, 2), 4);
    doc.del_char_back(3);
    assert_eq!(text(&doc), b"x\n   y");
    doc.del_char(0);
    assert_eq!(text(&doc), b"\n   y");
    assert_eq!(doc.vc_home_position(5), 4);
}

/// Set a lexer property through the `ILexer5` table.
unsafe fn property_set(lexer: *mut c_void, key: &std::ffi::CStr, value: &std::ffi::CStr) {
    type PropertySet = unsafe extern "system-unwind" fn(*mut c_void, *const c_char, *const c_char) -> isize;
    type WordListSet = unsafe extern "system-unwind" fn(*mut c_void, i32, *const c_char) -> isize;
    unsafe {
        let table = *lexer.cast::<*const usize>();
        let set: PropertySet = std::mem::transmute(*table.add(5));
        set(lexer, key.as_ptr(), value.as_ptr());
        let words: WordListSet = std::mem::transmute(*table.add(7));
        words(lexer, 0, c"int return".as_ptr());
    }
}

#[test]
fn a_rust_lexer_styles_and_folds_through_idocument() {
    let mut doc = Document::new(document_option::DEFAULT);
    let lexer = crate::lexlib::registry::find("lmCPP").expect("the C++ lexer").create();
    unsafe { property_set(lexer, c"fold", c"1") };
    let mut pli = LexInterface::new();
    pli.set_instance(lexer);
    doc.set_lex_interface(Some(Box::new(pli)));
    doc.insert_string(0, b"int f() {\n\t// c\n\treturn 1;\n}\n").unwrap();
    let length = doc.length();
    doc.ensure_styled_to(length);
    assert_eq!(doc.get_end_styled(), length);
    // SCE_C_WORD, SCE_C_COMMENTLINE, SCE_C_NUMBER.
    assert_eq!((doc.style_at(0), doc.style_at(12), doc.style_at(24)), (5, 2, 4));
    assert_ne!(doc.get_level(0) & FOLD_HEADER, 0);
    assert_eq!(doc.get_level(1) & 0xFFF, 0x401);
}

#[test]
fn column_counts_long_plain_runs_across_the_gap() {
    // The column walk one byte at a time, which the plain ASCII runs must agree with.
    fn walk(doc: &Document, pos: Position) -> Position {
        let mut column = 0;
        let mut i = doc.line_start(doc.sci_line_from_position(pos));
        while i < pos {
            match doc.char_at(i) {
                b'\t' => {
                    column = (column / doc.tab_in_chars as Position + 1) * doc.tab_in_chars as Position;
                    i += 1;
                }
                b'\n' | b'\r' => return column,
                ch if ch < 0x80 => {
                    column += 1;
                    i += 1;
                }
                _ => {
                    i = doc.next_position(i, 1);
                    if i > pos {
                        return column;
                    }
                    column += 1;
                }
            }
        }
        column
    }
    let mut doc = Document::new(document_option::DEFAULT);
    doc.set_dbcs_code_page(CP_UTF8);
    let text = format!("{}\t\u{1}é{}\r\n{}😀z\n", "x".repeat(5000), "y".repeat(3000), "w".repeat(700));
    doc.insert_string(0, text.as_bytes()).unwrap();
    // Leave the gap inside the long run.
    doc.insert_string(2500, b"zz").unwrap();
    assert!(doc.delete_chars(2500, 1));
    for pos in (0..=doc.length()).step_by(7).chain([5001, 5002, 5003, 5004, 5005, 8006, 8007, 8008, 8709, 8710, 8711, doc.length()]) {
        assert_eq!(doc.get_column(pos), walk(&doc, pos), "column at {pos}");
    }
    assert_eq!(doc.get_column(5001), 5001);
    assert_eq!(doc.get_column(5002), 5008);
}
