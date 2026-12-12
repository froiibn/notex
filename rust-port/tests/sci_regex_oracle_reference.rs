//! Differential tests of `RustRegexSearch`, the product's regular expressions on the Rust
//! Document, against the original Document.cxx (`tests/native_sci_regex_oracle.cxx`) with
//! - the product's C++ bridge. Both sides end in the same Rust matcher, so this compares
//!   the connection: document access, flags, continuation across edits, watchers and the
//!   lifetime of documents and engines, captures, error text and exceptions;
//! - the original Boost engine, which shares nothing with the Rust side and so covers the
//!   matcher too. It is undefined after some sequences (substituting without a match or
//!   after its document changed), which are left out there.
//!
//! Seeded random steps run on both sides: searches in either direction with generated
//! expressions, find next, replacing what was found, other edits, undo, code page changes,
//! and documents and engines that come and go while captures point into them.

use std::ffi::{c_char, c_void, CStr, CString};

use crate::sci::document::regex::exception_message;
use crate::sci::document::{document_option, find_option, Document, DocumentError, RegexSearchBase, RustRegexSearch};
use crate::sci::Position;

unsafe extern "C" {
    fn notex_sci_regex_doc_new(code_page: i32, kind: i32) -> *mut c_void;
    fn notex_sci_regex_doc_free(host: *mut c_void);
    fn notex_sci_regex_doc_edit(host: *mut c_void, op: i32, a: isize, b: isize, text: *const u8);
    fn notex_sci_regex_doc_text(host: *mut c_void, buffer: *mut u8, capacity: isize) -> isize;
    fn notex_sci_regex_engine_new(kind: i32) -> *mut c_void;
    fn notex_sci_regex_engine_free(engine: *mut c_void);
    fn notex_sci_regex_find(engine: *mut c_void, host: *mut c_void, from: isize, to: isize, pattern: *const c_char, flags: i32, length: *mut isize, status: *mut i32) -> isize;
    fn notex_sci_regex_substitute(engine: *mut c_void, host: *mut c_void, text: *const c_char, length: *mut isize, status: *mut i32) -> *const c_char;
    fn notex_sci_regex_error(kind: i32) -> *const c_char;
}

const BRIDGE: i32 = 0;
const BOOST: i32 = 1;

const SKIP_CRLF_AS_ONE: i32 = 0x0800_0000;
const DOT_MATCHES_NEWLINE: i32 = 0x1000_0000;
const EMPTY_NOT_AFTER_MATCH: i32 = 0x2000_0000;
const EMPTY_ALL: i32 = 0x4000_0000;
const EMPTY_ALLOW_AT_START: i32 = i32::MIN;

/// Deterministic generator (SplitMix64) so failures reproduce from the seed.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x4C1D_9A07_33E5_B86F)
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

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<'a>(&mut self, items: &[&'a [u8]]) -> &'a [u8] {
        items[self.below(items.len())]
    }
}

/// Characters of each code page, few so that generated expressions match often. 949 and
/// 936 share bytes with neighbouring characters; 932 "ソ" ends in a backslash.
fn alphabet(code_page: i32) -> &'static [&'static [u8]] {
    const ASCII: [&[u8]; 8] = [b"a", b"b", b"B", b"1", b" ", b"_", b"\r\n", b"\n"];
    const UTF8: [&[u8]; 14] = [
        ASCII[0], ASCII[1], ASCII[2], ASCII[3], ASCII[4], ASCII[5], ASCII[6], ASCII[7],
        "한".as_bytes(), "é".as_bytes(), "É".as_bytes(), "😀".as_bytes(), "ß".as_bytes(), "e\u{301}".as_bytes(),
    ];
    const KOREAN: [&[u8]; 12] = [
        ASCII[0], ASCII[1], ASCII[2], ASCII[3], ASCII[4], ASCII[5], ASCII[6], ASCII[7],
        b"\xB0\xA1", b"\xA1\xB0", b"\xC7\xD1", b"\xB1\xDB",
    ];
    const JAPANESE: [&[u8]; 12] = [
        ASCII[0], ASCII[1], ASCII[2], ASCII[3], ASCII[4], ASCII[5], ASCII[6], ASCII[7],
        b"\x82\xA0", b"\x83\x5C", b"\xB1", b"\x88\x9F",
    ];
    const LATIN: [&[u8]; 11] = [
        ASCII[0], ASCII[1], ASCII[2], ASCII[3], ASCII[4], ASCII[5], ASCII[6], ASCII[7],
        b"\xE9", b"\xC9", b"\xDF",
    ];
    match code_page {
        65001 => &UTF8,
        949 | 936 => &KOREAN,
        932 => &JAPANESE,
        _ => &LATIN,
    }
}

