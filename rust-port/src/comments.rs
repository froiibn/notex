use std::{collections::HashMap, io, ops::Range, sync::OnceLock};

use quick_xml::{
    Reader, XmlVersion,
    escape::unescape,
    events::{BytesStart, Event},
};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::SendMessageW};

pub const COMMANDS: &[(u16, &str)] = &[
    (42022, "Toggle Single Line Comment"),
    (42035, "Single Line Comment"),
    (42036, "Single Line Uncomment"),
    (42023, "Block Comment"),
    (42047, "Block Uncomment"),
];

const SCI_GETTEXTRANGEFULL: u32 = 2039;
const SCI_BEGINUNDOACTION: u32 = 2078;
const SCI_ENDUNDOACTION: u32 = 2079;
const SCI_GETLINEINDENTPOSITION: u32 = 2128;
const SCI_GETLINEENDPOSITION: u32 = 2136;
const SCI_GETREADONLY: u32 = 2140;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_POSITIONFROMLINE: u32 = 2167;
const SCI_GETTEXTLENGTH: u32 = 2183;
const SCI_REPLACETARGET: u32 = 2194;
const SCI_GETSELECTIONS: u32 = 2570;
const SCI_SETSELECTIONNCARET: u32 = 2576;
const SCI_GETSELECTIONNCARET: u32 = 2577;
const SCI_SETSELECTIONNANCHOR: u32 = 2578;
const SCI_GETSELECTIONNANCHOR: u32 = 2579;
const SCI_SETSELECTIONNCARETVIRTUALSPACE: u32 = 2580;
const SCI_GETSELECTIONNCARETVIRTUALSPACE: u32 = 2581;
const SCI_SETSELECTIONNANCHORVIRTUALSPACE: u32 = 2582;
const SCI_GETSELECTIONNANCHORVIRTUALSPACE: u32 = 2583;
const SCI_SETTARGETRANGE: u32 = 2686;
const SCI_GETLEXER: u32 = 4002;
const SCI_GETPROPERTY: u32 = 4008;
const SCLEX_MARKDOWN: isize = 98;
const SCLEX_USER: isize = 152;

#[derive(Clone, Copy, Default)]
pub struct CommentSyntax<'a> {
    pub line: &'a str,
    pub open: &'a str,
    pub close: &'a str,
    pub column_zero: bool,
    pub bare_line_prefix: bool,
}

struct Language {
    line: String,
    open: String,
    close: String,
}

pub fn is_command(id: u16) -> bool {
    COMMANDS.iter().any(|&(command, _)| command == id)
}

pub fn language_syntax(id: &str) -> Option<CommentSyntax<'static>> {
    static LANGUAGES: OnceLock<HashMap<String, Language>> = OnceLock::new();
    let normalized = id.to_ascii_lowercase();
    let language = LANGUAGES.get_or_init(load_languages).get(&normalized)?;
    Some(CommentSyntax {
        line: &language.line,
        open: &language.open,
        close: &language.close,
        column_zero: matches!(normalized.as_str(), "baanc" | "fortran77"),
        bare_line_prefix: normalized == "baanc",
    })
}

