//! Differential tests of the Rust port of Scintilla's Document (`src/sci/document`)
//! against the original Document.cxx compiled unchanged from the pinned upstream
//! sources (`tests/native_sci_document_oracle.cxx`). Seeded random operation sequences
//! run on both documents. Every result is compared, and so are the notifications that
//! a recording watcher receives and, after each step, a snapshot of the whole document:
//! text, styles, line starts, fold levels, line states, markers, margins, annotations,
//! indicators and the undo history. A Rust lexer from `src/lexlib` styles and folds both
//! documents through their `IDocument` interfaces.

use std::cell::RefCell;
use std::ffi::{c_char, c_void};
use std::rc::Rc;

use crate::sci::case_folder::{CaseFolder, CaseFolderTable, CaseFolderUnicode};
use crate::sci::cell_buffer::{LineCharacterIndexType, LineEndType};
use crate::sci::char_classify::CharacterClass;
use crate::sci::document::{
    discard_last_combined_character, document_option, find_option, modification, transform_line_ends, DocModification,
    DocWatcher, Document, DocumentError, EndOfLine, HighlightDelimiter, LexInterface, Range, Status, StyledText, ViewState,
    CP_UTF8,
};
use crate::sci::{Line, Position};

unsafe extern "C" {
    fn notex_doc_oracle_new(options: i32) -> *mut c_void;
    fn notex_doc_oracle_free(oracle: *mut c_void);
    fn notex_doc_oracle_op(oracle: *mut c_void, op: i32, args: *const i64, text: *const u8, length: usize, status: *mut i32) -> i64;
    fn notex_doc_oracle_values(oracle: *mut c_void, length: *mut usize) -> *const i64;
    fn notex_doc_oracle_log(oracle: *mut c_void, length: *mut usize) -> *const i64;
}

/// Deterministic generator (SplitMix64) so failures reproduce from the seed.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..n` (0 when n is 0).
    fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }

    /// Uniform in `low..=high`.
    fn range(&mut self, low: i64, high: i64) -> i64 {
        if high <= low { low } else { low + self.below((high - low + 1) as usize) as i64 }
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<'a>(&mut self, items: &[&'a [u8]]) -> &'a [u8] {
        items[self.below(items.len())]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Reply {
    /// 0 returned, 1 `Failure` (ret is its status), 2 runtime error, 3 regex error.
    status: i32,
    ret: i64,
    values: Vec<i64>,
}

fn slice_of(data: *const i64, length: usize) -> Vec<i64> {
    if length == 0 { Vec::new() } else { unsafe { std::slice::from_raw_parts(data, length) }.to_vec() }
}

struct Oracle(*mut c_void);

impl Oracle {
    fn new(options: i32) -> Self {
        Self(unsafe { notex_doc_oracle_new(options) })
    }

    fn op(&mut self, op: i32, a: &[i64; 5], text: Option<&[u8]>) -> Reply {
        let (data, length) = match text {
            Some(text) => (text.as_ptr(), text.len()),
            None => (std::ptr::null(), 0),
        };
        let mut status = 0;
        let ret = unsafe { notex_doc_oracle_op(self.0, op, a.as_ptr(), data, length, &mut status) };
        let mut count = 0;
        let values = unsafe { notex_doc_oracle_values(self.0, &mut count) };
        let values = if status == 0 { slice_of(values, count) } else { Vec::new() };
        Reply { status, ret, values }
    }

    fn take_log(&mut self) -> Vec<i64> {
        let mut count = 0;
        let log = unsafe { notex_doc_oracle_log(self.0, &mut count) };
        slice_of(log, count)
    }
}

impl Drop for Oracle {
    fn drop(&mut self) {
        unsafe { notex_doc_oracle_free(self.0) };
    }
}

// Watcher behaviours, the same in the oracle.
const CLEAR_READ_ONLY_ON_ATTEMPT: i32 = 1;
const CHANGE_INSERTION: i32 = 2;
const CONTAINER_STYLING: i32 = 4;

type Log = Rc<RefCell<Vec<i64>>>;

struct RecordingWatcher {
    log: Log,
    behaviour: i32,
}

impl RecordingWatcher {
    fn push(&self, values: &[i64]) {
        self.log.borrow_mut().extend_from_slice(values);
    }
}

impl DocWatcher for RecordingWatcher {
    fn notify_modify_attempt(&self, doc: &mut Document, _user_data: usize) {
        self.push(&[0]);
        if self.behaviour & CLEAR_READ_ONLY_ON_ATTEMPT != 0 {
            doc.set_read_only(false);
        }
    }

    fn notify_save_point(&self, _doc: &mut Document, _user_data: usize, at_save_point: bool) {
        self.push(&[1, i64::from(at_save_point)]);
    }

    fn notify_modified(&self, doc: &mut Document, mh: &DocModification, _user_data: usize) {
        self.push(&[
            2,
            i64::from(mh.modification_type),
            mh.position as i64,
            mh.length as i64,
            mh.lines_added as i64,
            mh.line as i64,
            i64::from(mh.fold_level_now),
            i64::from(mh.fold_level_prev),
            mh.annotation_lines_added as i64,
            mh.token as i64,
            mh.new_pos as i64,
        ]);
        let has_text = mh.text.is_some() && mh.length > 0;
        self.push(&[i64::from(has_text)]);
        if let Some(text) = mh.text.as_deref().filter(|_| has_text) {
            let bytes: Vec<i64> = (0..mh.length as usize).map(|i| text.get(i).map_or(-1, |&b| i64::from(b))).collect();
            self.push(&bytes);
            if self.behaviour & CHANGE_INSERTION != 0 && mh.modification_type & modification::INSERT_CHECK != 0 && text.first() == Some(&b'#') {
                let length = (mh.length as usize).min(text.len());
                doc.change_insertion(&text[1..length]);
            }
        }
    }

    fn notify_deleted(&self, _doc: &mut Document, _user_data: usize) {
        self.push(&[3]);
    }

    fn notify_style_needed(&self, doc: &mut Document, _user_data: usize, end_pos: Position) {
        self.push(&[4, end_pos as i64]);
        if self.behaviour & CONTAINER_STYLING != 0 {
            let start = doc.line_start(doc.sci_line_from_position(doc.get_end_styled()));
            let styles: Vec<u8> = (start..end_pos).map(|pos| ((i64::from(doc.char_at(pos)) + pos as i64) % 31) as u8).collect();
            doc.start_styling(start);
            doc.set_styles(end_pos - start, &styles);
        }
    }

    fn notify_error_occurred(&self, _doc: &mut Document, _user_data: usize, status: Status) {
        self.push(&[5, i64::from(status.0)]);
    }

    fn notify_group_completed(&self, _doc: &mut Document, _user_data: usize) {
        self.push(&[6]);
    }
}

struct RecordingViewState(Log);

impl ViewState for RecordingViewState {
    fn truncate_undo(&self, index: i32) {
        self.0.borrow_mut().extend_from_slice(&[7, i64::from(index)]);
    }
}

/// The case folders the oracle installs for each code page (`FolderFor`).
fn folder_for(code_page: i32) -> Box<dyn CaseFolder> {
    if code_page == CP_UTF8 {
        return Box::new(CaseFolderUnicode::new());
    }
    let mut folder = CaseFolderTable::new();
    if code_page == 0 {
        for ch in 0xC0u8..=0xDE {
            if ch != 0xD7 {
                folder.set_translation(ch, ch + 0x20);
            }
        }
    }
    Box::new(folder)
}

fn error_reply(error: DocumentError) -> (i32, i64) {
    match error {
        DocumentError::Failure(status) => (1, i64::from(status.0)),
        DocumentError::Runtime(_) => (2, 0),
        DocumentError::Regex => (3, 0),
    }
}

/// The bytes a C string argument holds: up to the first NUL.
fn c_string(text: &[u8]) -> &[u8] {
    &text[..text.iter().position(|&b| b == 0).unwrap_or(text.len())]
}

fn push_bytes(values: &mut Vec<i64>, bytes: &[u8]) {
    values.extend(bytes.iter().map(|&b| i64::from(b)));
}