/// Generates expressions in the syntax of Boost's Perl flavour.
struct Patterns<'a> {
    rng: &'a mut Rng,
    code_page: i32,
    groups: usize,
    /// The groups that backreferences may use, and whether one of them is named "n".
    referable: Vec<usize>,
    named: bool,
    named_referable: bool,
    /// How many lookaheads are open.
    lookahead: usize,
    /// Leaves out what the ANSI traits of Boost read from uninitialized memory for bytes
    /// above 0x7F: classes, word boundaries and case folding.
    plain: bool,
    /// Leaves out where the Rust matcher is known to differ from Boost, so that what both
    /// support is compared strictly. Differences this test found:
    /// - a repeat of an assertion or of a group that only asserts, "(?:\A)+" or
    ///   "(*FAIL)?", "(*SKIP)" before a literal, and "(?#){": one side reports an error;
    /// - captures set in a lookahead and used after it failed, or used inside their own
    ///   group, `\K` inside a group, and "$^N" when no group took part;
    /// - characters above U+FFFF next to a lookbehind or in a repeated group;
    /// - an empty alternative with another after it that starts with a lookbehind;
    /// - a group repeated at least twice of which one turn is empty;
    /// - "\p{L}" without regard to case;
    /// - "$`" and "$'" after a backward search, where they tell how far the last, failed
    ///   attempt came.
    boost: bool,
    /// For Boost: whether lookbehind is generated instead of characters above U+FFFF.
    lookbehind: bool,
    out: Vec<u8>,
}

/// How deep groups nest.
const DEPTH: usize = 2;

/// Whether the expression contains an assertion.
fn zero_width(expression: &[u8]) -> bool {
    [&b"^"[..], b"$", b"\\A", b"\\z", b"\\Z", b"\\G", b"\\K", b"\\b", b"\\B", b"\\<", b"\\>", b"(?=", b"(?!", b"(?<=", b"(?<!", b"|)"]
        .iter()
        .any(|assertion| expression.windows(assertion.len()).any(|part| part == *assertion))
}

