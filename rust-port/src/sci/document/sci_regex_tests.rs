// Unit tests of the connection between the Rust Document and the product's regular
// expression engine. The differential tests against the C++ bridge and the original Boost
// engine are in tests/sci_regex_oracle_reference.rs.

use super::*;
use crate::sci::document::{document_option, find_option};

const EMPTY_ALL: i32 = 0x4000_0000;
const EMPTY_NOT_AFTER_MATCH: i32 = 0x2000_0000;
const DOT_MATCHES_NEWLINE: i32 = 0x1000_0000;

fn document(text: &[u8], code_page: i32) -> Box<Document> {
    let mut doc = Document::new(document_option::DEFAULT);
    doc.set_dbcs_code_page(code_page);
    doc.insert_string(0, text).unwrap();
    doc.set_regex_search(Some(Box::new(RustRegexSearch::new())));
    doc
}

/// Position and length, or the negative result.
fn find(doc: &mut Document, from: Position, to: Position, pattern: &[u8], flags: i32) -> (Position, Position) {
    let mut length = pattern.len() as Position;
    let flags = flags | find_option::REG_EXP | find_option::MATCH_CASE;
    let found = doc.find_text(from, to, pattern, flags, &mut length).unwrap();
    (found, if found < 0 { 0 } else { length })
}

fn substitute(doc: &mut Document, text: &[u8]) -> Result<Vec<u8>, DocumentError> {
    let mut length = text.len() as Position;
    let substituted = doc.substitute_by_position(text, &mut length)?.expect("an engine");
    assert_eq!(length as usize, substituted.len());
    Ok(substituted)
}

const NO_STATE: DocumentError = DocumentError::Runtime(RuntimeError("No valid regex capture state"));

#[test]
fn finds_and_substitutes_in_every_encoding() {
    let mut doc = document("x 한글-한글 END\r\ny".as_bytes(), CP_UTF8);
    let end = doc.length();
    assert_eq!(find(&mut doc, 0, end, r"(?<word>\w+)-\g{word}".as_bytes(), 0), (2, 13));
    assert_eq!(substitute(&mut doc, b"<$1|${1}|\\U$+{word}x\\E>"), Ok("<한글|한글|한글X>".as_bytes().to_vec()));
    assert_eq!(find(&mut doc, 0, end, b"END.+y", 0), (-1, 0));
    assert_eq!(find(&mut doc, 0, end, b"END.+y", DOT_MATCHES_NEWLINE), (16, 6));
    // Backwards, and the text after NUL of an expression is not part of it.
    assert_eq!(find(&mut doc, end, 0, "한.\0zz".as_bytes(), 0), (9, 6));

    // 949: "가" is B0 A1; a match cannot start in the middle of a character.
    let mut doc = document(b"a\xB0\xA1b\xB0\xA1", 949);
    assert_eq!(find(&mut doc, 2, 6, b"b(\xB0\xA1)", 0), (3, 3));
    assert_eq!(substitute(&mut doc, b"[$1]$`"), Ok(b"[\xB0\xA1]".to_vec()));

    let mut doc = document(b"Stra\xDFe", 0);
    assert_eq!(find(&mut doc, 0, 6, b"a(.)e", 0), (3, 3));
    assert_eq!(substitute(&mut doc, b"\\u$0/$1"), Ok(b"A\xDFe/\xDF".to_vec()));
}

#[test]
fn reports_errors_like_the_bridge() {
    let mut doc = document(b"abc", CP_UTF8);
    // No search yet: the engine is there but has no captures.
    assert_eq!(substitute(&mut doc, b"$0"), Err(NO_STATE));
    assert_eq!(exception_message(), b"No valid regex capture state");

    let mut length = 1;
    assert_eq!(doc.find_text(0, 3, b"(", find_option::REG_EXP, &mut length), Ok(-2));
    assert_eq!(length, 1, "untouched");
    assert!(exception_message().starts_with(b"Syntax("));
    assert_eq!(find(&mut doc, 0, 3, b"(b)", 0), (1, 1));
    assert_eq!(exception_message(), b"");

    // A bad expression keeps the captures of the last match.
    assert_eq!(find(&mut doc, 0, 3, b"[", 0).0, -2);
    assert_eq!(substitute(&mut doc, b"$1"), Ok(b"b".to_vec()));
    assert!(!exception_message().is_empty(), "a substitution that works leaves the message");

    // The captures belong to a code page.
    doc.set_dbcs_code_page(0);
    assert_eq!(substitute(&mut doc, b"$1"), Err(NO_STATE));
    doc.set_dbcs_code_page(CP_UTF8);
    assert_eq!(substitute(&mut doc, b"$1"), Ok(b"b".to_vec()));

    // Without an engine there is nothing to substitute.
    doc.set_regex_search(None);
    assert_eq!(doc.substitute_by_position(b"$1", &mut length), Ok(None));
}

#[test]
fn watches_modifications_to_continue_a_search() {
    let flags = EMPTY_NOT_AFTER_MATCH;
    // After "aa" was found, an empty match right behind it is not reported again...
    let mut doc = document(b"aab", CP_UTF8);
    assert_eq!(find(&mut doc, 0, 3, b"a*", flags), (0, 2));
    assert_eq!(find(&mut doc, 2, 3, b"a*", flags), (3, 0));
    // ...also when the match was replaced: the watcher moves the continuation along.
    let mut doc = document(b"aab", CP_UTF8);
    assert_eq!(find(&mut doc, 0, 3, b"a*", flags), (0, 2));
    doc.delete_chars(0, 2);
    doc.insert_string(0, b"xyz").unwrap();
    assert_eq!(find(&mut doc, 3, 4, b"a*", flags), (4, 0));
    // Any other edit, or undo, starts afresh.
    let mut doc = document(b"aab", CP_UTF8);
    assert_eq!(find(&mut doc, 0, 3, b"a*", flags), (0, 2));
    doc.undo_group(true, |doc| doc.insert_string(3, b"!")).unwrap();
    assert_eq!(find(&mut doc, 2, 4, b"a*", flags), (2, 0));
    assert_eq!(find(&mut doc, 0, 4, b"a*", flags), (0, 2));
    doc.undo().unwrap();
    assert_eq!(find(&mut doc, 2, 3, b"a*", flags), (2, 0));
    // An empty match is followed by the next one.
    assert_eq!(find(&mut doc, 2, 3, b"a*", EMPTY_ALL), (3, 0));
}