fn load_languages() -> HashMap<String, Language> {
    let mut languages = HashMap::new();
    let mut reader = Reader::from_str(include_str!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/PowerEditor/src/langs.model.xml")));
    while let Ok(event) = reader.read_event() {
        let node = match event {
            Event::Start(node) | Event::Empty(node) if node.name().as_ref() == "Language" => node,
            Event::Eof => break,
            _ => continue,
        };
        let name = xml_attribute(&node, "name");
        let language = Language {
            line: xml_attribute(&node, "commentLine"),
            open: xml_attribute(&node, "commentStart"),
            close: xml_attribute(&node, "commentEnd"),
        };
        if !name.is_empty()
            && (!language.line.is_empty()
                || (!language.open.is_empty() && !language.close.is_empty()))
        {
            languages.insert(name.to_ascii_lowercase(), language);
        }
    }
    if let Some(markdown) = bundled_markdown() {
        languages.insert("markdown".to_owned(), markdown);
    }
    languages
}

fn bundled_markdown() -> Option<Language> {
    // notex uses Lexilla for Markdown, but upstream ships its commands in a UDL.
    let mut reader = Reader::from_str(include_str!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/PowerEditor/bin/userDefineLangs/markdown._preinstalled.udl.xml")));
    loop {
        match reader.read_event().ok()? {
            Event::Start(node)
                if node.name().as_ref() == "Keywords"
                    && xml_attribute(&node, "name") == "Comments" =>
            {
                let raw = reader.read_text(node.name()).ok()?;
                let definition = unescape(raw.as_ref()).ok()?;
                return Some(Language {
                    line: user_symbol(&definition, "00").to_owned(),
                    open: user_symbol(&definition, "03").to_owned(),
                    close: user_symbol(&definition, "04").to_owned(),
                });
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

fn xml_attribute(node: &BytesStart<'_>, name: &str) -> String {
    node.try_get_attribute(name)
        .ok()
        .flatten()
        .and_then(|attribute| {
            attribute
                .normalized_value(XmlVersion::Explicit1_0)
                .ok()
                .map(|value| value.into_owned())
        })
        .unwrap_or_default()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Toggle,
    Add,
    Remove,
    Wrap,
    Unwrap,
}

#[derive(Clone, Copy)]
struct Selection {
    anchor: usize,
    caret: usize,
    anchor_virtual: isize,
    caret_virtual: isize,
}

impl Selection {
    fn range(self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
}

struct Edit {
    range: Range<usize>,
    replacement: Vec<u8>,
    advance_at_start: bool,
}

impl Edit {
    fn insert(position: usize, replacement: Vec<u8>, advance_at_start: bool) -> Self {
        Self {
            range: position..position,
            replacement,
            advance_at_start,
        }
    }

    fn remove(range: Range<usize>) -> Self {
        Self {
            range,
            replacement: Vec::new(),
            advance_at_start: false,
        }
    }
}

#[repr(C)]
struct TextRange {
    start: isize,
    end: isize,
    bytes: *mut u8,
}

pub fn command(id: u16, hwnd: HWND, syntax: Option<CommentSyntax<'_>>) -> io::Result<bool> {
    let action = match id {
        42022 => Action::Toggle,
        42035 => Action::Add,
        42036 => Action::Remove,
        42023 => Action::Wrap,
        42047 => Action::Unwrap,
        _ => return Ok(false),
    };
    if hwnd.is_null() || send(hwnd, SCI_GETREADONLY, 0, 0) != 0 {
        return Ok(true);
    }
    let lexer = send(hwnd, SCI_GETLEXER, 0, 0);
    let user_comments = (lexer == SCLEX_USER)
        .then(|| read_user_comments(hwnd))
        .transpose()?;
    let syntax = user_comments
        .as_deref()
        .map(|definition| CommentSyntax {
            line: user_symbol(definition, "00"),
            open: user_symbol(definition, "03"),
            close: user_symbol(definition, "04"),
            ..CommentSyntax::default()
        })
        .or_else(|| {
            (lexer == SCLEX_MARKDOWN)
                .then(|| language_syntax("markdown"))
                .flatten()
        })
        .or(syntax)
        .unwrap_or_default();
    let line = syntax.line.as_bytes();
    let open = syntax.open.as_bytes();
    let close = syntax.close.as_bytes();
    let block_available = !open.is_empty() && !close.is_empty();
    if line.is_empty() && !block_available {
        return Ok(true);
    }
    let length = send(hwnd, SCI_GETTEXTLENGTH, 0, 0).max(0) as usize;
    let mut selections = selections(hwnd, length);
    let unwrap_document = || {
        let bytes = document_range(hwnd, 0..length)?;
        Ok::<_, io::Error>(unwrap(&bytes, &selections, open, close))
    };
    let mut edits = match (action, block_available) {
        (Action::Wrap, true) => wrap(hwnd, &mut selections, open, close),
        (Action::Unwrap, true) => unwrap_document()?,
        (Action::Remove, true) if line.is_empty() => unwrap_document()?,
        _ => {
            let line_action = match action {
                Action::Wrap => Action::Add,
                Action::Unwrap => Action::Remove,
                action => action,
            };
            let edits = edit_lines(hwnd, &selections, line_action, syntax)?;
            if edits.is_empty() && line_action == Action::Remove && block_available {
                unwrap_document()?
            } else {
                edits
            }
        }
    };
    if edits.is_empty() {
        return Ok(true);
    }
    edits.sort_by_key(|edit| (edit.range.start, edit.range.end));
    let _undo = Undo::begin(hwnd);
    for edit in edits.iter().rev() {
        send(
            hwnd,
            SCI_SETTARGETRANGE,
            edit.range.start,
            edit.range.end as isize,
        );
        let replacement = if edit.replacement.is_empty() {
            c"".as_ptr() as isize
        } else {
            edit.replacement.as_ptr() as isize
        };
        send(hwnd, SCI_REPLACETARGET, edit.replacement.len(), replacement);
    }
    for (index, selection) in selections.iter().enumerate() {
        send(
            hwnd,
            SCI_SETSELECTIONNANCHOR,
            index,
            mapped_position(selection.anchor, &edits) as isize,
        );
        send(
            hwnd,
            SCI_SETSELECTIONNCARET,
            index,
            mapped_position(selection.caret, &edits) as isize,
        );
        send(
            hwnd,
            SCI_SETSELECTIONNANCHORVIRTUALSPACE,
            index,
            selection.anchor_virtual,
        );
        send(
            hwnd,
            SCI_SETSELECTIONNCARETVIRTUALSPACE,
            index,
            selection.caret_virtual,
        );
    }
    Ok(true)
}

fn edit_lines(
    hwnd: HWND,
    selections: &[Selection],
    action: Action,
    syntax: CommentSyntax<'_>,
) -> io::Result<Vec<Edit>> {
    let mut lines = Vec::<Range<usize>>::new();
    for selection in selections {
        let range = selection.range();
        let first = send(hwnd, SCI_LINEFROMPOSITION, range.start, 0) as usize;
        let mut last = send(hwnd, SCI_LINEFROMPOSITION, range.end, 0) as usize;
        if first < last && send(hwnd, SCI_POSITIONFROMLINE, last, 0) as usize == range.end {
            last -= 1;
        }
        lines.push(first..last + 1);
    }
    let mut edits = Vec::new();
    for range in disjoint_ranges(lines) {
        let base = send(hwnd, SCI_POSITIONFROMLINE, range.start, 0) as usize;
        let finish = send(hwnd, SCI_GETLINEENDPOSITION, range.end - 1, 0) as usize;
        let bytes = document_range(hwnd, base..finish)?;
        for line in range {
            let end = send(hwnd, SCI_GETLINEENDPOSITION, line, 0) as usize;
            let indent = send(hwnd, SCI_GETLINEINDENTPOSITION, line, 0) as usize;
            if indent == end && !syntax.bare_line_prefix {
                continue;
            }
            let start = if syntax.column_zero {
                send(hwnd, SCI_POSITIONFROMLINE, line, 0) as usize
            } else {
                indent
            };
            let body = &bytes[start - base..end - base];
            if syntax.line.is_empty() {
                let open = syntax.open.as_bytes();
                let close = syntax.close.as_bytes();
                let commented = body.len() >= open.len() + close.len()
                    && starts_with(body, open)
                    && starts_with(&body[body.len() - close.len()..], close);
                if action == Action::Toggle && commented {
                    remove_pair(
                        body,
                        start,
                        body.len() - close.len(),
                        open,
                        close,
                        &mut edits,
                    );
                } else {
                    add_pair(start..end, open, close, &mut edits);
                }
            } else {
                let prefix = syntax.line.as_bytes();
                let commented = starts_with(body, prefix);
                match action {
                    Action::Remove | Action::Toggle if commented => {
                        let mut finish = start + prefix.len();
                        if !syntax.bare_line_prefix && finish < end && bytes[finish - base] == b' '
                        {
                            finish += 1;
                        }
                        edits.push(Edit::remove(start..finish));
                    }
                    Action::Toggle | Action::Add => {
                        let mut replacement = prefix.to_vec();
                        if !syntax.bare_line_prefix {
                            replacement.push(b' ');
                        }
                        edits.push(Edit::insert(start, replacement, true));
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(edits)
}

fn wrap(hwnd: HWND, selections: &mut [Selection], open: &[u8], close: &[u8]) -> Vec<Edit> {
    let ranges = selections.iter_mut().map(|selection| {
        let mut range = selection.range();
        if range.is_empty() {
            let line = send(hwnd, SCI_LINEFROMPOSITION, range.start, 0) as usize;
            range.start = send(hwnd, SCI_GETLINEINDENTPOSITION, line, 0) as usize;
            range.end = send(hwnd, SCI_GETLINEENDPOSITION, line, 0) as usize;
            selection.anchor = range.start;
            selection.caret = range.end;
            selection.anchor_virtual = 0;
            selection.caret_virtual = 0;
        }
        range
    });
    let mut edits = Vec::new();
    for range in disjoint_ranges(ranges.collect()) {
        add_pair(range, open, close, &mut edits);
    }
    edits
}

fn disjoint_ranges(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| (range.start, range.end));
    let mut result: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        if let Some(previous) = result.last_mut()
            && range.start <= previous.end
        {
            previous.end = previous.end.max(range.end);
        } else {
            result.push(range);
        }
    }
    result
}

fn add_pair(range: Range<usize>, open: &[u8], close: &[u8], edits: &mut Vec<Edit>) {
    let mut prefix = open.to_vec();
    prefix.push(b' ');
    let mut suffix = vec![b' '];
    suffix.extend_from_slice(close);
    // Reverse application places the prefix before the suffix even for an empty range.
    edits.push(Edit::insert(range.start, prefix, true));
    edits.push(Edit::insert(range.end, suffix, false));
}

fn remove_pair(
    bytes: &[u8],
    start: usize,
    close_start: usize,
    open: &[u8],
    close: &[u8],
    edits: &mut Vec<Edit>,
) {
    let mut prefix_end = open.len();
    if prefix_end < close_start && bytes[prefix_end] == b' ' {
        prefix_end += 1;
    }
    let mut suffix_start = close_start;
    if suffix_start > prefix_end && bytes[suffix_start - 1] == b' ' {
        suffix_start -= 1;
    }
    edits.push(Edit::remove(start..start + prefix_end));
    edits.push(Edit::remove(
        start + suffix_start..start + close_start + close.len(),
    ));
}

fn unwrap(bytes: &[u8], selections: &[Selection], open: &[u8], close: &[u8]) -> Vec<Edit> {
    let mut pairs = Vec::new();
    let mut starts = Vec::new();
    let mut position = 0;
    while position < bytes.len() {
        let rest = &bytes[position..];
        if !starts.is_empty() && starts_with(rest, close) {
            let start = starts.pop().unwrap();
            pairs.push((start, position));
            position += close.len();
        } else if starts_with(rest, open) {
            starts.push(position);
            position += open.len();
        } else {
            position += 1;
        }
    }
    let mut chosen = Vec::new();
    for selection in selections {
        let range = selection.range();
        let mut opening_edge = None;
        let mut closing_edge = None;
        for &(start, end) in &pairs {
            let finish = end + close.len();
            let content_start = start + open.len();
            if !range.is_empty() && range.start <= start && finish <= range.end {
                chosen.push((start, end));
            }
            if (content_start..=end).contains(&range.start)
                && opening_edge.is_none_or(|(previous, _)| start > previous)
            {
                opening_edge = Some((start, end));
            }
            if (content_start..=end).contains(&range.end)
                && closing_edge.is_none_or(|(previous, _)| start > previous)
            {
                closing_edge = Some((start, end));
            }
        }
        chosen.extend(opening_edge);
        chosen.extend(closing_edge);
    }
    chosen.sort_unstable();
    chosen.dedup();
    let mut edits = Vec::new();
    for (start, end) in chosen {
        remove_pair(&bytes[start..], start, end - start, open, close, &mut edits);
    }
    // Nested delimiters can share the space which was adjacent to both.
    let deletions = edits.into_iter().map(|edit| edit.range).collect();
    disjoint_ranges(deletions)
        .into_iter()
        .map(Edit::remove)
        .collect()
}

fn starts_with(bytes: &[u8], delimiter: &[u8]) -> bool {
    bytes
        .get(..delimiter.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(delimiter))
}

fn mapped_position(position: usize, edits: &[Edit]) -> usize {
    let mut mapped = position;
    for edit in edits {
        if position < edit.range.start {
            break;
        }
        if edit.range.is_empty() {
            if position > edit.range.start || edit.advance_at_start {
                mapped += edit.replacement.len();
            }
        } else {
            mapped -= position.min(edit.range.end) - edit.range.start;
        }
    }
    mapped
}

fn user_symbol<'a>(definition: &'a str, key: &str) -> &'a str {
    definition
        .split(' ')
        .find_map(|token| token.strip_prefix(key))
        .unwrap_or_default()
}

fn read_user_comments(hwnd: HWND) -> io::Result<String> {
    let key = c"userDefine.comments".as_ptr() as usize;
    let length = send(hwnd, SCI_GETPROPERTY, key, 0).max(0) as usize;
    let mut bytes = buffer(length)?;
    send(hwnd, SCI_GETPROPERTY, key, bytes.as_mut_ptr() as isize);
    bytes.truncate(length);
    String::from_utf8(bytes).map_err(io::Error::other)
}

fn document_range(hwnd: HWND, positions: Range<usize>) -> io::Result<Vec<u8>> {
    let length = positions.len();
    let mut bytes = buffer(length)?;
    let mut range = TextRange {
        start: positions.start as isize,
        end: positions.end as isize,
        bytes: bytes.as_mut_ptr(),
    };
    send(
        hwnd,
        SCI_GETTEXTRANGEFULL,
        0,
        &mut range as *mut TextRange as isize,
    );
    bytes.truncate(length);
    Ok(bytes)
}

fn buffer(length: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(length + 1)
        .map_err(io::Error::other)?;
    bytes.resize(length + 1, 0);
    Ok(bytes)
}

fn selections(hwnd: HWND, length: usize) -> Vec<Selection> {
    (0..send(hwnd, SCI_GETSELECTIONS, 0, 0).max(0) as usize)
        .map(|index| Selection {
            anchor: (send(hwnd, SCI_GETSELECTIONNANCHOR, index, 0).max(0) as usize).min(length),
            caret: (send(hwnd, SCI_GETSELECTIONNCARET, index, 0).max(0) as usize).min(length),
            anchor_virtual: send(hwnd, SCI_GETSELECTIONNANCHORVIRTUALSPACE, index, 0),
            caret_virtual: send(hwnd, SCI_GETSELECTIONNCARETVIRTUALSPACE, index, 0),
        })
        .collect()
}

fn send(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(hwnd, message, wparam, lparam) }
}

struct Undo(HWND);

impl Undo {
    fn begin(hwnd: HWND) -> Self {
        send(hwnd, SCI_BEGINUNDOACTION, 0, 0);
        Self(hwnd)
    }
}

impl Drop for Undo {
    fn drop(&mut self) {
        send(self.0, SCI_ENDUNDOACTION, 0, 0);
    }
}