impl Patterns<'_> {
    fn push(&mut self, text: &[u8]) {
        self.out.extend_from_slice(text);
    }

    fn literal(&mut self) {
        let alphabet = alphabet(self.code_page);
        let text = match self.rng.pick(alphabet) {
            [0xF0, ..] if self.boost && self.lookbehind => b"a",
            b"\r\n" => &b"\\r\\n"[..],
            b"\n" => b"\\n",
            text => text,
        };
        // A trail byte that is a backslash is not special to the engine's parser, which
        // reads bytes, so it has to be doubled to mean itself.
        for &byte in text {
            self.out.push(byte);
            if byte == b'\\' && text[0] >= 0x80 {
                self.out.push(byte);
            }
        }
    }

    fn atom(&mut self, depth: usize) {
        match self.rng.below(if depth == 0 { 13 } else { 24 }) {
            0..=5 => self.literal(),
            6 | 7 => self.push(b"."),
            8 => {
                self.push(b"[");
                if self.rng.chance(30) {
                    self.push(b"^");
                }
                for _ in 0..=self.rng.below(3) {
                    match self.rng.below(if self.plain { 2 } else { 4 }) {
                        0 | 1 => {
                            let item = self.rng.pick(&[b"a", b"b", b"1", b"a-c", b"_", b" ", b"\\n", b"A-Z"]);
                            self.push(item);
                        }
                        2 => self.push(b"[:alpha:]"),
                        _ => self.push(b"\\d"),
                    }
                }
                self.push(b"]");
            }
            9 if !self.plain => {
                let item = self.rng.pick(&[b"\\w", b"\\W", b"\\s", b"\\S", b"\\d", b"\\D", b"\\R", b"\\h"]);
                self.push(item);
            }
            10 if !self.plain => {
                let item = self.rng.pick(&[b"\\b", b"\\B", b"\\<", b"\\>"]);
                self.push(item);
            }
            9..=11 => {
                let item = self.rng.pick(&[b"^", b"$", b"\\A", b"\\z", b"\\Z", b"\\G"]);
                self.push(item);
            }
            12 | 13 if !self.referable.is_empty() => {
                let group = self.referable[self.rng.below(self.referable.len())];
                if self.named_referable && self.rng.chance(40) {
                    let item = self.rng.pick(&[b"\\k<n>", b"\\g{n}", b"(?P=n)"]);
                    self.push(item);
                } else {
                    self.push(format!("\\{group}").as_bytes());
                }
            }
            12..=16 if self.boost && self.lookahead > 0 => self.group(b"(?:", depth),
            12..=16 => {
                self.groups += 1;
                let group = self.groups;
                let named = !self.named && self.rng.chance(25);
                self.named |= named;
                if !self.boost {
                    self.referable.push(group);
                    self.named_referable |= named;
                }
                self.group(if named { b"(?<n>" } else { b"(" }, depth);
                if self.boost {
                    self.referable.push(group);
                    self.named_referable |= named;
                }
            }
            17 => self.group(b"(?:", depth),
            18 | 19 => {
                let item = self.rng.pick(&[b"(?=", b"(?!"]);
                self.lookahead += 1;
                self.group(item, depth);
                self.lookahead -= 1;
            }
            20 if self.boost && !self.lookbehind => self.literal(),
            20 => {
                // Lookbehind needs a fixed width.
                let item = self.rng.pick(&[b"(?<=", b"(?<!"]);
                self.push(item);
                self.literal();
                self.push(b")");
            }
            21 => self.group(b"(?>", depth),
            22 if !self.boost || depth == DEPTH => self.push(b"\\K"),
            22 => self.literal(),
            _ if self.plain => self.literal(),
            _ => {
                let item = self.rng.pick(&[b"(?i:", b"(?-i:", b"(?s:", b"(?-s:"]);
                self.group(item, depth);
            }
        }
    }

    fn group(&mut self, open: &[u8], depth: usize) {
        self.push(open);
        self.alternatives(depth - usize::from(depth > 0));
        self.push(b")");
    }

    fn unrepeatable(&self, start: usize) -> bool {
        let atom = &self.out[start..];
        zero_width(atom) || (self.code_page == 65001 && !self.lookbehind && atom[0] == b'(')
    }

    fn sequence(&mut self, depth: usize) {
        for _ in 0..=self.rng.below(3) {
            let start = self.out.len();
            self.atom(depth);
            // The quantifiers after an assertion and after another quantifier are errors or
            // not depending on the atom; some of them are wanted.
            if self.out.len() > start && self.rng.chance(35) && !(self.boost && self.unrepeatable(start)) {
                let item = self.rng.pick(&[b"*", b"+", b"?", b"{2}", b"{1,2}", b"{0,3}", b"{1,}"]);
                let group = self.out[start] == b'(';
                self.push(if self.boost && group && item == b"{2}" { b"{1,2}" } else { item });
                match self.rng.below(5) {
                    0 | 1 => self.push(b"?"),
                    2 => self.push(b"+"),
                    _ => {}
                }
            }
        }
    }

    fn alternatives(&mut self, depth: usize) {
        self.sequence(depth);
        while self.rng.chance(25) {
            self.push(b"|");
            if self.rng.chance(90) || (self.boost && self.lookbehind) {
                self.sequence(depth);
            }
        }
    }
}

