//! Rust-owned regex compilation, match state and replacement behind RegexSearchBase.
//! No Boost parser/matcher is used here. Documents are only read, through the callbacks
//! of the C++ bridge (the `extern "C"` functions) or through `RegexDocument`.
use crate::{
    boost_regex_engine::{self, Regex},
    native_regex_format as format, native_regex_policy as policy,
};
use std::{
    ffi::{CStr, CString, c_char, c_void},
    panic::{AssertUnwindSafe, catch_unwind},
    ptr,
};

type ReadByte = policy::ReadByte;
pub type CopyRange = unsafe extern "C" fn(*mut c_void, isize, *mut u8, usize);
#[path = "native_regex_document.rs"]
mod document_input;
use document_input::DocumentInput;
pub type DocumentQuery = unsafe extern "C" fn(*mut c_void, u32, isize) -> isize;
unsafe extern "C" {
    fn notex_scintilla_utf16_length(text: *const u8, length: usize) -> usize;
    fn notex_scintilla_utf16_from_utf8(
        text: *const u8,
        length: usize,
        dest: *mut u16,
        capacity: usize,
    ) -> usize;
    fn notex_scintilla_utf8_length(text: *const u16, length: usize) -> usize;
    fn notex_scintilla_utf8_from_utf16(
        text: *const u16,
        length: usize,
        dest: *mut u8,
        capacity: usize,
    );
    fn tolower(value: i32) -> i32;
    fn toupper(value: i32) -> i32;
    fn towlower(value: u16) -> u16;
    fn towupper(value: u16) -> u16;
}
#[derive(Clone, Copy, Default)]
struct Bookmark {
    byte: isize,
    index: i32,
    characters: [u16; 2],
    utf8_length: i32,
    utf16_length: i32,
    search_end: isize,
}
#[derive(Clone)]
struct Captures {
    spans: Vec<Option<(Bookmark, Bookmark)>>,
    raw_whole: Option<(Bookmark, Bookmark)>,
    prefix: (Bookmark, Bookmark),
    suffix: (Bookmark, Bookmark),
    last_closed: usize,
    ready: bool,
    document: usize,
}
impl Captures {
    fn from_match(
        model: &DocumentInput<'_>,
        matched: boost_regex_engine::Match,
        from: usize,
        document: usize,
    ) -> Self {
        let spans: Vec<_> = matched
            .spans
            .into_iter()
            .map(|span| span.map(|(a, b)| (model.bookmark(a), model.bookmark(b))))
            .collect();
        let whole = spans[0].unwrap();
        Self {
            spans,
            raw_whole: None,
            prefix: (model.bookmark(from), whole.0),
            suffix: (whole.1, model.bookmark(model.end())),
            last_closed: matched.last_closed,
            ready: true,
            document,
        }
    }
}
#[derive(Default)]
struct Cache {
    pattern: Vec<u8>,
    case: bool,
    dot: bool,
    regex: Option<Regex>,
    captures: Option<Captures>,
}
pub struct Controller {
    caches: [Cache; 2],
    continuation: policy::Continuation,
    document: usize,
    direction: i32,
    error: CString,
    output: Vec<u8>,
}
impl Default for Controller {
    fn default() -> Self {
        Self {
            caches: std::array::from_fn(|_| Cache::default()),
            continuation: policy::Continuation {
                position: -1,
                end: -1,
                continuation_end: -1,
                modified: false,
            },
            document: 0,
            direction: 0,
            error: CString::new("").unwrap(),
            output: vec![0],
        }
    }
}
struct Document {
    context: *mut c_void,
    byte: ReadByte,
    query: DocumentQuery,
    copy: CopyRange,
}
impl Document {
    fn read(&self, pos: isize) -> u8 {
        unsafe { (self.byte)(self.context, pos) }
    }
    fn next(&self, pos: isize) -> isize {
        unsafe { (self.query)(self.context, 0, pos) }
    }
    fn outside(&self, pos: isize) -> isize {
        unsafe { (self.query)(self.context, 1, pos) }
    }
    fn length(&self) -> isize {
        unsafe { (self.query)(self.context, 2, 0) }
    }
    /// The callbacks for a Rust document. Only valid while `document` is borrowed.
    fn of<D: RegexDocument>(document: &D) -> Self {
        unsafe extern "C" fn byte<D: RegexDocument>(context: *mut c_void, position: isize) -> u8 {
            unsafe { &*context.cast_const().cast::<D>() }.byte_at(position)
        }
        unsafe extern "C" fn query<D: RegexDocument>(
            context: *mut c_void,
            operation: u32,
            position: isize,
        ) -> isize {
            let document = unsafe { &*context.cast_const().cast::<D>() };
            match operation {
                0 => document.next_position(position),
                1 => document.position_outside_char(position),
                2 => document.length(),
                3 => document.code_page() as isize,
                _ => 0,
            }
        }
        unsafe extern "C" fn copy<D: RegexDocument>(
            context: *mut c_void,
            position: isize,
            output: *mut u8,
            length: usize,
        ) {
            let document = unsafe { &*context.cast_const().cast::<D>() };
            document.copy_range(position, unsafe {
                std::slice::from_raw_parts_mut(output, length)
            });
        }
        Self {
            context: ptr::from_ref(document).cast_mut().cast(),
            byte: byte::<D>,
            query: query::<D>,
            copy: copy::<D>,
        }
    }
}
/// What the controller reads from a document written in Rust. Positions are bytes.
pub trait RegexDocument {
    /// 0 outside the document.
    fn byte_at(&self, position: isize) -> u8;
    /// The start of the character after the one at `position`.
    fn next_position(&self, position: isize) -> isize;
    /// `position`, moved forward when it is inside a character.
    fn position_outside_char(&self, position: isize) -> isize;
    fn length(&self) -> isize;
    fn code_page(&self) -> i32;
    fn copy_range(&self, position: isize, output: &mut [u8]);
}
/// The identity by which the controller remembers a document: its address.
pub fn document_id<D: RegexDocument>(document: &D) -> usize {
    ptr::from_ref(document).addr()
}
fn utf16(bytes: &[u8]) -> Vec<u16> {
    unsafe {
        let capacity = notex_scintilla_utf16_length(bytes.as_ptr(), bytes.len());
        let mut units = vec![0; capacity + 1];
        let written = notex_scintilla_utf16_from_utf8(
            bytes.as_ptr(),
            bytes.len(),
            units.as_mut_ptr(),
            units.len(),
        );
        units.truncate(written.min(capacity));
        units
    }
}
fn units(bytes: &[u8], wide: bool) -> Vec<u16> {
    if wide {
        utf16(bytes)
    } else {
        bytes.iter().map(|c| u16::from(*c)).collect()
    }
}
fn utf8(units: &[u16]) -> Vec<u8> {
    unsafe {
        let count = notex_scintilla_utf8_length(units.as_ptr(), units.len());
        let mut bytes = vec![0; count + 1];
        notex_scintilla_utf8_from_utf16(
            units.as_ptr(),
            units.len(),
            bytes.as_mut_ptr(),
            bytes.len(),
        );
        bytes
    }
}

