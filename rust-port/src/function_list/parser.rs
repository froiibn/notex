use std::{
    ffi::{CStr, CString},
    io,
    ops::Range,
};

use quick_xml::{
    Reader,
    escape::unescape,
    events::{BytesStart, Event},
};
use windows_sys::Win32::Foundation::HWND;

use super::send;
use crate::editor::Editor;

// The original parser uses the vendored Boost search with these exact flags.
const SCFIND_REGEXP: usize = 0x0020_0000;
const SCFIND_POSIX: usize = 0x0040_0000;
const SCFIND_REGEXP_DOTMATCHESNL: usize = 0x1000_0000;
const SEARCH_FLAGS: usize = SCFIND_REGEXP | SCFIND_POSIX | SCFIND_REGEXP_DOTMATCHESNL;
const SCI_GETTARGETSTART: u32 = 2191;
const SCI_GETTARGETEND: u32 = 2193;
const SCI_SEARCHINTARGET: u32 = 2197;
const SCI_SETSEARCHFLAGS: u32 = 2198;
const SCI_SETSTATUS: u32 = 2382;
const SCI_GETSTATUS: u32 = 2383;
const SCI_POSITIONAFTER: u32 = 2418;
const SCI_SETTARGETRANGE: u32 = 2686;
const SC_STATUS_WARN_REGEX: isize = 1001;

pub(super) struct Symbol {
    pub(super) name: String,
    pub(super) position: Option<usize>,
    pub(super) group: Option<Group>,
}

#[derive(Clone)]
pub(super) struct Group {
    pub(super) name: String,
    pub(super) position: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Bundled {
    pub(super) filename: &'static str,
    pub(super) xml: &'static str,
}

macro_rules! installed {
    ($name:literal) => {
        Bundled {
            filename: concat!($name, ".xml"),
            xml: include_str!(concat!(
                env!("NOTEX_UPSTREAM_DIR"), "/PowerEditor/installer/functionList/",
                $name,
                ".xml"
            )),
        }
    };
}

/// Built-in mappings from LangType and the original Function List parser filenames.
const BUILTIN_RULES: &[(isize, Bundled)] = &[
    (1, installed!("php")),
    (2, installed!("c")),
    (3, installed!("cpp")),
    (4, installed!("cs")),
    (6, installed!("java")),
    (9, installed!("xml")),
    (10, installed!("makefile")),
    (11, installed!("pascal")),
    (12, installed!("batch")),
    (13, installed!("ini")),
    (17, installed!("sql")),
    (18, installed!("vb")),
    (20, installed!("css")),
    (21, installed!("perl")),
    (22, installed!("python")),
    (23, installed!("lua")),
    (24, installed!("tex")),
    (25, installed!("fortran")),
    (26, installed!("bash")),
    (28, installed!("nsis")),
    (32, installed!("asm")),
    (36, installed!("ruby")),
    (38, installed!("vhdl")),
    (40, installed!("autoit")),
    (42, installed!("ada")),
    (45, installed!("haskell")),
    (46, installed!("inno")),
    (50, installed!("cobol")),
    (52, installed!("d")),
    (53, installed!("powershell")),
    (58, installed!("javascript.js")),
    (59, installed!("fortran77")),
    (60, installed!("baanc")),
    (74, installed!("latex")),
    (76, installed!("nim")),
    (81, installed!("rust")),
    (85, installed!("typescript")),
    (88, installed!("gdscript")),
    (89, installed!("hollywood")),
    (91, installed!("raku")),
    (92, installed!("toml")),
    (93, installed!("sas")),
];

// UDL associations shipped in the original overrideMap.xml.
const USER_RULES: &[(&str, Bundled)] = &[
    ("KRL", installed!("krl")),
    ("NppExec", installed!("nppexec")),
    ("Sinumerik", installed!("sinumerik")),
    ("UniVerse BASIC", installed!("universe_basic")),
];

pub(super) fn builtin_rule(lang_id: isize) -> Option<Bundled> {
    BUILTIN_RULES
        .iter()
        .find_map(|&(id, rule)| (id == lang_id).then_some(rule))
}

pub(super) fn user_rule(name: &str) -> Option<Bundled> {
    USER_RULES
        .iter()
        .find_map(|&(id, rule)| (id == name).then_some(rule))
}

pub(super) fn rule_for_filename(filename: &str) -> Option<Bundled> {
    BUILTIN_RULES
        .iter()
        .map(|(_, rule)| *rule)
        .chain(USER_RULES.iter().map(|(_, rule)| *rule))
        .chain([installed!("cobol-free")])
        .find(|rule| filename.eq_ignore_ascii_case(rule.filename))
}

pub(super) fn symbols(worker: &Editor, xml: &str) -> io::Result<Vec<Symbol>> {
    let parser = Parser::read(xml)?;
    let text = worker.text().map_err(invalid_data)?;
    let search = Search {
        hwnd: worker.hwnd(),
        text: text.as_bytes(),
    };
    send(search.hwnd, SCI_SETSEARCHFLAGS, SEARCH_FLAGS, 0);
    parser.parse(&search)
}

#[derive(Default)]
struct FunctionRule {
    main: CString,
    name: Vec<CString>,
    group: Vec<CString>,
}

#[derive(Default)]
struct ClassRule {
    main: CString,
    open: CString,
    close: CString,
    name: Vec<CString>,
    methods: FunctionRule,
}

#[derive(Default)]
struct Parser {
    comments: CString,
    functions: FunctionRule,
    classes: ClassRule,
}

impl Parser {
    fn read(xml: &str) -> io::Result<Self> {
        let mut reader = Reader::from_str(xml);
        reader.config_mut().expand_empty_elements = true;
        let mut parser = Self::default();
        let mut elements: Vec<String> = Vec::new();
        let mut in_parser = false;
        loop {
            match reader.read_event().map_err(invalid_data)? {
                Event::Start(node) => {
                    let name = node.name().as_ref().to_owned();
                    if !in_parser
                        && name == "parser"
                        && elements == ["NotepadPlus", "functionList"]
                        && !expression(&node, "id")?.is_empty()
                    {
                        in_parser = true;
                        parser.comments = expression(&node, "commentExpr")?;
                    } else if in_parser {
                        parser.read_element(&name, &node, &elements)?;
                    }
                    elements.push(name);
                }
                Event::End(_)
                    if elements == ["NotepadPlus", "functionList", "parser"] && in_parser =>
                {
                    if parser.functions.main.is_empty() && parser.classes.main.is_empty() {
                        return Err(invalid_data("parser has no function or class expression"));
                    }
                    return Ok(parser);
                }
                Event::End(_) => {
                    elements.pop();
                }
                Event::Eof => return Err(invalid_data("no function parser element")),
                _ => {}
            }
        }
    }