const FRAGMENTS: &[&[u8]] = &[
    b"(", b")", b"[", b"]", b"{", b"}", b"*", b"+", b"?", b"|", b"\\", b"^", b"$", b".", b"a", b"b", b"1", b"-", b",", b":", b"(?", b"(?<", b"(?<n>", b"\\1", b"\\9", b"\\g{", b"\\k<n>", b"\\x", b"\\x{41}", b"\\Q", b"\\E", b"(?#",
    b"(?R)", b"(?1)", b"(*FAIL)", b"(*SKIP)", b"[[:", b":]]", b"\\p{L}", b"\xC3", b"\xB0",
];

const REPLACEMENTS: &[&[u8]] = &[
    b"$0", b"$&", b"$1", b"${1}", b"$2", b"$3", b"$9", b"\\0", b"\\1", b"\\2", b"$+{n}", b"${n}", b"$+", b"$^N", b"$`", b"$'", b"$$", b"\\$", b"\\U", b"\\L", b"\\u", b"\\l", b"\\E", b"(?1yes:no)", b"(?2$2:-)", b"(?{n}N:M)", b"(?1a", b"(", b")", b"\\n",
    b"\\t", b"\\x41", b"\\x{e9}", b"lit", b"Ab ", b"\\", b"$", b"${", b"\\c", b"?", b":", b"\0x", b"\xC3",
];

/// The same document in C++ and in Rust.
struct Pair {
    host: *mut c_void,
    doc: Box<Document>,
    searched: bool,
}

impl Pair {
    fn new(code_page: i32, kind: i32) -> Self {
        let mut doc = Document::new(document_option::DEFAULT);
        doc.set_dbcs_code_page(code_page);
        Self { host: unsafe { notex_sci_regex_doc_new(code_page, kind) }, doc, searched: false }
    }

    fn edit(&mut self, op: i32, a: Position, b: Position, text: &[u8]) {
        unsafe { notex_sci_regex_doc_edit(self.host, op, a, b, text.as_ptr()) };
        let doc = &mut self.doc;
        match op {
            0 => {
                doc.insert_string(a, text).unwrap();
            }
            1 => {
                doc.delete_chars(a, b);
            }
            2 => {
                doc.undo().unwrap();
            }
            3 => {
                doc.redo();
            }
            4 => {
                doc.set_dbcs_code_page(a as i32);
            }
            5 => doc.begin_undo_action(false),
            _ => doc.end_undo_action(),
        }
    }

    fn insert(&mut self, at: Position, text: &[u8]) {
        self.edit(0, at, text.len() as Position, text);
    }

    fn text(&self) -> Vec<u8> {
        (0..self.doc.length()).map(|at| self.doc.char_at(at)).collect()
    }

    fn check_text(&self) {
        let text = self.text();
        let mut original = vec![0; text.len()];
        let length = unsafe { notex_sci_regex_doc_text(self.host, original.as_mut_ptr(), original.len() as isize) };
        assert_eq!((length as usize, original), (text.len(), text));
    }
}

impl Drop for Pair {
    fn drop(&mut self) {
        unsafe { notex_sci_regex_doc_free(self.host) };
    }
}

/// The same engine used directly, on any document.
struct Engines {
    original: *mut c_void,
    port: RustRegexSearch,
}

impl Engines {
    fn new(kind: i32) -> Self {
        Self { original: unsafe { notex_sci_regex_engine_new(kind) }, port: RustRegexSearch::new() }
    }
}

impl Drop for Engines {
    fn drop(&mut self) {
        unsafe { notex_sci_regex_engine_free(self.original) };
    }
}

#[derive(Debug, Default)]
struct Counts {
    steps: usize,
    found: usize,
    missed: usize,
    invalid: usize,
    complex: usize,
    substituted: usize,
    refused: usize,
    edits: usize,
    deleted: usize,
}

/// What a user of the last match knows: to search on, or to replace it.
#[derive(Clone)]
struct Last {
    document: usize,
    position: Position,
    length: Position,
    pattern: Vec<u8>,
    flags: i32,
    backward: bool,
}

struct Run {
    kind: i32,
    seed: u64,
    rng: Rng,
    code_pages: &'static [i32],
    documents: Vec<Pair>,
    engines: Vec<Engines>,
    last: Option<Last>,
    /// For Boost, which cannot substitute otherwise: the document and engine of a match
    /// whose captures are still good.
    fresh: Option<(usize, Option<usize>)>,
    counts: Counts,
}