fn push_styled(values: &mut Vec<i64>, st: &StyledText<'_>) {
    let byte = |data: Option<&[u8]>, i: usize| data.and_then(|d| d.get(i)).map_or(-1, |&b| i64::from(b));
    values.push(st.length as i64);
    values.push(i64::from(st.text.is_some()));
    if st.text.is_some() {
        values.extend((0..st.length).map(|i| byte(st.text, i)));
    }
    values.push(i64::from(st.multiple_styles));
    values.push(st.style as i64);
    values.push(i64::from(st.styles.is_some()));
    if st.styles.is_some() {
        values.extend((0..st.length).map(|i| byte(st.styles, i)));
    }
}

fn snapshot(d: &mut Document, v: &mut Vec<i64>) {
    let length = d.length();
    let lines = d.lines_total();
    v.push(length as i64);
    v.push(lines as i64);
    v.push(d.get_end_styled() as i64);
    v.push(i64::from(d.get_style_clock()));
    v.push(i64::from(d.can_undo()));
    v.push(i64::from(d.can_redo()));
    v.push(i64::from(d.is_save_point()));
    v.push(i64::from(d.undo_current()));
    v.push(i64::from(d.undo_actions()));
    v.push(i64::from(d.undo_sequence_depth()));
    v.push(i64::from(d.tentative_active()));
    v.push(i64::from(d.is_read_only()));
    v.push(i64::from(d.is_collecting_undo()));
    v.push(d.get_max_line_state() as i64);
    v.push(i64::from(d.has_case_folder()));
    v.extend((0..length).map(|pos| i64::from(d.char_at(pos))));
    v.extend((0..length).map(|pos| i64::from(d.style_index_at(pos))));
    for line in 0..=lines {
        v.push(d.line_start(line) as i64);
        v.push(d.line_end(line) as i64);
        v.push(i64::from(d.get_level(line)));
        v.push(i64::from(d.get_line_state(line)));
        v.push(i64::from(d.get_mark(line, true)));
        v.push(i64::from(d.annotation_lines(line)));
        push_styled(v, &d.annotation_styled_text(line));
        push_styled(v, &d.margin_styled_text(line));
        push_styled(v, &d.eol_annotation_styled_text(line));
    }
    for indicator in 0..4 {
        let mut pos = 0;
        while pos < length {
            v.push(pos as i64);
            v.push(i64::from(d.decorations.value_at(indicator, pos)));
            let end = d.decorations.end(indicator, pos);
            v.push(end as i64);
            if end <= pos {
                break;
            }
            pos = end;
        }
    }
    v.extend((0..=length).map(|pos| i64::from(d.decorations.all_on_for(pos))));
    for undo in 0..d.undo_actions() {
        v.push(i64::from(d.undo_action_type(undo)));
        v.push(d.undo_action_position(undo) as i64);
        let text = d.undo_action_text(undo).to_vec();
        v.push(text.len() as i64);
        push_bytes(v, &text);
    }
}

fn index_type(value: i64) -> LineCharacterIndexType {
    LineCharacterIndexType(value as i32)
}

fn char_class(value: i64) -> CharacterClass {
    CharacterClass::from_value(value as i32).expect("a character class")
}

fn eol(value: i64) -> EndOfLine {
    match value {
        0 => EndOfLine::CrLf,
        1 => EndOfLine::Cr,
        _ => EndOfLine::Lf,
    }
}

struct Port {
    doc: *mut Document,
    log: Log,
    watcher: Option<Rc<RecordingWatcher>>,
}

impl Port {
    fn new(options: i32) -> Self {
        let doc = Box::into_raw(Document::new(options));
        unsafe { (*doc).add_ref() };
        Self { doc, log: Rc::new(RefCell::new(Vec::new())), watcher: None }
    }

    fn take_log(&mut self) -> Vec<i64> {
        std::mem::take(&mut *self.log.borrow_mut())
    }

    fn op(&mut self, op: i32, a: &[i64; 5], text: Option<&[u8]>) -> Reply {
        let mut values = Vec::new();
        match self.run(op, a, text, &mut values) {
            Ok(ret) => Reply { status: 0, ret, values },
            Err(error) => {
                let (status, ret) = error_reply(error);
                Reply { status, ret, values: Vec::new() }
            }
        }
    }