struct Search<'a> {
    regex: &'a Regex,
    model: &'a DocumentInput<'a>,
    document: &'a Document,
    document_id: usize,
    captures: &'a mut Option<Captures>,
    error: Option<boost_regex_engine::Error>,
}
// A panic that reaches an `extern "C"` function ends the process and loses unsaved work, so
// the callbacks and entry points that run the engine turn it into a failed search.
unsafe extern "C" fn search_query(
    context: *mut c_void,
    operation: u32,
    first: isize,
    last: isize,
    out: *mut policy::MatchRange,
) -> i32 {
    let state = unsafe { &mut *context.cast::<Search<'_>>() };
    catch_unwind(AssertUnwindSafe(|| unsafe {
        run_search_query(state, operation, first, last, out)
    }))
    .unwrap_or_else(|_| {
        state.error = Some(boost_regex_engine::Error::Internal);
        -1
    })
}
unsafe fn run_search_query(
    state: &mut Search<'_>,
    operation: u32,
    first: isize,
    last: isize,
    out: *mut policy::MatchRange,
) -> i32 {
    match operation {
        0 => {
            let start = (first as usize) << 1;
            let end = (last as usize) << 1;
            match state.regex.inspect_input(state.model, start, end) {
                Ok(result) if result.found.is_some() => {
                    let found = result.found.unwrap();
                    let captures =
                        Captures::from_match(state.model, found, start, state.document_id);
                    let whole = captures.spans[0].unwrap();
                    unsafe {
                        *out = policy::MatchRange {
                            start: whole.0.byte,
                            end: whole.1.byte,
                        }
                    };
                    *state.captures = Some(captures);
                    1
                }
                Ok(result) => {
                    let ready = state
                        .captures
                        .as_ref()
                        .is_some_and(|captures| captures.ready);
                    let end = state.model.bookmark(state.model.end());
                    *state.captures = Some(Captures {
                        spans: result
                            .failed_spans
                            .into_iter()
                            .map(|s| {
                                s.map(|(a, b)| (state.model.bookmark(a), state.model.bookmark(b)))
                            })
                            .collect(),
                        raw_whole: Some((
                            state
                                .model
                                .bookmark(result.attempted.unwrap_or(state.model.end())),
                            end,
                        )),
                        prefix: (
                            state.model.bookmark(start),
                            state
                                .model
                                .bookmark(result.attempted.unwrap_or(state.model.end())),
                        ),
                        suffix: (end, end),
                        last_closed: result.last_closed,
                        ready,
                        document: state.document_id,
                    });
                    0
                }
                Err(error) => {
                    state.error = Some(error);
                    -1
                }
            }
        }
        1 => {
            unsafe { (*out).start = isize::from(state.document.read(first)) };
            1
        }
        2 => {
            unsafe { (*out).start = state.document.next(first) };
            1
        }
        3 => 1, // Original saves an unused best-match snapshot; active captures stay at the last engine call.
        _ => -1,
    }
}
impl Controller {
    fn fail(&mut self, error: boost_regex_engine::Error) -> isize {
        let status = if matches!(error, boost_regex_engine::Error::Syntax(_)) {
            -2
        } else {
            -3
        };
        self.error = CString::new(format!("{error:?}")).unwrap();
        status
    }
    #[expect(clippy::too_many_arguments, reason = "Native adapter keeps pointer ownership and call arguments explicit")]
    fn find(
        &mut self,
        document: Document,
        id: usize,
        start: isize,
        end: isize,
        pattern: &[u8],
        case: bool,
        flags: u32,
        length: *mut isize,
    ) -> isize {
        self.error = CString::new("").unwrap();
        let direction = policy::notex_regex_direction(start, end, self.direction);
        self.direction = direction;
        let (low, high) = if direction < 0 {
            (end, start)
        } else {
            (start, end)
        };
        let low = document.outside(low);
        let high = document.outside(high);
        if low < 0 || high < low || high > document.length() {
            return -1;
        }
        let wide = unsafe { (document.query)(document.context, 3, 0) } == 65001;
        let mode = usize::from(wide);
        let dot = flags & 0x10000000 != 0;
        let cache = &mut self.caches[mode];
        if cache.regex.is_none()
            || cache.pattern != pattern
            || cache.case != case
            || cache.dot != dot
        {
            let compiled = match Regex::new(&units(pattern, wide), wide, case, dot) {
                Ok(regex) => regex,
                Err(error) => return self.fail(error),
            };
            cache.regex = Some(compiled);
            cache.pattern = pattern.to_vec();
            cache.case = case;
            cache.dot = dot;
        }
        let continuation = policy::notex_regex_is_continuation(
            id == self.document,
            self.continuation.modified,
            start,
            self.continuation.position,
            self.continuation.continuation_end,
            direction,
        );
        let empty = policy::notex_regex_empty_policy(
            flags,
            continuation,
            self.continuation.position == self.continuation.end,
        );
        let model = DocumentInput::new(&document, high, wide);
        let mut search = Search {
            regex: cache.regex.as_ref().unwrap(),
            model: &model,
            document: &document,
            document_id: id,
            captures: &mut cache.captures,
            error: None,
        };
        let mut range = policy::MatchRange::default();
        let result = unsafe {
            policy::notex_regex_select(
                low,
                high,
                direction < 0,
                empty & 1 != 0,
                empty & 2 != 0,
                flags & 0x08000000 != 0,
                (&mut search as *mut Search<'_>).cast(),
                search_query,
                &mut range,
            )
        };
        if let Some(error) = search.error {
            return self.fail(error);
        }
        if result > 0 {
            self.document = id;
            self.continuation = policy::Continuation {
                position: range.start,
                end: range.end,
                continuation_end: range.end,
                modified: false,
            };
            if let Some(length) = unsafe { length.as_mut() } {
                *length = range.end - range.start;
            }
            range.start
        } else {
            self.continuation.position = -1;
            -1
        }
    }
    /// `find` in a Rust document: the position of the match, whose length goes to
    /// `length`, -1 when there is none, or -2 (bad expression) or -3 (too complex) with
    /// the reason in `error`.
    #[expect(clippy::too_many_arguments, reason = "The arguments of RegexSearchBase::FindText that a search uses")]
    pub fn find_in<D: RegexDocument>(
        &mut self,
        document: &D,
        start: isize,
        end: isize,
        pattern: &[u8],
        case: bool,
        flags: u32,
        length: &mut isize,
    ) -> isize {
        let id = document_id(document);
        self.find(Document::of(document), id, start, end, pattern, case, flags, length)
    }
    /// Why the last search or substitution failed; empty after one that did not.
    pub fn error(&self) -> &CStr {
        &self.error
    }
    /// The document that the last match (0), the 8-bit captures (1) or the UTF-8
    /// captures (2) refer to, 0 for none. Its owner reports the document's deletion and,
    /// for the last match, its modifications.
    pub fn document(&self, mode: u32) -> usize {
        if mode == 0 {
            self.document
        } else {
            self.caches
                .get((mode - 1) as usize)
                .and_then(|cache| cache.captures.as_ref())
                .map_or(0, |caps| caps.document)
        }
    }
    pub fn document_modified(&mut self, id: usize, flags: u32, position: isize, length: isize) {
        unsafe {
            policy::notex_regex_modified(
                &mut self.continuation,
                self.document == id,
                flags,
                position,
                length,
            )
        }
    }
    pub fn document_deleted(&mut self, id: usize) {
        if self.document == id {
            self.document = 0;
            self.continuation = policy::Continuation {
                position: -1,
                end: -1,
                continuation_end: -1,
                modified: false,
            };
        }
        for cache in &mut self.caches {
            if cache
                .captures
                .as_ref()
                .is_some_and(|captures| captures.document == id)
            {
                cache.captures = None;
            }
        }
    }
    /// Replaces the references of `text` by the captures of the last search with this
    /// code page, reading `source`, and leaves the NUL-terminated result in `output`.
    /// Returns its length.
    fn substitute(
        &mut self,
        source: Option<(usize, Document)>,
        wide: bool,
        text: &[u8],
    ) -> Result<usize, &'static str> {
        let result = self.format(source, wide, text);
        if let Err(message) = result {
            self.error = CString::new(message).unwrap();
        }
        result
    }
    fn format(
        &mut self,
        source: Option<(usize, Document)>,
        wide: bool,
        text: &[u8],
    ) -> Result<usize, &'static str> {
        let cache = &self.caches[usize::from(wide)];
        let Some((_, document)) = source.filter(|(id, _)| {
            cache
                .captures
                .as_ref()
                .is_some_and(|captures| captures.ready && captures.document == *id)
        }) else {
            return Err("No valid regex capture state");
        };
        let input = units(text, wide);
        let mut context = FormatContext {
            cache,
            document,
            wide,
            scratch: Vec::new(),
        };
        let mut output = format::Capture {
            data: ptr::null(),
            length: 0,
            matched: false,
            number: 0,
        };
        let formatted = unsafe {
            format::notex_regex_format(
                input.as_ptr(),
                input.len(),
                wide,
                (&mut context as *mut FormatContext<'_>).cast(),
                format_query,
                &mut output,
            )
        };
        if formatted.is_null() {
            return Err("Regex replacement formatting failed");
        }
        let output_units = if output.length == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(output.data, output.length) }
        };
        let mut bytes = if wide {
            utf8(output_units)
        } else {
            output_units
                .iter()
                .take_while(|c| **c != 0)
                .map(|c| *c as u8)
                .chain(std::iter::once(0))
                .collect()
        };
        unsafe { format::notex_regex_format_drop(formatted) };
        if bytes.last() != Some(&0) {
            bytes.push(0)
        }
        let count = bytes
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(bytes.len());
        bytes.truncate(count + 1);
        self.output = bytes;
        Ok(count)
    }
    /// `substitute` for a Rust document: `source` is the one that the captures of the
    /// code page (`document`) refer to. The text without its terminating NUL, or why it
    /// failed.
    pub fn substitute_in<D: RegexDocument>(
        &mut self,
        source: Option<&D>,
        wide: bool,
        text: &[u8],
    ) -> Result<&[u8], &'static str> {
        let count = self.substitute(
            source.map(|source| (document_id(source), Document::of(source))),
            wide,
            text,
        )?;
        Ok(&self.output[..count])
    }
}