impl Run {
    fn new(kind: i32, seed: u64, code_pages: &'static [i32]) -> Self {
        let mut run = Self {
            kind,
            seed,
            rng: Rng::new(seed),
            code_pages,
            documents: Vec::new(),
            engines: vec![Engines::new(kind), Engines::new(kind)],
            last: None,
            fresh: None,
            counts: Counts::default(),
        };
        for _ in 0..3 {
            let pair = run.document();
            run.documents.push(pair);
        }
        run
    }

    fn document(&mut self) -> Pair {
        let code_page = self.code_pages[self.rng.below(self.code_pages.len())];
        let mut pair = Pair::new(code_page, self.kind);
        let text = self.sample(code_page, 24);
        pair.insert(0, &text);
        pair
    }

    fn sample(&mut self, code_page: i32, characters: usize) -> Vec<u8> {
        let mut text = Vec::new();
        for _ in 0..self.rng.below(characters + 1) {
            let character = self.rng.pick(alphabet(code_page));
            if self.kind == BOOST && code_page != 65001 && character[0] >= 0x80 && self.seed.is_multiple_of(2) {
                continue;
            }
            if self.kind == BOOST && character[0] == 0xF0 && self.lookbehind() {
                continue;
            }
            text.extend_from_slice(character);
        }
        text
    }

    /// Whether Boost's ANSI traits may meet bytes above 0x7F: for even seeds the 8-bit
    /// documents have none and every construct is generated, for odd seeds it is the
    /// other way round.
    fn plain(&self, code_page: i32) -> bool {
        self.kind == BOOST && code_page != 65001 && !self.seed.is_multiple_of(2)
    }

    fn lookbehind(&self) -> bool {
        self.seed.is_multiple_of(2)
    }

    fn pattern(&mut self, code_page: i32) -> Vec<u8> {
        if self.rng.chance(if self.plain(code_page) { 0 } else { 20 }) {
            let mut out = Vec::new();
            for _ in 0..=self.rng.below(6) {
                let fragment = self.rng.pick(FRAGMENTS);
                if self.kind == BRIDGE || !(fragment.starts_with(b"(*") || fragment == b"(?#" || fragment == b"\\p{L}") {
                    out.extend_from_slice(fragment);
                }
            }
            return out;
        }
        let plain = self.plain(code_page);
        let lookbehind = self.lookbehind();
        let mut patterns = Patterns {
            rng: &mut self.rng,
            code_page,
            groups: 0,
            referable: Vec::new(),
            named: false,
            named_referable: false,
            lookahead: 0,
            plain,
            boost: self.kind == BOOST,
            lookbehind,
            out: Vec::new(),
        };
        patterns.alternatives(DEPTH);
        patterns.out
    }

    /// A position in the document; now and then inside a character or just outside.
    fn position(&mut self, document: usize) -> Position {
        let doc = &self.documents[document].doc;
        let length = doc.length();
        let at = self.rng.below(length as usize + 1) as Position;
        if self.kind == BRIDGE {
            return match self.rng.below(40) {
                0 => at - length - 1,
                1 => at + length,
                _ => at,
            };
        }
        doc.move_position_outside_char(at, 1, false)
    }

    fn context(&self, what: &str, pattern: &[u8], document: usize, engine: Option<usize>) -> String {
        let pair = &self.documents[document];
        format!(
            "{what} of seed {} step {}: {:?} in document {document} ({}) {:?} with engine {engine:?}",
            self.seed,
            self.counts.steps,
            pattern.escape_ascii().to_string(),
            pair.doc.code_page(),
            pair.text().escape_ascii().to_string(),
        )
    }