    fn read_element(
        &mut self,
        name: &str,
        node: &BytesStart<'_>,
        elements: &[String],
    ) -> io::Result<()> {
        let parent = elements.last().map_or("", String::as_str);
        let in_class = elements.iter().any(|element| element == "classRange");
        let function = if in_class {
            &mut self.classes.methods
        } else {
            &mut self.functions
        };
        match (name, parent) {
            ("classRange", "parser") => {
                self.classes.main = expression(node, "mainExpr")?;
                self.classes.open = expression(node, "openSymbole")?;
                self.classes.close = expression(node, "closeSymbole")?;
            }
            ("function", "parser" | "classRange") => function.main = expression(node, "mainExpr")?,
            ("funcNameExpr", "functionName") if in_class => {
                push_expression(&mut function.name, node)?;
            }
            ("nameExpr", "functionName") if !in_class => {
                push_expression(&mut function.name, node)?;
            }
            ("nameExpr", "className") if in_class => {
                push_expression(&mut self.classes.name, node)?;
            }
            ("nameExpr", "className") => push_expression(&mut function.group, node)?,
            _ => {}
        }
        Ok(())
    }

    fn parse(&self, search: &Search<'_>) -> io::Result<Vec<Symbol>> {
        let all = 0..search.text.len();
        let comments = match search.matches(&self.comments, all.clone()) {
            // An invalid optional comment rule does not suppress otherwise
            // valid function rules (the bundled Fortran 77 rule relies on it).
            Err(error) if error.kind() == io::ErrorKind::InvalidInput => Vec::new(),
            result => result?,
        };
        let classes = self.classes.scan(search, all.clone(), &comments, 0)?;
        let outside_classes = subtract(all, classes.iter().map(|class| &class.range));
        let mut symbols = Vec::new();
        for class in classes {
            self.classes
                .collect(search, class, &comments, &mut symbols)?;
        }
        for range in outside_classes {
            // Mixed parsers can use a trailing comment in a lookahead, as the
            // Python rule does. Filter matches in comments without hiding them.
            if !self.classes.main.is_empty() {
                self.functions
                    .collect(search, range, &comments, None, &mut symbols)?;
            } else {
                for range in subtract(range, &comments) {
                    self.functions
                        .collect(search, range, &[], None, &mut symbols)?;
                }
            }
        }
        Ok(symbols)
    }
}

fn push_expression(expressions: &mut Vec<CString>, node: &BytesStart<'_>) -> io::Result<()> {
    let pattern = expression(node, "expr")?;
    if !pattern.is_empty() {
        expressions.push(pattern);
    }
    Ok(())
}

fn expression(node: &BytesStart<'_>, name: &str) -> io::Result<CString> {
    let Some(attribute) = node.try_get_attribute(name).map_err(invalid_data)? else {
        return Ok(CString::default());
    };
    // Unlike ordinary XML attribute normalization, the original parser retains newlines
    // inside expressions so that # comments in (?x) patterns end on that line.
    let pattern = unescape(&attribute.value).map_err(invalid_data)?;
    CString::new(pattern.replace("\r\n", "\n").replace('\r', "\n")).map_err(invalid_data)
}

impl FunctionRule {
    fn collect(
        &self,
        search: &Search<'_>,
        range: Range<usize>,
        comments: &[Range<usize>],
        class: Option<&Group>,
        output: &mut Vec<Symbol>,
    ) -> io::Result<()> {
        let end = range.end;
        for found in search.matches(&self.main, range)? {
            if found.end == end {
                break;
            }
            let group = match class {
                Some(class) => Some(class.clone()),
                None if self.group.is_empty() => None,
                None => {
                    let group = search.name(found.clone(), &self.group)?;
                    if group
                        .as_ref()
                        .is_some_and(|group| contains(comments, group.position))
                    {
                        continue;
                    }
                    group
                }
            };
            let name = if self.name.is_empty() && !self.group.is_empty() {
                None
            } else {
                search.name(found, &self.name)?
            };
            let (name, position) = if let Some(name) = name {
                if contains(comments, name.position) {
                    continue;
                }
                (name.name, Some(name.position))
            } else if class.is_none() && group.is_some() {
                (String::new(), None)
            } else {
                continue;
            };
            output.push(Symbol {
                name,
                position,
                group,
            });
        }
        Ok(())
    }
}

struct ClassZone {
    range: Range<usize>,
    body_start: usize,
    name: Option<Group>,
    children: Vec<ClassZone>,
}

impl ClassRule {
    fn scan(
        &self,
        search: &Search<'_>,
        range: Range<usize>,
        comments: &[Range<usize>],
        depth: u8,
    ) -> io::Result<Vec<ClassZone>> {
        if self.main.is_empty() || depth >= 32 {
            return Ok(Vec::new());
        }
        let has_delimiters = !self.open.is_empty() && !self.close.is_empty();
        let mut cursor = range.start;
        let mut classes = Vec::new();
        while let Some(header) = search.find(&self.main, cursor..range.end)? {
            if let Some(comment) = containing_range(comments, header.start) {
                cursor = comment.end;
                continue;
            }
            let end = if has_delimiters {
                self.body_end(search, header.end..range.end, comments)?
            } else {
                header.end
            };
            let body_start = if end == range.end {
                end
            } else if has_delimiters {
                header.end
            } else {
                header.start
            };
            let children = if has_delimiters {
                self.scan(search, body_start..end, comments, depth + 1)?
            } else {
                Vec::new()
            };
            let name = if self.name.is_empty() {
                None
            } else {
                search.name(header.clone(), &self.name)?
            };
            classes.push(ClassZone {
                range: header.start..end,
                body_start,
                name,
                children,
            });
            cursor = search.progress(cursor, header.start..end);
        }
        Ok(classes)
    }