    fn run(&mut self, op: i32, a: &[i64; 5], text: Option<&[u8]>, v: &mut Vec<i64>) -> Result<i64, DocumentError> {
        // SAFETY: the document lives until the port is dropped and is only reached here.
        let d = unsafe { &mut *self.doc };
        let t = text.unwrap_or(&[]);
        let (a0, a1, a2) = (a[0] as Position, a[1] as Position, a[2] as Position);
        let b = |value: bool| i64::from(value);
        Ok(match op {
            0 => {
                snapshot(d, v);
                0
            }
            1 => d.insert_string(a0, t)? as i64,
            2 => b(d.delete_chars(a0, a1)),
            3 => d.undo()? as i64,
            4 => d.redo() as i64,
            5 => {
                d.begin_undo_action(a[0] != 0);
                0
            }
            6 => {
                d.end_undo_action();
                0
            }
            7 => {
                d.add_undo_action(a0, a[1] != 0);
                0
            }
            8 => {
                d.set_save_point();
                0
            }
            9 => {
                d.set_read_only(a[0] != 0);
                0
            }
            10 => b(d.set_undo_collection(a[0] != 0)),
            11 => {
                d.delete_undo_history();
                0
            }
            12 => {
                d.tentative_start();
                0
            }
            13 => {
                d.tentative_commit();
                0
            }
            14 => {
                d.tentative_undo()?;
                0
            }
            15 => {
                d.change_history_set(a[0] != 0);
                0
            }
            16 => {
                d.start_styling(a0);
                0
            }
            17 => b(d.set_style_for(a0, a[1] as u8)),
            18 => b(d.set_styles(a0, t)),
            19 => {
                d.ensure_styled_to(a0);
                0
            }
            20 => i64::from(d.set_level(a0 as Line, a[1] as i32)),
            21 => d.get_last_child(a0 as Line, (a[1] >= 0).then_some(a[1] as i32), a2 as Line) as i64,
            22 => d.get_fold_parent(a0 as Line) as i64,
            23 => {
                d.clear_levels();
                0
            }
            24 => {
                let mut hd = HighlightDelimiter::default();
                hd.set_enabled(true);
                d.get_highlight_delimiters(&mut hd, a0 as Line, a1 as Line);
                for line in a0 as Line - 3..=a0 as Line + 3 {
                    v.push(b(hd.needs_drawing(line)));
                    v.push(b(hd.is_fold_block_highlighted(line)));
                    v.push(b(hd.is_head_of_fold_block(line)));
                    v.push(b(hd.is_body_of_fold_block(line)));
                    v.push(b(hd.is_tail_of_fold_block(line)));
                }
                0
            }
            25 => i64::from(d.add_mark(a0 as Line, a[1] as i32)),
            26 => {
                d.add_mark_set(a0 as Line, a[1] as i32);
                0
            }
            27 => {
                d.delete_mark(a0 as Line, a[1] as i32);
                0
            }
            28 => {
                d.delete_mark_from_handle(a[0] as i32);
                0
            }
            29 => {
                d.delete_all_marks(a[0] as i32);
                0
            }
            30 => d.line_from_handle(a[0] as i32) as i64,
            31 => d.marker_next(a0 as Line, a[1] as i32) as i64,
            32 => i64::from(d.marker_number_from_line(a0 as Line, a[1] as i32)),
            33 => i64::from(d.marker_handle_from_line(a0 as Line, a[1] as i32)),
            34 => i64::from(d.set_line_state(a0 as Line, a[1] as i32)),
            35 => {
                d.annotation_set_text(a0 as Line, text.map(c_string));
                0
            }
            36 => {
                d.annotation_set_style(a0 as Line, a[1] as i32);
                0
            }
            37 => {
                d.annotation_set_styles(a0 as Line, t);
                0
            }
            38 => {
                d.annotation_clear_all();
                0
            }
            39 => {
                d.margin_set_text(a0 as Line, text.map(c_string));
                0
            }
            40 => {
                d.margin_set_style(a0 as Line, a[1] as i32);
                0
            }
            41 => {
                d.margin_set_styles(a0 as Line, t);
                0
            }
            42 => {
                d.margin_clear_all();
                0
            }
            43 => {
                d.eol_annotation_set_text(a0 as Line, text.map(c_string));
                0
            }
            44 => {
                d.eol_annotation_set_style(a0 as Line, a[1] as i32);
                0
            }
            45 => {
                d.eol_annotation_clear_all();
                0
            }
            46 => {
                d.decoration_set_current_indicator(a[0] as i32);
                0
            }
            47 => {
                d.decoration_fill_range(a0, a[1] as i32, a2);
                0
            }
            48 => i64::from(d.len_char(a0)),
            49 => d.move_position_outside_char(a0, a1, a[2] != 0) as i64,
            50 => d.next_position(a0, a[1] as i32) as i64,
            51 => {
                let ce = d.character_after(a0);
                v.push(i64::from(ce.width_bytes));
                i64::from(ce.character)
            }
            52 => {
                let ce = d.character_before(a0);
                v.push(i64::from(ce.width_bytes));
                i64::from(ce.character)
            }
            53 => d.get_relative_position(a0, a1) as i64,
            54 => d.get_relative_position_utf16(a0, a1) as i64,
            55 => {
                let (character, width) = d.get_character_and_width(a0);
                v.push(width as i64);
                i64::from(character)
            }
            56 => b(d.is_crlf(a0)),
            57 => d.extend_word_select(a0, a[1] as i32, a[2] != 0) as i64,
            58 => d.next_word_start(a0, a[1] as i32) as i64,
            59 => d.next_word_end(a0, a[1] as i32) as i64,
            60 => b(d.is_word_start_at(a0)) + 2 * b(d.is_word_end_at(a0)) + 4 * b(d.is_word_at(a0, a1)),
            61 => d.word_part_left(a0) as i64,
            62 => d.word_part_right(a0) as i64,
            63 => d.extend_style_range(a0, a[1] as i32, a[2] != 0) as i64,
            64 => d.para_up(a0) as i64,
            65 => d.para_down(a0) as i64,
            66 => d.brace_match(a0, 0, a1, a[2] != 0) as i64,
            67 => d.vc_home_position(a0) as i64,
            68 => d.get_column(a0) as i64,
            69 => d.find_column(a0 as Line, a1) as i64,
            70 => d.count_characters(a0, a1) as i64,
            71 => d.count_utf16(a0, a1) as i64,
            72 => i64::from(d.get_line_indentation(a0 as Line)),
            73 => d.get_line_indent_position(a0 as Line) as i64,
            74 => d.line_from_position_after(a0 as Line, a1) as i64,
            75 => b(d.is_white_line(a0 as Line)),
            76 => d.safe_segment(t) as i64,
            77 => i64::from(d.dbcs_draw_bytes(t)),
            78 => d.word_character_class(a[0] as u32) as i64,
            79 => {
                let mut length = t.len() as Position;
                let pos = d.find_text(a0, a1, t, a[2] as i32, &mut length)?;
                v.push(length as i64);
                pos as i64
            }
            80 => {
                let mut length = t.len() as Position;
                let substituted = d.substitute_by_position(t, &mut length)?;
                v.push(b(substituted.is_some()));
                if let Some(substituted) = substituted {
                    v.push(length as i64);
                    push_bytes(v, &substituted[..length as usize]);
                }
                0
            }
            81 => {
                d.convert_line_ends(eol(a[0]))?;
                0
            }
            82 => {
                let transformed = transform_line_ends(t, eol(a[0]));
                push_bytes(v, &transformed);
                transformed.len() as i64
            }
            83 => d.set_line_indentation(a0 as Line, a1)? as i64,
            84 => {
                d.indent(a[0] != 0, a1 as Line, a2 as Line)?;
                0
            }
            85 => d.back_space(a0, a[1] != 0)? as i64,
            86 => {
                d.del_char(a0);
                0
            }
            87 => {
                d.del_char_back(a0);
                0
            }
            88 => {
                d.tab_in_chars = a[0] as i32;
                d.indent_in_chars = a[1] as i32;
                d.actual_indent_in_chars = a[2] as i32;
                d.use_tabs = a[3] != 0;
                d.backspace_unindents = a[4] != 0;
                0
            }
            89 => {
                d.set_char_classes(c_string(t), char_class(a[0]));
                0
            }
            90 => {
                d.set_default_char_classes(a[0] != 0);
                0
            }
            91 => {
                let chars = d.get_chars_of_class(char_class(a[0]));
                push_bytes(v, &chars);
                chars.len() as i64
            }
            92 => i64::from(d.add_data(t)),
            93 => {
                d.change_lexer_state(a0, a1);
                0
            }
            94 => {
                d.set_error_status(a[0] as i32);
                0
            }
            95 => {
                d.allocate_line_character_index(index_type(a[0]));
                0
            }
            96 => {
                d.release_line_character_index(index_type(a[0]));
                0
            }
            97 => {
                v.push(i64::from(d.line_character_index().0));
                v.push(d.line_from_position_index(a0, index_type(a[1])) as i64);
                d.index_line_start(a2 as Line, index_type(a[1])) as i64
            }
            98 => {
                let view: Option<Rc<dyn ViewState>> = if a[1] != 0 { Some(Rc::new(RecordingViewState(self.log.clone()))) } else { None };
                d.set_view_state(a[0] as usize, view);
                0
            }
            99 => b(d.set_dbcs_code_page(a[0] as i32)),
            100 => {
                let folder = (a[0] != 0).then(|| folder_for(d.dbcs_code_page));
                d.set_case_folder(folder);
                0
            }
            101 => {
                let watcher = Rc::new(RecordingWatcher { log: self.log.clone(), behaviour: a[0] as i32 });
                self.watcher = Some(watcher.clone());
                b(d.add_watcher(watcher, 0))
            }
            102 => i64::from(d.get_mark(a0 as Line, a[1] != 0)),
            103 => {
                let mut pli = LexInterface::new();
                pli.set_instance(a[0] as usize as *mut c_void);
                d.set_lex_interface(Some(Box::new(pli)));
                0
            }
            104 => d.line_end_types_supported().0 as i64,
            105 => b(d.set_line_end_types_allowed(if a[0] != 0 { LineEndType::Unicode } else { LineEndType::Default })),
            106 => i64::from(d.get_character_and_width(a0).0),
            107 => b(d.matches_word_options(a[0] != 0, a[1] != 0, a2, a[3] as Position)),
            108 => {
                let mut view = t;
                let discarded = discard_last_combined_character(&mut view);
                v.push(view.len() as i64);
                b(discarded)
            }
            109 => {
                let mut range = Range { start: a0, end: a1 };
                let view = d.trim_replacement(t, &mut range);
                v.push(range.start as i64);
                v.push(range.end as i64);
                v.push((view.as_ptr() as usize - t.as_ptr() as usize) as i64);
                view.len() as i64
            }
            110 => {
                d.set_character_category_optimization(a[0] as i32);
                i64::from(d.character_category_optimization())
            }
            111 => {
                d.annotation_set_text(a0 as Line, text.map(c_string));
                i64::from(d.annotation_lines(a0 as Line))
            }
            112 => d.code_page_family() as i64,
            113 => b(d.is_dbcs_dual_byte_at(a0)),
            114 => i64::from(d.dbcs_min_trail_byte()),
            115 => d.clamp_position_into_document(a0) as i64,
            116 => i64::from(d.options()),
            117 => i64::from(d.undo_sequence_depth()),
            118 => i64::from(d.extract_character(a0).character),
            _ => panic!("unknown operation {op}"),
        })
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        unsafe { Document::release(self.doc) };
    }
}

/// Lexer properties applied to both documents' lexers.
const LEXER_PROPERTIES: &[(&str, &str)] =
    &[("fold", "1"), ("fold.comment", "1"), ("fold.preprocessor", "1"), ("fold.compact", "0"), ("lexer.cpp.track.preprocessor", "1")];