    #[allow(clippy::too_many_arguments, reason = "the arguments of FindText")]
    fn find_with(&mut self, engine: Option<usize>, document: usize, from: Position, to: Position, pattern: &[u8], flags: i32) {
        let flags = flags | find_option::REG_EXP;
        // The matcher, on both sides of the bridge comparison, aborts the process when it
        // backtracks over a repeat in malformed UTF-8 (".*z" in "a\xA9").
        let pair = &self.documents[document];
        if pair.doc.code_page() == 65001 && pattern.iter().any(|ch| b"*+?{".contains(ch)) && std::str::from_utf8(&pair.text()).is_err() {
            return;
        }
        let c_pattern = CString::new(pattern.iter().copied().take_while(|&ch| ch != 0).collect::<Vec<_>>()).unwrap();
        let what = format!("find {from}..{to} flags {flags:#x}");
        let context = self.context(&what, pattern, document, engine);
        let pair = &mut self.documents[document];
        // The length of the expression goes in through a document; a sentinel otherwise.
        let start_length = if engine.is_some() { 197 } else { c_pattern.as_bytes().len() as Position };

        let mut length = start_length;
        let mut status = 0;
        let original = match engine {
            Some(engine) => self.engines[engine].original,
            None => std::ptr::null_mut(),
        };
        let expected = unsafe { notex_sci_regex_find(original, pair.host, from, to, c_pattern.as_ptr(), flags, &mut length, &mut status) };

        let mut port_length = start_length;
        let found = match engine {
            Some(engine) => {
                let sensitive = flags & find_option::MATCH_CASE != 0;
                self.engines[engine].port.find_text(&pair.doc, from, to, pattern, sensitive, false, false, flags, &mut port_length)
            }
            None => {
                if !pair.searched && start_length > 0 {
                    pair.searched = true;
                    pair.doc.set_regex_search(Some(Box::new(RustRegexSearch::new())));
                }
                pair.doc.find_text(from, to, pattern, flags, &mut port_length)
            }
        };
        // Too complex: -3 from the controller, -2 ("exceeded predefined bounds") from Boost.
        let found = found.map(|found| if self.kind == BOOST && found == -3 { -2 } else { found });
        assert_eq!((found, port_length, 0), (Ok(expected), length, status), "{context}");
        self.check_error(&context);

        match expected {
            0.. => self.counts.found += 1,
            -1 => self.counts.missed += 1,
            -2 => self.counts.invalid += 1,
            _ => self.counts.complex += 1,
        }
        self.fresh = None;
        if expected >= 0 && start_length > 0 {
            self.fresh = Some((document, engine));
            self.last = Some(Last { document, position: expected, length, pattern: pattern.to_vec(), flags, backward: from > to });
        }
    }

    fn check_error(&self, context: &str) {
        let original = unsafe { CStr::from_ptr(notex_sci_regex_error(self.kind)) }.to_bytes();
        if self.kind == BRIDGE {
            assert_eq!(exception_message(), original, "message after {context}");
        } else {
            // Boost has its own wording.
            assert_eq!(exception_message().is_empty(), original.is_empty(), "message after {context}");
        }
    }

    fn engine(&mut self) -> Option<usize> {
        if self.rng.chance(65) { None } else { Some(self.rng.below(self.engines.len())) }
    }

    fn find(&mut self) {
        let document = self.rng.below(self.documents.len());
        let engine = self.engine();
        let code_page = self.documents[document].doc.code_page();
        let length = self.documents[document].doc.length();
        if let Some(last) = self.last.clone()
            && self.rng.chance(45)
        {
            // Find next, as a caller does: on from the last match, or with it selected.
            let document = last.document;
            let length = self.documents[document].doc.length();
            let backward = if self.rng.chance(85) { last.backward } else { !last.backward };
            let from = if backward { last.position } else { last.position + last.length };
            let engine = if self.rng.chance(85) { self.fresh.map_or(engine, |(_, engine)| engine) } else { engine };
            if from <= length {
                self.find_with(engine, document, from, if backward { 0 } else { length }, &last.pattern, last.flags);
            }
            return;
        }
        let mut flags = [0, EMPTY_NOT_AFTER_MATCH, EMPTY_ALL, EMPTY_ALLOW_AT_START | EMPTY_ALL, EMPTY_ALLOW_AT_START][self.rng.below(5)];
        for (flag, percent) in [(DOT_MATCHES_NEWLINE, 30), (SKIP_CRLF_AS_ONE, 30), (find_option::WHOLE_WORD, 5)] {
            if self.rng.chance(percent) {
                flags |= flag;
            }
        }
        if self.plain(code_page) || self.rng.chance(60) {
            flags |= find_option::MATCH_CASE;
        }
        let pattern = self.pattern(code_page);
        let (from, to) = match self.rng.below(4) {
            0 | 1 => (0, length),
            2 => (length, 0),
            _ => (self.position(document), self.position(document)),
        };
        self.find_with(engine, document, from, to, &pattern, flags);
    }