    fn body_end(
        &self,
        search: &Search<'_>,
        range: Range<usize>,
        comments: &[Range<usize>],
    ) -> io::Result<usize> {
        let symbols = CString::new(format!(
            "(?:{}|{})",
            self.open.to_string_lossy(),
            self.close.to_string_lossy()
        ))
        .expect("delimiter expressions are already NUL-free");
        let mut depth = 1_usize;
        let mut cursor = range.start;
        while let Some(found) = search.find(&symbols, cursor..range.end)? {
            if !contains(comments, found.start) {
                if search.find(&self.open, found.clone())?.is_some() {
                    depth += 1;
                } else {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(found.end);
                    }
                }
            }
            cursor = search.progress(cursor, found);
        }
        // Without a matching close delimiter, do not consume the rest of the
        // document as though it were a valid class body.
        Ok(range.start)
    }

    fn collect(
        &self,
        search: &Search<'_>,
        class: ClassZone,
        comments: &[Range<usize>],
        output: &mut Vec<Symbol>,
    ) -> io::Result<()> {
        let ranges = subtract(
            class.body_start..class.range.end,
            class.children.iter().map(|child| &child.range),
        );
        for range in ranges {
            self.methods
                .collect(search, range, comments, class.name.as_ref(), output)?;
        }
        for child in class.children {
            self.collect(search, child, comments, output)?;
        }
        Ok(())
    }
}