/// A C++ lexer from the Rust `lexlib` registry, configured for folding.
fn create_lexer() -> *mut c_void {
    type PropertySet = unsafe extern "system-unwind" fn(*mut c_void, *const c_char, *const c_char) -> isize;
    type WordListSet = unsafe extern "system-unwind" fn(*mut c_void, i32, *const c_char) -> isize;
    let lexer = crate::lexlib::registry::find("lmCPP").expect("the C++ lexer").create();
    unsafe {
        let table = *lexer.cast::<*const usize>();
        let property_set: PropertySet = std::mem::transmute(*table.add(5));
        let word_list_set: WordListSet = std::mem::transmute(*table.add(7));
        for (key, value) in LEXER_PROPERTIES {
            let key = std::ffi::CString::new(*key).unwrap();
            let value = std::ffi::CString::new(*value).unwrap();
            property_set(lexer, key.as_ptr(), value.as_ptr());
        }
        word_list_set(lexer, 0, c"int return if else while for".as_ptr());
        word_list_set(lexer, 1, c"size_t string".as_ptr());
    }
    lexer
}

const ASCII_PIECES: &[&[u8]] = &[
    b"a", b"b", b"Word", b"word", b"WORD", b"wOrd", b" ", b"  ", b"\t", b"\n", b"\n", b"\r\n", b"\r", b"x_y", b"camelCase",
    b"Snake_Case2", b"(", b")", b"{", b"}", b"[", b"]", b"<", b">", b".", b",", b"#", b"int ", b"/* c */", b"// c\n",
    b"\"s\"", b"'c'", b"0x1F", b"123", b"#if A\n", b"#endif\n", b"\\", b"\0", b"if (x) {\n", b"}\n", b"    ", b"\t\t",
];
const UTF8_PIECES: &[&[u8]] = &[
    "é".as_bytes(), "É".as_bytes(), "€".as_bytes(), "😀".as_bytes(), "한글".as_bytes(), "e\u{301}".as_bytes(),
    "Ωμέγα".as_bytes(), "ǅ".as_bytes(), "\u{3000}".as_bytes(), "\u{2028}".as_bytes(), "\u{2029}".as_bytes(),
    "\u{85}".as_bytes(), "\u{200D}".as_bytes(), "ﬀ".as_bytes(), "İ".as_bytes(), "ß".as_bytes(),
];
/// Fragments that are not whole UTF-8 characters.
const UTF8_FRAGMENTS: &[&[u8]] = &[&[0xE2], &[0xE2, 0x80], &[0x80], &[0xA8], &[0xC2], &[0xF0, 0x9F], &[0x98, 0x80], &[0xFF], &[0xC3]];
/// Fragments that cannot form a Unicode line end with their neighbours, for documents
/// with Unicode line ends.
const UTF8_SAFE_FRAGMENTS: &[&[u8]] = &[&[0xF0, 0x9F], &[0x98], &[0xFF], &[0xC3], &[0xE6], &[0xE6, 0x97]];
const DBCS_PIECES: &[&[u8]] = &[
    &[0x81, 0x40], &[0x82, 0xA0], &[0x82, 0xC0], &[0x95, 0x5C], &[0xB0, 0xA1], &[0xA4, 0xA2], &[0xC7, 0xD1], &[0xFE, 0xFE],
    &[0x81, 0x41], &[0x81], &[0xE0], &[0xA1], &[0xDF], &[0x80], &[0xFF], &[0x82, 0x0A], &[0x88, 0x61],
];
const LATIN1_PIECES: &[&[u8]] = &[&[0xC0], &[0xE0], &[0xC9], &[0xE9], &[0xD7], &[0xF7], &[0xFF], &[0xA0], &[0x85], &[0xDF]];
const REGEX_PIECES: &[&[u8]] = &[
    b".", b"*", b"+", b"?", b"[a-z]", b"[^ ]", b"[A-Z0-9_]", b"^", b"$", b"\\<", b"\\>", b"\\(", b"\\)", b"\\1", b"\\w", b"\\s",
    b"\\d", b"\\b", b"\\S", b"\\W", b"\\t", b"\\n", b"\\x41", b"[", b"]", b"\\", b"a", b"w", b"or", b"d", b"(", b")", b"{",
    b"[[:alpha:]]", b"\\.", b"[]a]", b"[a-]",
];

const MAX_LENGTH: i64 = 1500;
const SEEDS: u64 = 24;
const STEPS: usize = 2500;

#[derive(Debug, Clone, Copy)]
struct Config {
    seed: u64,
    code_page: i32,
    options: i32,
    /// Watcher behaviour, or `None` for a document without a watcher.
    behaviour: Option<i32>,
    lexer: bool,
    unicode_line_ends: bool,
    change_history: bool,
}

fn configs() -> Vec<Config> {
    let code_pages = [CP_UTF8, 0, 932, 949, 936, CP_UTF8];
    (0..SEEDS)
        .map(|seed| {
            let code_page = code_pages[seed as usize % code_pages.len()];
            let options = match seed % 4 {
                1 => document_option::TEXT_LARGE,
                3 if seed % 8 == 3 => document_option::STYLES_NONE,
                _ => document_option::DEFAULT,
            };
            let lexer = seed % 3 == 1 || (code_page == CP_UTF8 && seed % 6 == 5);
            Config {
                seed,
                code_page,
                options,
                behaviour: if seed == 7 { None } else { Some([0, 1, 2, 4, 7, 3][seed as usize % 6]) },
                lexer,
                unicode_line_ends: lexer && code_page == CP_UTF8 && seed % 2 == 1,
                change_history: seed % 5 == 2,
            }
        })
        .collect()
}

struct Walk {
    rng: Rng,
    oracle: Oracle,
    port: Port,
    config: Config,
    step: usize,
    queries: usize,
    /// A case folder is installed: case-insensitive plain search needs one.
    folder: bool,
    /// Text changed while undo collection was off. The application then empties the
    /// undo history before undoing (see `tests/sci_cell_buffer_reference.rs`).
    uncollected_edits: bool,
    collecting: bool,
    trace: bool,
    stats: Stats,
}

/// What a walk did, to show that it exercised the documents.
#[derive(Debug, Default, Clone, Copy)]
struct Stats {
    /// Notifications of inserted or deleted text.
    text_changes: usize,
    /// Undo or redo steps performed.
    undo_redo_steps: usize,
    /// Searches that found a match.
    found: usize,
    notifications: usize,
}

impl Stats {
    fn add(&mut self, log: &[i64]) {
        let mut i = 0;
        while i < log.len() {
            self.notifications += 1;
            i += match log[i] {
                0 | 3 | 6 => 1,
                2 => {
                    let flags = log[i + 1] as i32;
                    if flags & (modification::INSERT_TEXT | modification::DELETE_TEXT) != 0 {
                        self.text_changes += 1;
                        if flags & (modification::UNDO | modification::REDO) != 0 {
                            self.undo_redo_steps += 1;
                        }
                    }
                    let has_text = log[i + 11] != 0;
                    12 + if has_text { log[i + 3] as usize } else { 0 }
                }
                _ => 2,
            };
        }
    }
}

impl Walk {
    fn new(config: Config) -> Self {
        Self {
            rng: Rng::new(config.seed),
            oracle: Oracle::new(config.options),
            port: Port::new(config.options),
            config,
            step: 0,
            queries: 0,
            folder: false,
            uncollected_edits: false,
            collecting: true,
            trace: std::env::var_os("NOTEX_SCI_TRACE").is_some(),
            stats: Stats::default(),
        }
    }

    fn doc(&self) -> &Document {
        // SAFETY: the port owns the document and nothing else uses it during this call.
        unsafe { &*self.port.doc }
    }

    /// Apply one operation to both documents and require the same result and the
    /// same notifications.
    fn both_text(&mut self, op: i32, a: [i64; 5], text: Option<&[u8]>) -> Reply {
        if self.trace {
            eprintln!("  step {} op {op}({a:?}, {:?})", self.step, text.map(String::from_utf8_lossy));
        }
        let expected = self.oracle.op(op, &a, text);
        if self.trace {
            eprintln!("    original returned {}", expected.ret);
        }
        let actual = self.port.op(op, &a, text);
        self.queries += 1;
        let context = || format!("operation {op}({a:?}, {:?}) at step {} of {:?}", text.map(String::from_utf8_lossy), self.step, self.config);
        if actual != expected {
            if actual.status != expected.status || actual.ret != expected.ret {
                panic!("{}: returned {:?}/{} instead of {:?}/{}", context(), actual.status, actual.ret, expected.status, expected.ret);
            }
            first_difference(&actual.values, &expected.values, &context());
        }
        let expected_log = self.oracle.take_log();
        let actual_log = self.port.take_log();
        self.stats.add(&expected_log);
        if op == 79 && expected.status == 0 && expected.ret >= 0 {
            self.stats.found += 1;
        }
        if actual_log != expected_log {
            first_difference(&actual_log, &expected_log, &format!("notifications of {}", context()));
        }
        expected
    }