#[test]
fn registers_one_watcher_for_each_use_and_withdraws_them() {
    let mut doc = document(b"ab", CP_UTF8);
    assert_eq!(doc.watchers.len(), 0);
    find(&mut doc, 0, 2, b"z", 0);
    // A search without a match still leaves captures (the failed attempt) to follow.
    assert_eq!(doc.watchers.len(), 1);
    find(&mut doc, 0, 2, b"a", 0);
    find(&mut doc, 0, 2, b"b", 0);
    assert_eq!(doc.watchers.len(), 2);
    doc.set_dbcs_code_page(0);
    find(&mut doc, 0, 2, b"a", 0);
    assert_eq!(doc.watchers.len(), 3);
    doc.set_regex_search(Some(Box::new(RustRegexSearch::new())));
    assert_eq!(doc.watchers.len(), 0);
    assert_eq!(substitute(&mut doc, b"$0"), Err(NO_STATE));
}

#[test]
fn frees_the_document_and_the_engine_in_any_order() {
    // The document owns its engine.
    let mut engine = RustRegexSearch::new();
    let controller = Rc::downgrade(&engine.controller);
    let mut doc = document(b"ab", CP_UTF8);
    let list = doc.watcher_list();
    let mut length = 1;
    assert_eq!(engine.find_text(&doc, 0, 2, b"b", true, false, false, 0, &mut length), Ok(1));
    doc.set_regex_search(Some(Box::new(engine)));
    assert_eq!(substitute(&mut doc, b"<$0>"), Ok(b"<b>".to_vec()));
    drop(doc);
    assert_eq!((list.strong_count(), controller.strong_count()), (0, 0));

    // An engine used directly outlives the document...
    let mut engine = RustRegexSearch::new();
    let doc = document(b"ab", CP_UTF8);
    let other = document(b"cd", CP_UTF8);
    assert_eq!(engine.find_text(&doc, 0, 2, b"b", true, false, false, 0, &mut length), Ok(1));
    assert_eq!(engine.substitute_by_position(&other, b"$0", &mut length), Ok(&b"b"[..]), "the document searched, not the one given");
    drop(doc);
    assert_eq!(engine.substitute_by_position(&other, b"$0", &mut length), Err(NO_STATE));
    // ...or goes first, and moves between documents.
    let third = document(b"ef", 0);
    assert_eq!(engine.find_text(&other, 0, 2, b"d", true, false, false, 0, &mut length), Ok(1));
    assert_eq!(engine.find_text(&third, 0, 2, b"(e)", true, false, false, 0, &mut length), Ok(0));
    // The UTF-8 captures stay with the first document, the last match moves on.
    assert_eq!((other.watchers.len(), third.watchers.len()), (1, 2));
    assert_eq!(engine.substitute_by_position(&other, b"$0", &mut length), Ok(&b"d"[..]));
    assert_eq!(engine.substitute_by_position(&third, b"$1$1", &mut length), Ok(&b"ee"[..]));
    let controller = Rc::downgrade(&engine.controller);
    drop(engine);
    assert_eq!((other.watchers.len(), third.watchers.len(), controller.strong_count()), (0, 0, 0));
}

/// Searches from inside the notifications.
struct Searcher(RefCell<Vec<(Position, Position)>>);

impl DocWatcher for Searcher {
    fn notify_modified(&self, doc: &mut Document, _mh: &DocModification, _user_data: usize) {
        let end = doc.length();
        let found = find(doc, 0, end, b"b+", 0);
        self.0.borrow_mut().push(found);
    }
    fn notify_deleted(&self, doc: &mut Document, _user_data: usize) {
        let end = doc.length();
        let found = find(doc, end, 0, b"b", 0);
        self.0.borrow_mut().push(found);
    }
    fn notify_modify_attempt(&self, _doc: &mut Document, _user_data: usize) {}
    fn notify_save_point(&self, _doc: &mut Document, _user_data: usize, _at_save_point: bool) {}
    fn notify_style_needed(&self, _doc: &mut Document, _user_data: usize, _end_pos: Position) {}
    fn notify_error_occurred(&self, _doc: &mut Document, _user_data: usize, _status: Status) {}
    fn notify_group_completed(&self, _doc: &mut Document, _user_data: usize) {}
}

#[test]
fn a_watcher_may_search_from_its_notification() {
    let mut doc = document(b"abb", CP_UTF8);
    let list = doc.watcher_list();
    let searcher = Rc::new(Searcher(RefCell::default()));
    doc.add_watcher(searcher.clone(), 0);
    assert_eq!(find(&mut doc, 0, 3, b"a", 0), (0, 1));
    doc.delete_chars(0, 1);
    doc.insert_string(0, b"xyb").unwrap();
    assert_eq!(searcher.0.take().last(), Some(&(2, 3)));
    drop(doc);
    assert_eq!(searcher.0.take(), [(4, 1)]);
    assert_eq!(list.strong_count(), 0);
}