struct Search<'a> {
    hwnd: HWND,
    text: &'a [u8],
}

impl Search<'_> {
    fn find(&self, pattern: &CStr, range: Range<usize>) -> io::Result<Option<Range<usize>>> {
        if pattern.is_empty() || range.is_empty() {
            return Ok(None);
        }
        send(self.hwnd, SCI_SETSTATUS, 0, 0);
        send(
            self.hwnd,
            SCI_SETTARGETRANGE,
            range.start,
            range.end as isize,
        );
        let found = send(
            self.hwnd,
            SCI_SEARCHINTARGET,
            pattern.to_bytes().len(),
            pattern.as_ptr() as isize,
        );
        let status = send(self.hwnd, SCI_GETSTATUS, 0, 0);
        if found == -2 || status == SC_STATUS_WARN_REGEX {
            let preview: String = pattern.to_string_lossy().chars().take(80).collect();
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Invalid function list regular expression {preview:?}"),
            ));
        }
        if found < -1 || status != 0 {
            return Err(io::Error::other("Function list search failed"));
        }
        if found == -1 {
            return Ok(None);
        }
        let start = send(self.hwnd, SCI_GETTARGETSTART, 0, 0) as usize;
        let end = send(self.hwnd, SCI_GETTARGETEND, 0, 0) as usize;
        Ok((start >= range.start && start <= end && end <= range.end).then_some(start..end))
    }

    fn matches(&self, pattern: &CStr, range: Range<usize>) -> io::Result<Vec<Range<usize>>> {
        let mut cursor = range.start;
        let mut matches = Vec::new();
        while let Some(found) = self.find(pattern, cursor..range.end)? {
            cursor = self.progress(cursor, found.clone());
            if !found.is_empty() {
                matches.push(found);
            }
        }
        Ok(matches)
    }

    fn progress(&self, cursor: usize, found: Range<usize>) -> usize {
        if found.end > cursor {
            found.end
        } else {
            (send(self.hwnd, SCI_POSITIONAFTER, cursor, 0) as usize).max(cursor + 1)
        }
    }

    fn name(&self, mut range: Range<usize>, patterns: &[CString]) -> io::Result<Option<Group>> {
        for pattern in patterns {
            let Some(found) = self.find(pattern, range)? else {
                return Ok(None);
            };
            range = found;
        }
        let text = String::from_utf8_lossy(&self.text[range.clone()]);
        let name = text.replace('\0', " ");
        Ok((!name.trim().is_empty()).then_some(Group {
            name,
            position: range.start,
        }))
    }
}

fn containing_range(ranges: &[Range<usize>], position: usize) -> Option<&Range<usize>> {
    let index = ranges.partition_point(|range| range.end <= position);
    ranges.get(index).filter(|range| range.contains(&position))
}

fn contains(ranges: &[Range<usize>], position: usize) -> bool {
    containing_range(ranges, position).is_some()
}

fn subtract<'a>(
    range: Range<usize>,
    excluded: impl IntoIterator<Item = &'a Range<usize>>,
) -> Vec<Range<usize>> {
    let mut start = range.start;
    let mut result = Vec::new();
    for excluded in excluded {
        let end = excluded.start.min(range.end);
        if start < end {
            result.push(start..end);
        }
        start = start.max(excluded.end);
        if start >= range.end {
            break;
        }
    }
    if start < range.end {
        result.push(start..range.end);
    }
    result
}

fn invalid_data(reason: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("Invalid function list parser: {reason}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_parser_uses_the_correct_name_elements_and_skips_empty_attributes() {
        let xml = r#"<NotepadPlus><functionList>
            <parser id="custom">
                <classRange mainExpr="class">
                    <className><nameExpr expr=""/><nameExpr expr="group"/></className>
                    <function mainExpr="method">
                        <functionName><nameExpr expr="ignored"/><funcNameExpr/><funcNameExpr expr="method-name"/></functionName>
                    </function>
                </classRange>
                <function mainExpr="standalone">
                    <functionName><funcNameExpr expr="ignored"/><nameExpr expr=""/><nameExpr expr="function-name"/></functionName>
                </function>
            </parser>
        </functionList></NotepadPlus>"#;
        let parser = Parser::read(xml).unwrap();
        assert_eq!(
            parser.functions.name,
            [CString::new("function-name").unwrap()]
        );
        assert_eq!(parser.classes.name, [CString::new("group").unwrap()]);
        assert_eq!(
            parser.classes.methods.name,
            [CString::new("method-name").unwrap()]
        );
        assert!(Parser::read(&xml.replace(" id=\"custom\"", "")).is_err());
        assert!(Parser::read(&xml.replace("functionList", "wrong")).is_err());
    }
}