    fn both(&mut self, op: i32, a: &[i64]) -> Reply {
        let mut args = [0; 5];
        args[..a.len()].copy_from_slice(a);
        self.both_text(op, args, None)
    }

    fn with_text(&mut self, op: i32, a: &[i64], text: &[u8]) -> Reply {
        let mut args = [0; 5];
        args[..a.len()].copy_from_slice(a);
        self.both_text(op, args, Some(text))
    }

    fn length(&self) -> i64 {
        self.doc().length() as i64
    }

    fn lines(&self) -> i64 {
        self.doc().lines_total() as i64
    }

    fn position(&mut self) -> i64 {
        let length = self.length();
        let position = self.rng.range(0, length);
        if self.config.unicode_line_ends {
            // Edits inside a Unicode line end can later join its pieces again (see
            // `line_index_broken`), so these walks stay on character boundaries.
            return self.doc().move_position_outside_char(position as Position, -1, false) as i64;
        }
        position
    }

    /// A position that may lie just outside the document.
    fn loose_position(&mut self) -> i64 {
        let length = self.length();
        if self.rng.chance(5) { self.rng.range(-2, length + 2) } else { self.rng.range(0, length) }
    }

    fn line(&mut self) -> i64 {
        let lines = self.lines();
        self.rng.range(0, lines - 1)
    }