    fn substitute(&mut self) {
        let (document, engine) = if self.kind == BOOST || self.rng.chance(70) {
            match self.fresh {
                Some(fresh) => fresh,
                None => return,
            }
        } else {
            (self.rng.below(self.documents.len()), self.engine())
        };
        let mut text = Vec::new();
        for _ in 0..self.rng.below(5) {
            let piece = self.rng.pick(REPLACEMENTS);
            let backward = self.last.as_ref().is_some_and(|last| last.backward);
            if self.kind == BRIDGE || !(piece == b"$^N" || backward && (piece == b"$`" || piece == b"$'")) {
                text.extend_from_slice(piece);
            }
        }
        let c_text = CString::new(text.iter().copied().take_while(|&ch| ch != 0).collect::<Vec<_>>()).unwrap();
        let context = self.context("substitution", &text, document, engine);
        // The search that set the captures, when it is known.
        let context = match &self.last {
            Some(last) => {
                let pattern = last.pattern.escape_ascii();
                format!("{context} after {pattern} flags {:#x} found {}+{} in document {}", last.flags, last.position, last.length, last.document)
            }
            None => context,
        };
        let pair = &mut self.documents[document];

        let mut length = 197;
        let mut status = 0;
        let original = match engine {
            Some(engine) => self.engines[engine].original,
            None => std::ptr::null_mut(),
        };
        let expected = unsafe {
            let substituted = notex_sci_regex_substitute(original, pair.host, c_text.as_ptr(), &mut length, &mut status);
            (!substituted.is_null()).then(|| std::slice::from_raw_parts(substituted.cast::<u8>(), length as usize).to_vec())
        };

        let mut port_length = 197;
        let substituted = match engine {
            Some(engine) => self.engines[engine].port.substitute_by_position(&pair.doc, &text, &mut port_length).map(|text| Some(text.to_vec())),
            None => pair.doc.substitute_by_position(&text, &mut port_length),
        };
        let port_status = i32::from(matches!(substituted, Err(DocumentError::Runtime(_)))) * 2;
        assert_eq!(port_status, status, "{context}");
        assert_eq!((substituted.unwrap_or(None).map(|text| text.escape_ascii().to_string()), port_length), (expected.map(|text| text.escape_ascii().to_string()), length), "{context}");
        self.check_error(&context);
        if status == 0 { self.counts.substituted += 1 } else { self.counts.refused += 1 }
    }

    fn edit(&mut self) {
        self.counts.edits += 1;
        if let Some(last) = self.last.clone()
            && self.rng.chance(50)
        {
            // Replace what was found, perhaps as one undo step, and go on behind it.
            let grouped = self.rng.chance(50);
            let code_page = self.documents[last.document].doc.code_page();
            let text = self.sample(code_page, 3);
            let pair = &mut self.documents[last.document];
            if last.position + last.length > pair.doc.length() {
                return;
            }
            if grouped {
                pair.edit(5, 0, 0, b"");
            }
            if last.length > 0 {
                pair.edit(1, last.position, last.length, b"");
            }
            if !text.is_empty() {
                pair.insert(last.position, &text);
            }
            if grouped {
                pair.edit(6, 0, 0, b"");
            }
            self.last = Some(Last { length: text.len() as Position, ..last });
        } else {
            let document = self.rng.below(self.documents.len());
            let at = self.position(document).clamp(0, self.documents[document].doc.length());
            let code_page = self.documents[document].doc.code_page();
            match self.rng.below(6) {
                0 | 1 if self.documents[document].doc.length() < 80 => {
                    let text = self.sample(code_page, 6);
                    if !text.is_empty() {
                        self.documents[document].insert(at, &text);
                    }
                }
                2 | 3 => {
                    let end = self.position(document).clamp(0, self.documents[document].doc.length());
                    if end != at {
                        self.documents[document].edit(1, at.min(end), (at - end).abs(), b"");
                    }
                }
                4 if self.documents[document].doc.can_undo() => self.documents[document].edit(2, 0, 0, b""),
                5 if self.documents[document].doc.can_redo() => self.documents[document].edit(3, 0, 0, b""),
                _ => {}
            }
        }
        self.fresh = self.fresh.filter(|_| self.kind == BRIDGE);
        for pair in &self.documents {
            pair.check_text();
        }
    }