struct FormatContext<'a> {
    cache: &'a Cache,
    document: Document,
    wide: bool,
    scratch: Vec<u16>,
}
impl FormatContext<'_> {
    fn copy(&self, first: Bookmark, last: Bookmark) -> Vec<u16> {
        let mut output = Vec::new();
        if !self.wide {
            for pos in first.byte..last.byte {
                output.push(u16::from(self.document.read(pos)));
            }
            return output;
        }
        let mut cursor = policy::Utf16Cursor {
            position: first.byte,
            end: first.search_end,
            characters: first.characters,
            index: first.index,
            utf8_length: first.utf8_length,
            utf16_length: first.utf16_length,
        };
        while cursor.position < last.byte {
            output.push(cursor.characters[cursor.index as usize]);
            unsafe {
                policy::notex_regex_utf16_cursor(
                    &mut cursor,
                    1,
                    self.document.context,
                    self.document.byte,
                )
            };
        }
        output
    }
}
unsafe extern "C" fn format_query(
    context: *mut c_void,
    operation: u32,
    index: i32,
    name: *const u16,
    length: usize,
    out: *mut format::Capture,
) -> bool {
    let state = unsafe { &mut *context.cast::<FormatContext<'_>>() };
    catch_unwind(AssertUnwindSafe(|| unsafe {
        run_format_query(state, operation, index, name, length, out)
    }))
    .unwrap_or(false)
}
unsafe fn run_format_query(
    state: &mut FormatContext<'_>,
    operation: u32,
    index: i32,
    name: *const u16,
    length: usize,
    out: *mut format::Capture,
) -> bool {
    let output = unsafe { &mut *out };
    let Some(captures) = state.cache.captures.as_ref() else {
        return false;
    };
    if operation == 3 {
        output.number = captures.spans.len() as i32;
        return true;
    }
    if operation == 5 {
        let value = index >> 1;
        let upper = index & 1 != 0;
        output.number = unsafe {
            if state.wide {
                if upper {
                    towupper(value as u16)
                } else {
                    towlower(value as u16)
                }
            } else {
                (if upper {
                    toupper(value)
                } else {
                    tolower(value)
                }) as u16
            }
        } as i32;
        return true;
    }
    let name = if length == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(name, length) }
    };
    let named = || {
        state
            .cache
            .regex
            .as_ref()
            .and_then(|regex| regex.named_capture(name, &captures.spans))
    };
    let number = if operation == 1 || operation == 2 {
        named().map(|id| id as i32).unwrap_or(-1)
    } else {
        index
    };
    if operation == 2 {
        output.number = number;
        return true;
    }
    let end = captures.suffix.1;
    let (span, matched) = match number {
        -1 if operation != 1 => (
            captures.prefix,
            captures.prefix.0.byte != captures.prefix.1.byte,
        ),
        -2 => (
            captures.suffix,
            captures.suffix.0.byte != captures.suffix.1.byte,
        ),
        -3 => {
            let span = captures.spans.get(captures.last_closed).copied().flatten();
            (
                span.unwrap_or((end, end)),
                span.is_some() && captures.last_closed != 0,
            )
        }
        n if n >= 0 => {
            let span = captures.spans.get(n as usize).copied().flatten();
            (
                span.or(if n == 0 { captures.raw_whole } else { None })
                    .unwrap_or((end, end)),
                span.is_some(),
            )
        }
        _ => ((end, end), false),
    };
    state.scratch = state.copy(span.0, span.1);
    output.data = state.scratch.as_ptr();
    output.length = state.scratch.len();
    output.matched = matched;
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn notex_regex_new() -> *mut c_void {
    Box::into_raw(Box::new(Controller::default())).cast()
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_regex_drop(owner: *mut c_void) {
    if !owner.is_null() {
        drop(unsafe { Box::from_raw(owner.cast::<Controller>()) });
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_regex_find(
    owner: *mut c_void,
    document: *mut c_void,
    start: isize,
    end: isize,
    pattern: *const c_char,
    case: bool,
    flags: u32,
    length: *mut isize,
    byte: ReadByte,
    query: DocumentQuery,
    copy: CopyRange,
) -> isize {
    let Some(owner) = (unsafe { owner.cast::<Controller>().as_mut() }) else {
        return -3;
    };
    let pattern = if pattern.is_null() {
        &[]
    } else {
        unsafe { CStr::from_ptr(pattern) }.to_bytes()
    };
    let document = Document {
        context: document,
        byte,
        query,
        copy,
    };
    let id = document.context as usize;
    catch_unwind(AssertUnwindSafe(|| {
        owner.find(document, id, start, end, pattern, case, flags, length)
    }))
    .unwrap_or_else(|_| {
        *owner = Controller::default();
        owner.fail(boost_regex_engine::Error::Internal)
    })
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_regex_error(owner: *const c_void) -> *const c_char {
    unsafe { owner.cast::<Controller>().as_ref() }
        .map_or(c"".as_ptr(), |state| state.error().as_ptr())
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_regex_document(owner: *const c_void, mode: u32) -> *mut c_void {
    let Some(owner) = (unsafe { owner.cast::<Controller>().as_ref() }) else {
        return ptr::null_mut();
    };
    owner.document(mode) as *mut c_void
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_regex_modified_document(
    owner: *mut c_void,
    document: *const c_void,
    flags: u32,
    position: isize,
    length: isize,
) {
    if let Some(owner) = unsafe { owner.cast::<Controller>().as_mut() } {
        owner.document_modified(document as usize, flags, position, length);
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_regex_deleted_document(owner: *mut c_void, document: *const c_void) {
    if let Some(owner) = unsafe { owner.cast::<Controller>().as_mut() } {
        owner.document_deleted(document as usize);
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_regex_substitute(
    owner: *mut c_void,
    source: *mut c_void,
    wide: bool,
    text: *const c_char,
    length: *mut isize,
    byte: ReadByte,
    query: DocumentQuery,
    copy: CopyRange,
) -> *const c_char {
    let Some(owner) = (unsafe { owner.cast::<Controller>().as_mut() }) else {
        return ptr::null();
    };
    let text = if text.is_null() {
        &[]
    } else {
        unsafe { CStr::from_ptr(text) }.to_bytes()
    };
    let document = Document {
        context: source,
        byte,
        query,
        copy,
    };
    let Ok(count) = owner.substitute(Some((source as usize, document)), wide, text) else {
        return ptr::null();
    };
    if let Some(length) = unsafe { length.as_mut() } {
        *length = (count as i32) as isize;
    }
    owner.output.as_ptr().cast()
}

#[cfg(test)]
#[path = "../tests/native_regex_malformed_tests.rs"]
mod malformed_tests;