    fn piece(&mut self) -> &'static [u8] {
        match self.config.code_page {
            CP_UTF8 if self.rng.chance(30) => {
                if self.rng.chance(15) {
                    if self.config.unicode_line_ends { self.rng.pick(UTF8_SAFE_FRAGMENTS) } else { self.rng.pick(UTF8_FRAGMENTS) }
                } else {
                    self.rng.pick(UTF8_PIECES)
                }
            }
            0 if self.rng.chance(20) => self.rng.pick(LATIN1_PIECES),
            932 | 949 | 936 if self.rng.chance(35) => self.rng.pick(DBCS_PIECES),
            _ => self.rng.pick(ASCII_PIECES),
        }
    }

    fn random_text(&mut self, most: usize) -> Vec<u8> {
        let mut text = Vec::new();
        for _ in 0..self.rng.range(1, most as i64) {
            text.extend_from_slice(self.piece());
        }
        text
    }

    /// Text without NUL for operations that take C strings.
    fn c_text(&mut self, most: usize) -> Vec<u8> {
        let mut text = self.random_text(most);
        text.retain(|&b| b != 0);
        text.truncate(40);
        text
    }

    /// A substring of the document, sometimes with its case changed, to search for.
    fn needle(&mut self) -> Vec<u8> {
        let length = self.length();
        if length == 0 || self.rng.chance(15) {
            return self.random_text(2);
        }
        let start = self.rng.range(0, length - 1);
        let count = self.rng.range(1, 6).min(length - start);
        let mut needle: Vec<u8> = (start..start + count).map(|pos| self.doc().char_at(pos as Position)).collect();
        if self.rng.chance(40) {
            for b in &mut needle {
                if b.is_ascii_alphabetic() && self.rng.chance(50) {
                    *b ^= 0x20;
                }
            }
        }
        needle
    }

    /// Record an edit made while undo collection is off; see `uncollected_edits`.
    fn note_edit(&mut self) {
        self.uncollected_edits |= !self.collecting;
    }

    fn settle_history(&mut self) {
        if self.uncollected_edits {
            self.both(11, &[]);
            self.uncollected_edits = false;
        }
    }

    /// Whether the document's line index disagrees with its text. The original only
    /// re-checks a CR LF join when a deletion joins bytes, so a Unicode line end made
    /// by joining is never indexed and a later edit of it corrupts the oracle's heap
    /// (see `joins_line_end` in `tests/sci_cell_buffer_reference.rs`). The walk ends
    /// when that happens; both documents agreed up to that point.
    fn line_index_broken(&self) -> bool {
        let d = self.doc();
        let length = d.length();
        let unicode = d.get_line_end_types_active() == LineEndType::Unicode;
        let mut lines = 1;
        let mut pos = 0;
        while pos < length {
            let ch = d.char_at(pos);
            let next = d.char_at(pos + 1);
            let unicode_line_end =
                (ch == 0xE2 && next == 0x80 && matches!(d.char_at(pos + 2), 0xA8 | 0xA9)) || (ch == 0xC2 && next == 0x85);
            if ch == b'\n' || (ch == b'\r' && next != b'\n') || (unicode && unicode_line_end) {
                lines += 1;
            }
            pos += 1;
        }
        lines != d.lines_total()
    }

    /// Whether deleting `count` bytes at `position` would join the bytes on either side
    /// into a Unicode line end (see `line_index_broken`).
    fn joins_line_end(&self, position: i64, count: i64) -> bool {
        let d = self.doc();
        let end = (position + count) as Position;
        let position = position as Position;
        let w = [position - 2, position - 1, end, end + 1].map(|p| d.char_at(p));
        let separator = |a: u8, b: u8, c: u8| a == 0xE2 && b == 0x80 && (c == 0xA8 || c == 0xA9);
        separator(w[0], w[1], w[2]) || separator(w[1], w[2], w[3]) || (w[1] == 0xC2 && w[2] == 0x85)
    }

    fn setup(&mut self) {
        if let Some(behaviour) = self.config.behaviour {
            self.both(101, &[i64::from(behaviour)]);
        }
        self.both(99, &[i64::from(self.config.code_page)]);
        self.both(100, &[1]);
        self.folder = true;
        if self.config.lexer {
            self.set_lexer();
            if self.config.unicode_line_ends {
                self.both(105, &[1]);
            }
        }
        if self.config.change_history {
            self.both(15, &[1]);
        }
        self.both(98, &[1, 1]);
    }

    /// Give each document its own instance of the Rust C++ lexer.
    fn set_lexer(&mut self) {
        let mut args = [create_lexer() as usize as i64, 0, 0, 0, 0];
        let expected = self.oracle.op(103, &args, None);
        args[0] = create_lexer() as usize as i64;
        let actual = self.port.op(103, &args, None);
        assert_eq!(actual, expected, "setting the lexer");
    }

    fn run(&mut self, steps: usize) -> usize {
        self.setup();
        self.both(0, &[]);
        for step in 0..steps {
            self.step = step;
            self.random_step();
            self.both(0, &[]);
            if self.config.unicode_line_ends && self.line_index_broken() {
                eprintln!("  {:?}: a Unicode line end was joined at step {step}; ending the walk", self.config);
                self.report(step + 1);
                return step + 1;
            }
        }
        self.report(steps);
        steps
    }

    fn report(&self, steps: usize) {
        eprintln!(
            "  seed {:2} code page {:5} options {:#05x}: {steps} steps, {:?}, final length {} in {} lines",
            self.config.seed,
            self.config.code_page,
            self.config.options,
            self.stats,
            self.length(),
            self.lines()
        );
    }

    fn random_step(&mut self) {
        let choice = self.rng.below(1000);
        match choice {
            0..=249 => self.insert(),
            250..=379 => self.delete(),
            380..=439 => self.undo_redo(),
            440..=469 => self.undo_state(),
            470..=529 => self.styling(),
            530..=569 => self.folding(),
            570..=619 => self.markers(),
            620..=669 => self.annotations(),
            670..=699 => self.indicators(),
            700..=819 => self.navigation(),
            820..=899 => self.find(),
            900..=944 => self.indentation(),
            _ => self.rare(),
        }
    }

    fn insert(&mut self) {
        let length = self.length();
        let position = if self.rng.chance(2) && !self.config.unicode_line_ends { [-1, length + 1][self.rng.below(2)] } else { self.position() };
        let mut text = self.random_text(if length > MAX_LENGTH { 1 } else { 8 });
        if self.config.behaviour.is_some_and(|b| b & CHANGE_INSERTION != 0) && self.rng.chance(15) {
            text.insert(0, b'#');
        }
        if self.rng.chance(1) {
            text.clear();
        }
        self.note_edit();
        self.with_text(1, &[position], &text);
    }

    fn delete(&mut self) {
        let length = self.length();
        if length == 0 {
            return;
        }
        let (position, count) = if self.rng.chance(2) {
            (0, length)
        } else if self.rng.chance(3) && !self.config.unicode_line_ends {
            (self.rng.range(-1, length + 1), self.rng.range(-1, 3))
        } else {
            let position = self.position().min(length - 1);
            let most = if length > MAX_LENGTH { length - position } else { (length - position).min(10) };
            let mut count = self.rng.range(1, most);
            if self.config.unicode_line_ends {
                let end = self.doc().move_position_outside_char((position + count) as Position, 1, false) as i64;
                count = end - position;
            }
            (position, count)
        };
        if self.config.unicode_line_ends && self.joins_line_end(position, count) {
            return;
        }
        self.note_edit();
        self.both(2, &[position, count]);
    }

    fn undo_redo(&mut self) {
        self.settle_history();
        match self.rng.below(10) {
            0..=4 => {
                self.both(3, &[]);
            }
            5..=7 => {
                self.both(4, &[]);
            }
            8 => {
                self.both(14, &[]);
            }
            _ => {
                self.both(13, &[]);
            }
        }
    }

    fn undo_state(&mut self) {
        match self.rng.below(16) {
            0..=3 => {
                if self.doc().undo_sequence_depth() < 3 {
                    let coalesce = i64::from(self.rng.chance(30));
                    self.both(5, &[coalesce]);
                }
            }
            4..=7 => {
                if self.doc().undo_sequence_depth() > 0 {
                    self.both(6, &[]);
                }
            }
            8 => {
                let token = self.rng.range(0, 100);
                let coalesce = i64::from(self.rng.chance(50));
                self.both(7, &[token, coalesce]);
            }
            9 | 10 => {
                self.both(8, &[]);
            }
            11 => {
                let read_only = i64::from(self.rng.chance(30));
                self.both(9, &[read_only]);
            }
            12 => {
                self.collecting = self.rng.chance(70);
                let collecting = i64::from(self.collecting);
                self.both(10, &[collecting]);
            }
            13 => {
                self.both(11, &[]);
                self.uncollected_edits = false;
            }
            14 => {
                self.both(12, &[]);
            }
            _ => {
                if self.config.change_history {
                    let on = i64::from(self.rng.chance(80));
                    self.both(15, &[on]);
                } else {
                    self.both(117, &[]);
                }
            }
        }
    }

    fn styling(&mut self) {
        let length = self.length();
        match self.rng.below(8) {
            0 | 1 => {
                let position = self.rng.range(-1, length + 1);
                self.both(16, &[position]);
                let count = self.rng.range(-1, 20);
                let style = self.rng.range(0, 40);
                self.both(17, &[count, style]);
            }
            2 | 3 => {
                let position = self.rng.range(-1, length + 1);
                self.both(16, &[position]);
                let count = self.rng.range(0, 20);
                let styles: Vec<u8> = (0..count).map(|_| self.rng.below(40) as u8).collect();
                self.with_text(18, &[count], &styles);
            }
            4..=6 => {
                let position = if self.rng.chance(50) { length } else { self.position() };
                self.both(19, &[position]);
            }
            _ => {
                let start = self.position();
                let end = self.rng.range(start, length);
                self.both(93, &[start, end]);
            }
        }
    }

    fn level(&mut self) -> i64 {
        let mut level = 0x400 + self.rng.range(-1, 4);
        if self.rng.chance(25) {
            level |= 0x2000;
        }
        if self.rng.chance(15) {
            level |= 0x1000;
        }
        level
    }

    fn folding(&mut self) {
        let lines = self.lines();
        match self.rng.below(10) {
            0..=3 => {
                let line = self.rng.range(-1, lines + 1);
                let level = self.level();
                self.both(20, &[line, level]);
            }
            4 | 5 => {
                let line = self.line();
                let level = if self.rng.chance(50) { -1 } else { self.level() };
                let last = if self.rng.chance(50) { -1 } else { self.line() };
                self.both(21, &[line, level, last]);
            }
            6 => {
                let line = self.rng.range(-1, lines);
                self.both(22, &[line]);
            }
            7 | 8 => {
                let line = self.line();
                let last = if self.rng.chance(30) { -1 } else { self.line() };
                self.both(24, &[line, last]);
            }
            _ => {
                if self.rng.chance(20) {
                    self.both(23, &[]);
                } else {
                    let line = self.rng.range(-1, lines + 1);
                    let state = self.rng.range(0, 5);
                    self.both(34, &[line, state]);
                }
            }
        }
    }

    fn markers(&mut self) {
        let lines = self.lines();
        let line = self.rng.range(-1, lines + 1);
        match self.rng.below(12) {
            0..=2 => {
                let marker = self.rng.range(0, 31);
                self.both(25, &[line, marker]);
            }
            3 => {
                let set = self.rng.range(0, 0xFF);
                self.both(26, &[line, set]);
            }
            4 => {
                let marker = self.rng.range(-1, 31);
                self.both(27, &[line, marker]);
            }
            5 => {
                let handle = self.rng.range(-1, 40);
                self.both(28, &[handle]);
            }
            6 => {
                let marker = self.rng.range(-1, 8);
                self.both(29, &[marker]);
            }
            7 => {
                let handle = self.rng.range(-1, 40);
                self.both(30, &[handle]);
            }
            8 => {
                let start = self.rng.range(0, lines);
                let mask = self.rng.range(0, 0xFF);
                self.both(31, &[start, mask]);
            }
            9 => {
                let which = self.rng.range(-1, 3);
                self.both(32, &[line, which]);
                self.both(33, &[line, which]);
            }
            _ => {
                let history = i64::from(self.rng.chance(50));
                self.both(102, &[line, history]);
            }
        }
    }

    fn annotations(&mut self) {
        let lines = self.lines();
        let line = self.rng.range(-1, lines + 1);
        let margin_line = self.rng.range(0, lines + 1);
        let style = self.rng.range(0, 40);
        let styles: Vec<u8> = (0..64).map(|_| self.rng.below(40) as u8 + 1).collect();
        match self.rng.below(14) {
            0 | 1 => {
                let text = if self.rng.chance(15) { None } else { Some(self.c_text(4)) };
                self.both_text(35, [line, 0, 0, 0, 0], text.as_deref());
            }
            2 => {
                self.both(36, &[line, style]);
            }
            3 => {
                self.with_text(37, &[line], &styles);
            }
            4 => {
                if self.rng.chance(20) {
                    self.both(38, &[]);
                } else {
                    let text = self.c_text(4);
                    self.with_text(111, &[line], &text);
                }
            }
            5 | 6 => {
                let text = if self.rng.chance(15) { None } else { Some(self.c_text(4)) };
                self.both_text(39, [margin_line, 0, 0, 0, 0], text.as_deref());
            }
            7 => {
                self.both(40, &[margin_line, style]);
            }
            8 => {
                self.with_text(41, &[margin_line], &styles);
            }
            9 => {
                self.both(42, &[]);
            }
            10 | 11 => {
                let text = if self.rng.chance(15) { None } else { Some(self.c_text(4)) };
                self.both_text(43, [line, 0, 0, 0, 0], text.as_deref());
            }
            12 => {
                self.both(44, &[line, style]);
            }
            _ => {
                self.both(45, &[]);
            }
        }
    }

    fn indicators(&mut self) {
        let indicator = self.rng.range(0, 3);
        self.both(46, &[indicator]);
        let length = self.length();
        let position = self.position();
        let fill = self.rng.range(-1, (length - position).min(30));
        let value = self.rng.range(0, 3);
        self.both(47, &[position, value, fill]);
    }

    fn navigation(&mut self) {
        let length = self.length();
        let lines = self.lines();
        let direction = [-1i64, 1][self.rng.below(2)];
        match self.rng.below(36) {
            0 => {
                let p = self.loose_position();
                self.both(48, &[p]);
            }
            1 => {
                let p = self.loose_position();
                let check = i64::from(self.rng.chance(50));
                let dir = self.rng.range(-1, 1);
                self.both(49, &[p, dir, check]);
            }
            2 => {
                let p = self.loose_position();
                self.both(50, &[p, direction]);
            }
            3 => {
                let p = self.loose_position();
                self.both(51, &[p]);
                self.both(52, &[p]);
            }
            4 => {
                let p = self.position();
                let offset = self.rng.range(-6, 6);
                self.both(53, &[p, offset]);
                self.both(54, &[p, offset]);
            }
            5 => {
                let p = self.loose_position();
                self.both(55, &[p]);
                self.both(106, &[p]);
                self.both(118, &[p]);
            }
            6 => {
                let p = self.loose_position();
                self.both(56, &[p]);
                self.both(113, &[p]);
            }
            7 | 8 => {
                let p = self.position();
                let only_word = i64::from(self.rng.chance(50));
                self.both(57, &[p, direction, only_word]);
            }
            9 | 10 => {
                let p = self.position();
                self.both(58, &[p, direction]);
                self.both(59, &[p, direction]);
            }
            11 | 12 => {
                let p = self.position();
                let end = self.rng.range(p, length);
                self.both(60, &[p, end]);
            }
            13 | 14 => {
                let p = self.position();
                self.both(61, &[p]);
                self.both(62, &[p]);
            }
            15 => {
                let p = self.position();
                let single = i64::from(self.rng.chance(50));
                self.both(63, &[p, direction, single]);
            }
            16 => {
                let p = self.position();
                self.both(64, &[p]);
                self.both(65, &[p]);
            }
            17 | 18 => {
                let p = self.position();
                let start = self.position();
                let use_start = i64::from(self.rng.chance(30));
                self.both(66, &[p, start, use_start]);
            }
            19 => {
                let p = self.position();
                self.both(67, &[p]);
                self.both(68, &[p]);
            }
            20 => {
                let line = self.rng.range(-1, lines);
                let column = self.rng.range(0, 30);
                self.both(69, &[line, column]);
            }
            21 | 22 => {
                let start = self.position();
                let end = self.position();
                self.both(70, &[start, end]);
                self.both(71, &[start, end]);
            }
            23 => {
                let line = self.rng.range(-1, lines);
                self.both(72, &[line]);
                self.both(73, &[line]);
                self.both(75, &[line]);
            }
            24 => {
                let line = self.line();
                let after = self.rng.range(0, 40);
                self.both(74, &[line, after]);
            }
            25 => {
                // At least four ASCII bytes first: SafeSegment reads before the text
                // when what it keeps of the text is shorter than two bytes.
                let mut text = b"ab, ".to_vec();
                for _ in 0..self.rng.range(0, 6) {
                    text.extend_from_slice(self.piece());
                }
                self.with_text(76, &[], &text);
            }
            26 => {
                let text = self.random_text(2);
                self.with_text(77, &[], &text);
                self.with_text(108, &[], &text);
            }
            27 => {
                let ch = if self.rng.chance(50) { self.rng.range(0, 0x100) } else { self.rng.range(0, 0x110010) };
                self.both(78, &[ch]);
            }
            28 => {
                let word = i64::from(self.rng.chance(50));
                let word_start = i64::from(self.rng.chance(50));
                let p = self.position();
                let count = self.rng.range(0, length - p);
                self.both(107, &[word, word_start, p, count]);
            }
            29 => {
                let start = self.position();
                let end = self.rng.range(start, length);
                let text = self.needle();
                self.with_text(109, &[start, end], &text);
            }
            30 => {
                let p = self.loose_position();
                self.both(115, &[p]);
                self.both(112, &[]);
                self.both(114, &[]);
                self.both(116, &[]);
                self.both(104, &[]);
            }
            31 => {
                let p = self.position();
                let offset = self.rng.range(-40, 40);
                self.both(53, &[p, offset]);
            }
            32 => {
                let style = self.rng.range(0, length);
                let start = self.rng.range(-1, length);
                self.both(66, &[style, start, 1]);
            }
            33 => {
                let line = self.line();
                self.both(72, &[line]);
            }
            34 => {
                let text = self.random_text(6);
                let mode = self.rng.range(0, 2);
                self.with_text(82, &[mode], &text);
            }
            _ => {
                let p = self.position();
                self.both(49, &[p, direction, 1]);
            }
        }
    }

    fn find(&mut self) {
        let length = self.length();
        let mut flags = 0;
        if self.rng.chance(50) {
            flags |= find_option::MATCH_CASE;
        }
        if self.rng.chance(20) {
            flags |= find_option::WHOLE_WORD;
        }
        if self.rng.chance(15) {
            flags |= find_option::WORD_START;
        }
        let regex = self.rng.chance(35);
        let needle = if regex {
            flags |= find_option::REG_EXP;
            if self.rng.chance(40) {
                flags |= find_option::POSIX;
            }
            let mut pattern = Vec::new();
            for _ in 0..self.rng.range(1, 4) {
                if self.rng.chance(30) {
                    let needle = self.needle();
                    pattern.extend(needle.into_iter().take(3));
                } else {
                    pattern.extend_from_slice(self.rng.pick(REGEX_PIECES));
                }
            }
            pattern
        } else {
            self.needle()
        };
        if flags & (find_option::MATCH_CASE | find_option::REG_EXP) == 0 && !self.folder {
            // The original dereferences the missing case folder.
            flags |= find_option::MATCH_CASE;
        }
        let (min, max) = if self.rng.chance(70) {
            let a = self.position();
            let b = self.position();
            if self.rng.chance(50) { (a.min(b), a.max(b)) } else { (a.max(b), a.min(b)) }
        } else if self.rng.chance(50) {
            (0, length)
        } else {
            (length, 0)
        };
        let found = self.with_text(79, &[min, max, i64::from(flags)], &needle);
        if regex && found.status == 0 && self.rng.chance(50) {
            let mut replacement = Vec::new();
            for _ in 0..self.rng.range(1, 4) {
                let piece: &[u8] = [&b"\\0"[..], b"\\1", b"\\2", b"\\9", b"\\n", b"\\t", b"\\\\", b"\\q", b"x", b"\\"][self.rng.below(10)];
                replacement.extend_from_slice(piece);
            }
            self.with_text(80, &[], &replacement);
        }
    }

    fn indentation(&mut self) {
        let lines = self.lines();
        match self.rng.below(10) {
            0 => {
                let tab = self.rng.range(1, 8);
                let indent = self.rng.range(0, 8);
                let actual = if indent == 0 { tab } else { indent };
                let use_tabs = i64::from(self.rng.chance(50));
                let unindents = i64::from(self.rng.chance(50));
                self.both(88, &[tab, indent, actual, use_tabs, unindents]);
            }
            1 | 2 => {
                let line = self.rng.range(0, lines);
                let indent = self.rng.range(-2, 20);
                self.note_edit();
                self.both(83, &[line, indent]);
            }
            3 => {
                let forwards = i64::from(self.rng.chance(50));
                let top = self.line();
                let bottom = self.rng.range(top, (top + 4).min(lines - 1));
                self.note_edit();
                self.both(84, &[forwards, bottom, top]);
            }
            4 | 5 => {
                let p = self.position();
                let allow = i64::from(self.rng.chance(50));
                self.note_edit();
                self.both(85, &[p, allow]);
            }
            6 => {
                let p = self.position();
                self.note_edit();
                self.both(86, &[p]);
            }
            7 => {
                let p = self.position();
                self.note_edit();
                self.both(87, &[p]);
            }
            8 => {
                // On a read-only document the original's loop never ends: a lone CR or
                // LF it cannot replace is visited again and again.
                if self.rng.chance(10) && !self.doc().is_read_only() {
                    let mode = self.rng.range(0, 2);
                    self.note_edit();
                    self.both(81, &[mode]);
                }
            }
            _ => {
                let line = self.line();
                self.both(72, &[line]);
                self.both(73, &[line]);
            }
        }
    }

    fn rare(&mut self) {
        match self.rng.below(16) {
            0 => {
                let class = self.rng.range(0, 3);
                let chars = self.c_text(2);
                self.with_text(89, &[class], &chars);
            }
            1 => {
                let include = i64::from(self.rng.chance(50));
                self.both(90, &[include]);
            }
            2 => {
                let class = self.rng.range(0, 3);
                self.both(91, &[class]);
            }
            3 => {
                if self.length() < MAX_LENGTH {
                    let text = self.random_text(6);
                    self.note_edit();
                    self.with_text(92, &[], &text);
                }
            }
            4 => {
                let status = [0, 1, 2, 3, 1001][self.rng.below(5)];
                self.both(94, &[status]);
            }
            5 => {
                let index = self.rng.range(1, 3);
                self.both(95, &[index]);
            }
            6 => {
                let index = self.rng.range(1, 3);
                self.both(96, &[index]);
            }
            7 | 8 => {
                let lines = self.lines();
                let index = self.rng.range(1, 2);
                if self.doc().line_character_index().contains(index_type(index)) {
                    let p = self.position();
                    let line = self.rng.range(0, lines);
                    self.both(97, &[p, index, line]);
                }
            }
            9 => {
                let view = self.rng.range(1, 3);
                let set = i64::from(self.rng.chance(60));
                self.both(98, &[view, set]);
            }
            10 => {
                if self.rng.chance(25) {
                    let code_page = [0, CP_UTF8, 932, 949, 936, self.config.code_page][self.rng.below(6)];
                    if self.both(99, &[i64::from(code_page)]).ret != 0 {
                        self.folder = false;
                    }
                    if self.rng.chance(80) {
                        self.both(100, &[1]);
                        self.folder = true;
                    }
                }
            }
            11 => {
                let set = self.rng.chance(70);
                self.both(100, &[i64::from(set)]);
                self.folder = set;
            }
            12 => {
                let count = [0, 0x100, 0x1000, 0x10000, 0x110000, 0x200000][self.rng.below(6)];
                self.both(110, &[count]);
            }
            13 => {
                if self.config.lexer {
                    let allowed = i64::from(self.config.unicode_line_ends && self.rng.chance(80));
                    self.both(105, &[allowed]);
                }
            }
            _ => {
                let length = self.length();
                self.both(19, &[length]);
            }
        }
    }
}