    /// Documents and engines go while the others still refer to them.
    fn replace_owner(&mut self) {
        self.last = None;
        self.fresh = None;
        match self.rng.below(4) {
            0 => {
                let engine = self.rng.below(self.engines.len());
                self.engines[engine] = Engines::new(self.kind);
            }
            1 if self.kind == BRIDGE => {
                // The text stays and is read in another way. Not for Boost, where the
                // text might no longer be valid in the encoding.
                let document = self.rng.below(self.documents.len());
                let code_page = self.code_pages[self.rng.below(self.code_pages.len())];
                self.documents[document].edit(4, code_page as Position, 0, b"");
            }
            _ => {
                let document = self.rng.below(self.documents.len());
                let pair = self.document();
                // The old one is dropped after the new one exists, or before it.
                if self.rng.chance(50) {
                    self.documents[document] = pair;
                } else {
                    self.documents.remove(document);
                    self.documents.push(pair);
                }
                self.counts.deleted += 1;
            }
        }
    }

    fn step(&mut self) {
        self.counts.steps += 1;
        match self.rng.below(100) {
            0..=54 => self.find(),
            55..=77 => self.substitute(),
            78..=94 => self.edit(),
            _ => self.replace_owner(),
        }
    }
}

fn run(kind: i32, seeds: std::ops::Range<u64>, steps: usize, code_pages: &'static [i32]) -> Counts {
    let mut total = Counts::default();
    for seed in seeds {
        let mut run = Run::new(kind, seed, code_pages);
        for _ in 0..steps {
            run.step();
        }
        let counts = &run.counts;
        for (sum, count) in [
            (&mut total.steps, counts.steps),
            (&mut total.found, counts.found),
            (&mut total.missed, counts.missed),
            (&mut total.invalid, counts.invalid),
            (&mut total.complex, counts.complex),
            (&mut total.substituted, counts.substituted),
            (&mut total.refused, counts.refused),
            (&mut total.edits, counts.edits),
            (&mut total.deleted, counts.deleted),
        ] {
            *sum += count;
        }
    }
    total
}

#[test]
fn sci_regex_matches_the_bridge() {
    // Each code page on its own, then all in one run so that an engine holds 8-bit and
    // UTF-8 captures at once.
    let mut steps = 0;
    for (index, code_pages) in [&[65001][..], &[0], &[949], &[932], &[936], &[65001, 0, 949, 932, 936]].into_iter().enumerate() {
        let seeds = if code_pages.len() > 1 { 16 } else { 8 };
        let base = index as u64 * 100;
        let counts = run(BRIDGE, base..base + seeds, 2500, code_pages);
        println!("bridge {code_pages:?}: {counts:?}");
        assert!(counts.found > 1000 && counts.missed > 500 && counts.invalid > 100 && counts.substituted > 1000 && counts.refused > 100 && counts.deleted > 100);
        steps += counts.steps;
    }
    println!("bridge steps: {steps}");
}

#[test]
fn sci_regex_matches_the_original_boost_engine() {
    let mut steps = 0;
    for (index, code_pages) in [&[65001][..], &[0], &[949], &[932], &[936]].into_iter().enumerate() {
        let base = 1000 + index as u64 * 100;
        let counts = run(BOOST, base..base + 12, 2500, code_pages);
        println!("boost {code_pages:?}: {counts:?}");
        assert!(counts.found > 1000 && counts.missed > 500 && counts.substituted > 1000 && counts.deleted > 100);
        steps += counts.steps;
    }
    println!("boost steps: {steps}");
}
