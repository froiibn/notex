//! Markdown to RTF, with a map from every character on screen to the bytes it came from.
use std::{fmt::Write, ops::Range};

use pulldown_cmark::{Alignment, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::workbench::Palette;

/// Bits of `Run::style`.
pub const BOLD: u8 = 1;
pub const ITALIC: u8 = 2;
pub const STRIKE: u8 = 4;
pub const CODE: u8 = 8;
pub const LINK: u8 = 16;
/// Where the text of the control breaks a line without ending the paragraph.
pub(super) const LINE: u16 = 0x0b;
pub(super) const PARAGRAPH: u16 = 0x0d;
const CELL_END: u16 = 0x07;
const ROW_START: u16 = 0xfff9;
const ROW_END: u16 = 0xfffb;
pub(super) const OBJECT: u16 = 0xfffc;

#[derive(Clone)]
pub(super) struct ImageMark {
    /// The character on screen that stands for the image.
    pub at: usize,
    pub url: String,
    pub alternate: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum RunKind {
    Text,
    /// A soft or hard line break. Its source includes the indentation of the next line.
    Break,
    Image,
    /// A tag inside a paragraph.
    Html,
    /// The box of a task. Its source is the `[ ]`.
    Task,
    /// Bullets, numbers and the frame of a table, which the source does not contain as text.
    Synthetic,
}

/// Characters on screen that come from one place in the source.
#[derive(Clone, Debug)]
pub(super) struct Run {
    pub at: usize,
    pub len: usize,
    pub source: Range<usize>,
    /// The source holds the same characters. Otherwise the run is replaced as a whole.
    pub verbatim: bool,
    pub style: u8,
    /// The innermost emphasis or link around the run.
    pub span: Option<usize>,
    pub kind: RunKind,
}

impl Run {
    pub fn end(&self) -> usize {
        self.at + self.len
    }
}

#[derive(Clone, Debug)]
pub(super) struct Span {
    pub style: u8,
    pub source: Range<usize>,
    /// Between the opening and the closing marks.
    pub inner: Range<usize>,
    pub parent: Option<usize>,
    /// The address of a link.
    pub url: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum LeafKind {
    Paragraph,
    Heading(u8),
    Code,
    Cell { column: usize, columns: usize },
    /// Raw HTML, a rule or the bullet of an item without text of its own. Not edited here.
    Fixed,
}

/// A paragraph on screen whose text can be edited.
#[derive(Clone, Debug)]
pub(super) struct Leaf {
    pub kind: LeafKind,
    /// The text without the bullet in front of it.
    pub text: Range<usize>,
    /// The bytes the text and its marks come from.
    pub inline: Range<usize>,
    /// The bytes of the block: with the `#` of a heading and the fences of code.
    pub block: Range<usize>,
    pub container: Option<usize>,
    /// The first paragraph of its list item.
    pub first: bool,
    /// What has to surround the first text of an empty leaf.
    pub wrap: [&'static str; 2],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ContainerKind {
    Quote,
    Bullet,
    Number,
}

#[derive(Clone, Debug)]
pub(super) struct Container {
    pub kind: ContainerKind,
    pub source: Range<usize>,
    pub parent: Option<usize>,
    /// The `[ ]` of a task.
    pub task: Option<Range<usize>>,
}

#[derive(Clone, Default)]
pub(super) struct Frame {
    pub rtf: String,
    pub images: Vec<ImageMark>,
    /// The characters as the control stores them.
    pub text: Vec<u16>,
    pub runs: Vec<Run>,
    pub spans: Vec<Span>,
    pub leaves: Vec<Leaf>,
    pub containers: Vec<Container>,
    /// The addresses of links that are written apart from them, which are not shown.
    pub definitions: Vec<Range<usize>>,
    /// Where text that is not in the source yet will go.
    pub pending: Option<usize>,
}

/// Text that is on screen but not yet in the source.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct Pending {
    pub at: usize,
    pub before: String,
    pub after: String,
    /// How much of `before` is the marks of a new list item.
    pub marker: usize,
}

/// What a frame shows apart from the source itself.
pub(super) struct Look<'a> {
    pub width: i32,
    pub palette: Palette,
    /// Whether the image of this address can be drawn. Otherwise its caption is shown.
    pub image: &'a dyn Fn(&str) -> bool,
    /// Spaces before this place in the source are shown although Markdown drops them.
    pub tail: Option<usize>,
    pub pending: Option<&'a Pending>,
}

pub(super) fn document(source: &str, look: &Look) -> Frame {
    let mut holder = '\u{e010}';
    let patched = look.pending.map(|pending| {
        while source.contains(holder) {
            holder = char::from_u32(u32::from(holder) + 1).unwrap_or('\u{e010}');
        }
        let (head, rest) = source.split_at(pending.at);
        [head, &pending.before, holder.encode_utf8(&mut [0; 4]), &pending.after, rest].concat()
    });
    let mut writer = Writer {
        source: patched.as_deref().unwrap_or(source),
        look,
        holder: look.pending.map(|_| holder),
        frame: Frame::default(),
        containers: Vec::new(),
        lists: Vec::new(),
        spans: Vec::new(),
        markers: Vec::new(),
        open: None,
        inline_end: 0,
        after_break: false,
        table: Table::default(),
        code: String::new(),
    };
    writer.start();
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut events = Parser::new_ext(writer.source, options).into_offset_iter();
    while let Some((event, range)) = events.next() {
        if let Event::Start(Tag::Image { dest_url, .. }) = event {
            let mut alternate = String::new();
            let mut depth = 1;
            for (event, _) in events.by_ref() {
                match event {
                    Event::Start(Tag::Image { .. }) => depth += 1,
                    Event::End(TagEnd::Image) => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    Event::Text(value) | Event::Code(value) => alternate.push_str(&value),
                    _ => {}
                }
            }
            writer.image(dest_url.into_string(), alternate, range);
        } else {
            writer.event(event, range);
        }
    }
    let mut frame = writer.finish();
    frame.definitions = events.reference_definitions().iter().map(|(_, definition)| definition.span.clone()).collect();
    frame.definitions.sort_by_key(|definition| definition.start);
    if let Some(pending) = look.pending {
        let added = pending.before.len() + holder.len_utf8() + pending.after.len();
        let place = |offset: &mut usize| {
            *offset = if *offset <= pending.at { *offset } else { (*offset - pending.at).saturating_sub(added) + pending.at };
        };
        let shift = |range: &mut Range<usize>| {
            place(&mut range.start);
            place(&mut range.end);
        };
        frame.runs.iter_mut().for_each(|run| shift(&mut run.source));
        for span in &mut frame.spans {
            shift(&mut span.source);
            shift(&mut span.inner);
        }
        for leaf in &mut frame.leaves {
            shift(&mut leaf.inline);
            shift(&mut leaf.block);
        }
        frame.definitions.iter_mut().for_each(shift);
        for container in &mut frame.containers {
            shift(&mut container.source);
            container.task.as_mut().map(shift);
        }
    }
    frame
}

struct OpenLeaf {
    kind: LeafKind,
    start: usize,
    block: Range<usize>,
    inline: Option<usize>,
    first: bool,
}

struct Writer<'a> {
    source: &'a str,
    look: &'a Look<'a>,
    holder: Option<char>,
    frame: Frame,
    containers: Vec<usize>,
    lists: Vec<Option<u64>>,
    spans: Vec<usize>,
    /// Bullets that wait for the first text of their item, with the source of a task box.
    markers: Vec<(String, Option<Range<usize>>)>,
    open: Option<OpenLeaf>,
    /// End of the last inline element of the open leaf.
    inline_end: usize,
    /// The last run is a line break, whose source ends where the next element starts.
    after_break: bool,
    table: Table,
    code: String,
}

impl Writer<'_> {
    fn start(&mut self) {
        let palette = self.look.palette;
        let out = &mut self.frame.rtf;
        out.push_str(r"{\rtf1\ansi\uc1\deff0{\fonttbl{\f0 Segoe UI;}{\f1 Consolas;}}{\colortbl;");
        for color in [palette.text, palette.accent, palette.border, palette.control, palette.muted] {
            let _ = write!(out, r"\red{}\green{}\blue{};", color & 255, color >> 8 & 255, color >> 16 & 255);
        }
        out.push_str(r"}\fs22\cf1 ");
    }

    fn finish(mut self) -> Frame {
        self.close();
        // The control ends the last paragraph itself.
        if self.frame.text.last() == Some(&PARAGRAPH) {
            self.frame.text.pop();
        }
        self.frame.rtf.push('}');
        self.frame
    }

    fn event(&mut self, event: Event, range: Range<usize>) {
        match event {
            Event::Start(Tag::Paragraph) => self.open(LeafKind::Paragraph, range),
            Event::Start(Tag::Heading { level, .. }) => {
                self.open(LeafKind::Heading(level as u8), range);
                let size = match level {
                    HeadingLevel::H1 => 48,
                    HeadingLevel::H2 => 38,
                    HeadingLevel::H3 => 32,
                    HeadingLevel::H4 => 28,
                    HeadingLevel::H5 => 24,
                    HeadingLevel::H6 => 22,
                };
                let _ = write!(self.frame.rtf, r"{{\b\fs{size} ");
            }
            Event::End(TagEnd::Paragraph | TagEnd::Heading(_)) => self.close(),
            Event::Start(Tag::Strong) => self.span(BOLD, r"{\b ", range),
            Event::Start(Tag::Emphasis) => self.span(ITALIC, r"{\i ", range),
            Event::Start(Tag::Strikethrough) => self.span(STRIKE, r"{\strike ", range),
            Event::Start(Tag::Link { dest_url, .. }) => {
                self.span(LINK, r"{\cf2\ul ", range);
                if let Some(span) = self.frame.spans.last_mut() {
                    span.url = dest_url.into_string();
                }
            }
            Event::End(TagEnd::Strong | TagEnd::Emphasis | TagEnd::Strikethrough | TagEnd::Link) => {
                self.spans.pop();
                self.inline_end = range.end;
                self.frame.rtf.push('}');
            }
            Event::Start(Tag::CodeBlock(_)) => {
                self.open(LeafKind::Code, range);
                self.frame.rtf.push_str(r"{\f1\highlight4 ");
            }
            Event::End(TagEnd::CodeBlock) => self.close(),
            Event::Code(value) => {
                self.leaf(range.start);
                self.frame.rtf.push_str(r"{\f1\highlight4 ");
                let raw = &self.source[range.clone()];
                let fence = raw.bytes().take_while(|&byte| byte == b'`').count();
                let inner = range.start + fence..range.end - fence;
                let content = raw[fence..raw.len() - fence].find(&*value).filter(|_| !value.contains(['\n', '\r']));
                self.frame.spans.push(Span {
                    style: CODE,
                    source: range.clone(),
                    inner: inner.clone(),
                    parent: self.spans.last().copied(),
                    url: String::new(),
                });
                self.spans.push(self.frame.spans.len() - 1);
                let place = content.map_or(inner.clone(), |at| inner.start + at..inner.start + at + value.len());
                self.text(&value, place, content.is_some());
                self.spans.pop();
                self.inline_end = range.end;
                self.frame.rtf.push('}');
            }
            Event::Start(Tag::BlockQuote(_)) => self.contain(ContainerKind::Quote, range),
            Event::End(TagEnd::BlockQuote(_)) => {
                self.close();
                self.containers.pop();
            }
            Event::Start(Tag::List(start)) => {
                self.close();
                self.lists.push(start);
            }
            Event::End(TagEnd::List(_)) => {
                self.lists.pop();
            }
            Event::Start(Tag::Item) => {
                self.close();
                let (kind, marker) = if let Some(Some(number)) = self.lists.last_mut() {
                    let marker = format!("{number}. ");
                    *number = number.saturating_add(1);
                    (ContainerKind::Number, marker)
                } else {
                    (ContainerKind::Bullet, "\u{2022} ".to_owned())
                };
                self.contain(kind, range);
                self.markers.push((marker, None));
            }
            Event::End(TagEnd::Item) => {
                self.close();
                if !self.markers.is_empty() {
                    let (start, wrap) = self.item_text(range.clone());
                    self.open(LeafKind::Paragraph, start..start);
                    self.close();
                    if let Some(leaf) = self.frame.leaves.last_mut() {
                        leaf.wrap = wrap;
                    }
                }
                self.containers.pop();
            }
            Event::TaskListMarker(checked) => {
                if let Some(&item) = self.containers.last() {
                    self.frame.containers[item].task = Some(range.clone());
                }
                let marker = if checked { "\u{2611} " } else { "\u{2610} " };
                if let Some(leaf) = &mut self.open {
                    // The paragraph of the item began before its box was read.
                    leaf.start += marker.encode_utf16().count();
                    self.marker(marker, Some(range));
                } else {
                    self.markers.push((marker.to_owned(), Some(range)));
                }
            }
            Event::Start(Tag::Table(columns)) => {
                self.fixed_marker(range.start);
                self.table = Table { columns, ..Table::default() };
            }
            Event::Start(Tag::TableHead) => self.start_row(true),
            Event::Start(Tag::TableRow) => self.start_row(false),
            Event::Start(Tag::TableCell) => {
                self.start_cell();
                self.open = Some(OpenLeaf {
                    kind: LeafKind::Cell { column: self.table.column, columns: self.table.columns.len() },
                    start: self.frame.text.len(),
                    block: range,
                    inline: None,
                    first: false,
                });
            }
            Event::End(TagEnd::TableCell) => {
                self.end_leaf();
                self.frame.rtf.push_str(r"}\cell ");
                self.synthetic(&[CELL_END]);
                self.table.column += 1;
            }
            Event::End(TagEnd::TableHead | TagEnd::TableRow) => {
                self.frame.rtf.push_str(r"\row ");
                self.synthetic(&[ROW_END, PARAGRAPH]);
            }
            Event::End(TagEnd::Table) => {
                self.frame.rtf.push_str(r"\pard\sa130\par ");
                self.synthetic(&[PARAGRAPH]);
            }
            Event::Rule => {
                self.fixed_marker(range.start);
                self.frame.rtf.push_str(r"\pard\sa120\brdrb\brdrs\brdrcf3\brdrw12 \par ");
                let at = self.frame.text.len();
                self.synthetic(&[PARAGRAPH]);
                self.fixed(at..at, range);
            }
            Event::SoftBreak => self.line_break(range, " "),
            Event::HardBreak => self.line_break(range, "\n"),
            Event::Start(Tag::HtmlBlock) => self.open(LeafKind::Fixed, range),
            Event::End(TagEnd::HtmlBlock) => self.close(),
            Event::InlineHtml(value) => {
                self.leaf(range.start);
                let at = self.frame.text.len();
                self.write(&value);
                self.push_run(at, self.frame.text.len() - at, range.clone(), false, RunKind::Html);
                self.inline_end = range.end;
            }
            Event::Text(value) | Event::Html(value) => self.inline_text(&value, range),
            _ => {}
        }
    }

    /// Where the text of an item starts that has none, and what the first text needs.
    fn item_text(&self, item: Range<usize>) -> (usize, [&'static str; 2]) {
        let line = self.source[item.clone()].lines().next().unwrap_or_default();
        let digits = line.bytes().take_while(u8::is_ascii_digit).count();
        let mut start = item.start + (digits + 1).min(line.len());
        if let Some(task) = self.containers.last().and_then(|&item| self.frame.containers[item].task.clone()) {
            start = task.end;
        }
        if self.source[start..].starts_with([' ', '\t']) { (start + 1, ["", ""]) } else { (start, [" ", ""]) }
    }

    fn contain(&mut self, kind: ContainerKind, source: Range<usize>) {
        self.close();
        self.frame.containers.push(Container { kind, source, parent: self.containers.last().copied(), task: None });
        self.containers.push(self.frame.containers.len() - 1);
    }

    /// Paragraph properties from the lists and quotes around it.
    fn open(&mut self, kind: LeafKind, block: Range<usize>) {
        self.close();
        let quotes = self.containers.iter().filter(|&&index| self.frame.containers[index].kind == ContainerKind::Quote).count() as i32;
        let lists = self.lists.len() as i32;
        let first = !self.markers.is_empty();
        let code = kind == LeafKind::Code;
        let left = quotes * 260 + lists * 300 + if code { 160 } else { 0 };
        let out = &mut self.frame.rtf;
        out.push_str(r"\pard");
        if left > 0 {
            let _ = write!(out, r"\li{left}");
        }
        if first {
            out.push_str(r"\fi-240");
        }
        if quotes > 0 || code {
            let _ = write!(out, r"\ri{}", if code { 160 } else { 120 });
        }
        out.push_str(match kind {
            LeafKind::Heading(_) => r"\sb200\sa120 ",
            LeafKind::Code => r"\sb90\sa90 ",
            _ if lists > 0 => r"\sa45 ",
            _ => r"\sa130 ",
        });
        out.push_str(if quotes > 0 { r"{\cf5 " } else { "{" });
        for (marker, task) in std::mem::take(&mut self.markers) {
            self.marker(&marker, task);
        }
        self.inline_end = block.start;
        self.after_break = false;
        self.open = Some(OpenLeaf { kind, start: self.frame.text.len(), block, inline: None, first });
    }

    fn marker(&mut self, marker: &str, task: Option<Range<usize>>) {
        let at = self.frame.text.len();
        self.write(marker);
        self.frame.runs.push(Run {
            at,
            len: self.frame.text.len() - at,
            source: task.clone().unwrap_or_default(),
            verbatim: false,
            style: 0,
            span: None,
            kind: if task.is_some() { RunKind::Task } else { RunKind::Synthetic },
        });
    }

    /// An item that starts with a table or a rule shows its bullet on a line of its own.
    fn fixed_marker(&mut self, at: usize) {
        self.close();
        if !self.markers.is_empty() {
            self.open(LeafKind::Fixed, at..at);
            self.close();
        }
    }

    fn fixed(&mut self, text: Range<usize>, source: Range<usize>) {
        self.frame.leaves.push(Leaf {
            kind: LeafKind::Fixed,
            text,
            inline: source.clone(),
            block: source,
            container: self.containers.last().copied(),
            first: false,
            wrap: ["", ""],
        });
    }

    /// The leaf that inline text belongs to. A tight list item does not announce one.
    fn leaf(&mut self, start: usize) {
        if self.open.is_none() {
            self.open(LeafKind::Paragraph, start..start);
        }
        // A line break reaches up to what follows it.
        if std::mem::take(&mut self.after_break)
            && let Some(run) = self.frame.runs.last_mut()
        {
            run.source.end = run.source.end.max(start);
        }
        if let Some(leaf) = &mut self.open
            && leaf.inline.is_none()
        {
            leaf.inline = Some(start);
        }
        for &span in &self.spans {
            let inner = &mut self.frame.spans[span].inner;
            if inner.start == usize::MAX {
                inner.start = start;
            }
        }
    }

    fn close(&mut self) {
        if self.open.as_ref().is_some_and(|leaf| matches!(leaf.kind, LeafKind::Heading(_) | LeafKind::Code)) {
            self.end_leaf();
            self.frame.rtf.push('}');
        } else if self.open.is_some() {
            self.end_leaf();
        } else {
            return;
        }
        self.frame.rtf.push_str(r"}\par ");
        self.synthetic(&[PARAGRAPH]);
    }

    fn end_leaf(&mut self) {
        let Some(leaf) = &self.open else { return };
        if matches!(leaf.kind, LeafKind::Code | LeafKind::Fixed) {
            self.write_code();
        } else {
            self.show_tail();
        }
        let Some(leaf) = self.open.take() else { return };
        let mut wrap = ["", ""];
        let inline = match leaf.inline {
            Some(start) => start..self.inline_end.max(start),
            None => {
                let (start, needed) = self.empty_text(leaf.kind, &leaf.block);
                wrap = needed;
                start..start
            }
        };
        let block = leaf.block.start.min(inline.start)..leaf.block.end.max(inline.end);
        self.frame.leaves.push(Leaf {
            kind: leaf.kind,
            text: leaf.start..self.frame.text.len(),
            inline,
            block,
            container: self.containers.last().copied(),
            first: leaf.first,
            wrap,
        });
    }

    /// Where the first text of an empty heading, cell or code block goes.
    fn empty_text(&self, kind: LeafKind, block: &Range<usize>) -> (usize, [&'static str; 2]) {
        let raw = &self.source[block.clone()];
        match kind {
            LeafKind::Heading(_) => {
                let marks = block.start + raw.bytes().take_while(|&byte| byte == b'#').count();
                if self.source[marks..].starts_with([' ', '\t']) { (marks + 1, ["", ""]) } else { (marks, [" ", ""]) }
            }
            LeafKind::Cell { .. } => {
                let bar = usize::from(raw.starts_with('|'));
                let space = usize::from(raw[bar..].starts_with(' '));
                (block.start + bar + space, ["", ""])
            }
            LeafKind::Code => match raw.find('\n').or_else(|| raw.find('\r')) {
                Some(end) => (block.start + end + 1, ["", "\n"]),
                None => (block.end, ["\n", ""]),
            },
            _ => (block.start, ["", ""]),
        }
    }

    fn span(&mut self, style: u8, rtf: &str, source: Range<usize>) {
        self.leaf(source.start);
        self.frame.rtf.push_str(rtf);
        self.frame.spans.push(Span {
            style,
            inner: usize::MAX..source.start,
            source,
            parent: self.spans.last().copied(),
            url: String::new(),
        });
        self.spans.push(self.frame.spans.len() - 1);
    }

    /// Lines of code. The text itself is written when the block ends, without its last line end.
    fn code_text(&mut self, value: &str, range: Range<usize>) {
        self.code.push_str(value);
        let mut place = range.start;
        for line in value.split_inclusive('\n') {
            let text = line.strip_suffix('\n').unwrap_or(line);
            if !text.is_empty() {
                self.leaf(place);
                let source = place..(place + text.len()).min(range.end);
                let verbatim = self.source.get(source.clone()) == Some(text);
                let at = self.frame.text.len();
                self.count(text);
                self.push_run(at, self.frame.text.len() - at, source.clone(), verbatim, RunKind::Text);
                place = source.end;
                self.inline_end = place;
            }
            if text.len() < line.len() {
                // The line end of a CRLF file is one character on screen.
                if place > 0 && self.source.as_bytes().get(place) == Some(&b'\n') && self.source.as_bytes()[place - 1] == b'\r' {
                    place -= 1;
                }
                self.leaf(place);
                let end = place + if self.source[place..].starts_with("\r\n") { 2 } else { usize::from(self.source[place..].starts_with(['\n', '\r'])) };
                let at = self.frame.text.len();
                self.frame.text.push(LINE);
                self.push_run(at, 1, place..end, false, RunKind::Break);
                self.after_break = true;
                place = end;
                self.inline_end = end;
            }
        }
    }

    fn inline_text(&mut self, value: &str, mut range: Range<usize>) {
        let code = self.open.as_ref().is_some_and(|leaf| matches!(leaf.kind, LeafKind::Code | LeafKind::Fixed));
        if code {
            self.code_text(value, range);
            return;
        }
        if let Some(holder) = self.holder
            && let Some(at) = value.find(holder)
        {
            let middle = range.start + at;
            if at > 0 {
                self.inline_text(&value[..at], range.start..middle);
            }
            self.leaf(middle);
            self.frame.pending = Some(self.frame.text.len());
            self.inline_end = middle + holder.len_utf8();
            let rest = &value[at + holder.len_utf8()..];
            if !rest.is_empty() {
                self.inline_text(rest, middle + holder.len_utf8()..range.end);
            }
            return;
        }
        // The backslash of an escaped character belongs to it.
        let escaped = range.start > 0
            && self.source.as_bytes()[range.start - 1] == b'\\'
            && range.start > self.inline_end
            && value.starts_with(|first: char| first.is_ascii_punctuation());
        if escaped {
            self.leaf(range.start - 1);
            self.text(&value[..1], range.start - 1..range.start + 1, false);
            self.inline_end = range.start + 1;
            if value.len() == 1 {
                return;
            }
            range.start += 1;
        }
        let value = &value[usize::from(escaped)..];
        self.leaf(range.start);
        let verbatim = self.source.get(range.clone()) == Some(value) && !value.contains('\r');
        self.text(value, range.clone(), verbatim);
        self.inline_end = range.end;
    }

    fn line_break(&mut self, range: Range<usize>, shown: &str) {
        self.show_tail();
        let start = self.inline_end.min(range.start);
        self.leaf(start);
        let at = self.frame.text.len();
        self.write(shown);
        self.push_run(at, 1, start..range.end, false, RunKind::Break);
        self.after_break = true;
        self.inline_end = range.end;
    }

    /// Shows the spaces that were typed at the end of a line.
    fn show_tail(&mut self) {
        let Some(tail) = self.look.tail.filter(|&tail| tail > self.inline_end && tail <= self.source.len()) else { return };
        let start = self.inline_end;
        if !self.open.as_ref().is_some_and(|leaf| leaf.inline.is_some()) || !self.source.is_char_boundary(tail) {
            return;
        }
        let spaces = &self.source[start..tail];
        if spaces.bytes().all(|byte| matches!(byte, b' ' | b'\t')) {
            self.text(spaces, start..tail, true);
            self.inline_end = tail;
        }
    }

    fn image(&mut self, url: String, alternate: String, range: Range<usize>) {
        self.leaf(range.start);
        let at = self.frame.text.len();
        if self.frame.images.len() < super::images::MAX_IMAGES && (self.look.image)(&url) {
            // One character holds the place until the image itself is inserted.
            let _ = write!(self.frame.rtf, r"\u{}?", OBJECT as i16);
            self.frame.text.push(OBJECT);
        } else if alternate.is_empty() {
            self.write("Image");
        } else {
            self.write(&format!("[{alternate}]"));
        }
        self.push_run(at, self.frame.text.len() - at, range.clone(), false, RunKind::Image);
        self.frame.images.push(ImageMark { at, url, alternate });
        self.inline_end = range.end;
    }

    fn text(&mut self, value: &str, source: Range<usize>, verbatim: bool) {
        let at = self.frame.text.len();
        self.write(value);
        self.push_run(at, self.frame.text.len() - at, source, verbatim, RunKind::Text);
    }

    fn push_run(&mut self, at: usize, len: usize, source: Range<usize>, verbatim: bool, kind: RunKind) {
        let style = self.spans.iter().fold(0, |style, &span| style | self.frame.spans[span].style);
        for &span in &self.spans {
            let inner = &mut self.frame.spans[span].inner;
            inner.start = inner.start.min(source.start);
            inner.end = inner.end.max(source.end);
        }
        // Nested marks belong to the text of the span around them.
        for pair in self.spans.windows(2).rev() {
            let child = self.frame.spans[pair[1]].source.clone();
            let inner = &mut self.frame.spans[pair[0]].inner;
            inner.start = inner.start.min(child.start);
            inner.end = inner.end.max(child.end);
        }
        if len > 0 {
            self.frame.runs.push(Run { at, len, source, verbatim, style, span: self.spans.last().copied(), kind });
        }
    }

    fn synthetic(&mut self, units: &[u16]) {
        self.frame.text.extend_from_slice(units);
    }

    /// Adds the characters to the map only.
    fn count(&mut self, value: &str) {
        self.frame.text.extend(value.encode_utf16().map(|unit| if unit == 10 { LINE } else { unit }));
    }

    fn write(&mut self, value: &str) {
        for unit in value.encode_utf16().filter(|&unit| unit != 13) {
            self.frame.text.push(if unit == 10 { LINE } else { unit });
            rtf_unit(&mut self.frame.rtf, unit);
        }
    }

    /// Writes the lines of a code block, whose last line end is not a line of its own.
    fn write_code(&mut self) {
        let mut code = std::mem::take(&mut self.code);
        if code.ends_with('\n') {
            code.pop();
            self.frame.text.pop();
            if let Some(run) = self.frame.runs.pop_if(|run| run.kind == RunKind::Break) {
                self.inline_end = run.source.start;
                self.after_break = false;
            }
        }
        for unit in code.encode_utf16() {
            rtf_unit(&mut self.frame.rtf, unit);
        }
    }
}

#[derive(Default)]
struct Table {
    columns: Vec<Alignment>,
    column: usize,
    header: bool,
}

impl Writer<'_> {
    fn start_row(&mut self, header: bool) {
        self.table.header = header;
        self.table.column = 0;
        let columns = self.table.columns.len();
        let width = (self.look.width / columns.max(1) as i32).max(360);
        let out = &mut self.frame.rtf;
        out.push_str(r"\trowd\trgaph90\trleft0");
        for column in 1..=columns as i32 {
            for edge in ["t", "l", "b", "r"] {
                let _ = write!(out, r"\clbrdr{edge}\brdrs\brdrw12\brdrcf3");
            }
            if header {
                out.push_str(r"\clcbpat4");
            }
            let _ = write!(out, r"\cellx{}", column * width);
        }
        out.push(' ');
        self.synthetic(&[ROW_START, PARAGRAPH]);
    }

    fn start_cell(&mut self) {
        let out = &mut self.frame.rtf;
        out.push_str(r"\pard\intbl\sa80\sb80");
        out.push_str(match self.table.columns.get(self.table.column) {
            Some(Alignment::Center) => r"\qc {",
            Some(Alignment::Right) => r"\qr {",
            _ => r"\ql {",
        });
        if self.table.header {
            out.push_str(r"\b ");
        }
    }
}

pub(super) fn rtf_unit(out: &mut String, unit: u16) {
    match unit {
        10 => out.push_str(r"\line "),
        9 => out.push_str(r"\tab "),
        92 | 123 | 125 => {
            out.push('\\');
            out.push(char::from(unit as u8));
        }
        32..=126 => out.push(char::from(unit as u8)),
        _ => {
            let _ = write!(out, r"\u{}?", unit as i16);
        }
    }
}