/// Fail with the first differing value and the values around it.
fn first_difference(actual: &[i64], expected: &[i64], context: &str) -> ! {
    let index = actual.iter().zip(expected).position(|(a, e)| a != e).unwrap_or(actual.len().min(expected.len()));
    let from = index.saturating_sub(8);
    panic!(
        "{context}: values differ at index {index} (lengths {} and {}): port {:?} original {:?}",
        actual.len(),
        expected.len(),
        &actual[from..(index + 8).min(actual.len())],
        &expected[from..(index + 8).min(expected.len())]
    );
}

#[test]
fn document_random_walks_match_original() {
    let mut steps = 0;
    let mut queries = 0;
    let configs = configs();
    for config in &configs {
        let mut walk = Walk::new(*config);
        steps += walk.run(STEPS);
        queries += walk.queries;
    }
    eprintln!("document: {} configurations, {steps} steps, {queries} compared operations", configs.len());
}

#[test]
fn document_edge_cases_match_original() {
    let mut queries = 0;
    for (code_page, options) in [(CP_UTF8, 0), (0, 0), (932, 0), (949, document_option::TEXT_LARGE), (936, 0), (CP_UTF8, document_option::STYLES_NONE)] {
        let mut walk = Walk::new(Config {
            seed: 99,
            code_page,
            options,
            behaviour: Some(CLEAR_READ_ONLY_ON_ATTEMPT | CHANGE_INSERTION),
            lexer: false,
            unicode_line_ends: false,
            change_history: true,
        });
        walk.setup();
        // Split and join CR LF and multibyte characters at every position.
        let text: &[u8] = match code_page {
            CP_UTF8 => "ab\r\ncd é😀\r\n€x\u{301}\r".as_bytes(),
            0 => b"ab\r\ncd \xE9\xC9\r\nx\r",
            _ => b"ab\r\n\x82\xA0\x95\x5C\r\n\x81\x40x\r\x82",
        };
        walk.with_text(1, &[0], text);
        let length = walk.length();
        for position in -1..=length + 1 {
            for op in [48, 50, 51, 52, 55, 56, 58, 59, 60, 61, 62, 68, 113, 118] {
                // Past the end, CharacterBefore in a DBCS document is zero bytes wide,
                // so the original's backward word movements never end.
                if position > length && (58..=62).contains(&op) {
                    continue;
                }
                walk.both(op, &[position, 1, 0]);
                walk.both(op, &[position, -1, 1]);
            }
            walk.both(49, &[position, 1, 1]);
            walk.both(49, &[position, -1, 1]);
            walk.both(49, &[position, 0, 0]);
            for offset in -4..=4 {
                walk.both(53, &[position, offset]);
                walk.both(54, &[position, offset]);
            }
        }
        for position in 0..=length {
            for insert in [&b"\n"[..], b"\r", b"q", &[0x80], &[0x82], &[0xE2], &[0xA8], b"#", b"#\r"] {
                let inserted = walk.with_text(1, &[position], insert).ret;
                walk.both(0, &[]);
                if inserted > 0 {
                    walk.both(3, &[]);
                    walk.both(0, &[]);
                }
            }
        }
        for position in 0..length {
            for count in 1..=(length - position).min(4) {
                if walk.both(2, &[position, count]).ret != 0 {
                    walk.both(0, &[]);
                    walk.both(3, &[]);
                    walk.both(0, &[]);
                    walk.both(4, &[]);
                    walk.both(3, &[]);
                }
            }
        }
        for flags in [0, find_option::MATCH_CASE, find_option::WHOLE_WORD, find_option::WORD_START, find_option::REG_EXP] {
            for needle in [&b"c"[..], b"CD", b"\r\n", b"x", b"\xE9", b"\xC9", b"\x82\xA0", b"\x5C", "é".as_bytes(), "É".as_bytes(), b"^", b"$", b"."] {
                walk.with_text(79, &[0, length, i64::from(flags)], needle);
                walk.with_text(79, &[length, 0, i64::from(flags)], needle);
            }
        }
        for mode in 0..3 {
            walk.both(81, &[mode]);
            walk.both(0, &[]);
        }
        walk.both(9, &[1]);
        walk.with_text(1, &[0], b"read only");
        walk.both(0, &[]);
        queries += walk.queries;
    }
    eprintln!("document edge cases: {queries} compared operations");
}

#[test]
fn rust_lexer_styles_both_documents_alike() {
    let source = b"#include <x>\n#if A\nint f(int a) {\n\t// note\n\tif (a) {\n\t\treturn 1; /* x\n y */\n\t}\n\treturn \"s\";\n}\n#endif\n";
    let mut queries = 0;
    for (code_page, options) in [(CP_UTF8, 0), (0, document_option::TEXT_LARGE), (932, 0)] {
        let mut walk = Walk::new(Config {
            seed: 5,
            code_page,
            options,
            behaviour: Some(0),
            lexer: true,
            unicode_line_ends: false,
            change_history: false,
        });
        walk.setup();
        walk.with_text(1, &[0], source);
        let length = walk.length();
        walk.both(19, &[length]);
        walk.both(0, &[]);
        let styled = (0..length as Position).filter(|&pos| walk.doc().style_at(pos) != 0).count();
        assert!(styled > length as usize / 4, "the lexer styled {styled} of {length} bytes");
        let headers = (0..walk.lines()).filter(|&line| walk.doc().get_level(line as Line) & 0x2000 != 0).count();
        assert!(headers >= 3, "the lexer found {headers} fold headers");
        // Edit, restyle from the edit and compare again.
        for step in 0..60 {
            walk.step = step;
            let position = walk.position();
            let text = walk.random_text(3);
            walk.with_text(1, &[position], &text);
            let length = walk.length();
            walk.both(19, &[length]);
            walk.both(0, &[]);
            let line = walk.line();
            walk.both(24, &[line, -1]);
        }
        queries += walk.queries;
    }
    eprintln!("lexer: {queries} compared operations");
}
