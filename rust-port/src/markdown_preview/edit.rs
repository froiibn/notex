//! Edits of the rendered text, carried out in the Markdown source.
//!
//! Every edit changes as little of the source as it can: a typed character is one inserted
//! character. A change is rendered again before it is accepted. When the result does not show
//! what was typed, the character is escaped, or the marks of that one paragraph are written anew.
use std::{collections::HashSet, ops::Range, rc::Rc};

use super::render::{self, *};
use crate::workbench::Palette;

#[derive(Clone, PartialEq)]
pub(super) struct Settings {
    pub eol: &'static str,
    pub width: i32,
    pub palette: Palette,
    /// Addresses of the images that can be drawn.
    pub images: Rc<HashSet<String>>,
}

#[derive(Clone)]
pub(super) struct Model {
    pub source: String,
    pub frame: Frame,
    pub settings: Settings,
    pending: Option<Pending>,
    tail: Option<usize>,
}

/// The document after an edit, and the selection in it.
pub(super) struct Change {
    pub model: Model,
    pub selection: Range<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum List {
    Bullet,
    Number,
    Task,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Key {
    Enter,
    /// A line end inside the paragraph.
    Line,
    /// A paragraph below the table or code.
    Below,
    Backspace,
    BackspaceWord,
    Delete,
    DeleteWord,
    Tab,
    BackTab,
}

/// What the selection is, for the buttons.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Format {
    pub style: u8,
    pub heading: u8,
    pub list: Option<List>,
    pub editable: bool,
}

/// A part of a paragraph while its marks are written anew.
#[derive(Clone, Debug)]
struct Piece {
    text: String,
    /// The bytes in the source, as long as they mean the same.
    raw: Option<String>,
    style: u8,
    link: Option<Link>,
}

/// The marks around the text of a link.
#[derive(Clone, Debug, PartialEq)]
struct Link {
    open: String,
    close: String,
    /// `<address>` and `[name]` are links only with this text.
    text: Option<String>,
    /// What ends the link when it is written as `[text]`.
    full: String,
}

impl Link {
    fn new(url: &str) -> Self {
        let close = link_end(url);
        Self { open: "[".to_owned(), full: close.clone(), close, text: None }
    }
}

impl Model {
    pub fn new(source: String, settings: Settings) -> Self {
        let mut model = Self::build(source, settings, None, None);
        // A document without a paragraph to type in gets one.
        if !model.frame.leaves.iter().any(|leaf| leaf.kind != LeafKind::Fixed) {
            let before = if model.source.trim().is_empty() { String::new() } else { model.settings.eol.repeat(2) };
            let at = model.source.len();
            model = Self::build(model.source, model.settings, Some(Pending { at, before, after: String::new(), marker: 0 }), None);
        }
        model
    }

    /// The document as it is, for reading.
    pub fn view(source: String, settings: Settings) -> Self {
        Self::build(source, settings, None, None)
    }

    /// Shows these images instead of their captions.
    pub fn show_images(&mut self, images: &HashSet<String>) {
        if *self.settings.images != *images {
            self.settings.images = Rc::new(images.clone());
            *self = Self::build(std::mem::take(&mut self.source), self.settings.clone(), self.pending.take(), self.tail);
        }
    }

    fn build(source: String, settings: Settings, pending: Option<Pending>, tail: Option<usize>) -> Self {
        let frame = render::document(&source, &Look {
            width: settings.width,
            palette: settings.palette,
            image: &|url| settings.images.contains(url),
            tail,
            pending: pending.as_ref(),
        });
        Self { source, frame, settings, pending, tail }
    }

    /// The same document without the paragraph that has no text yet.
    pub fn settled(&self) -> Option<Self> {
        (self.pending.is_some() || self.tail.is_some()).then(|| Self::new(self.source.clone(), self.settings.clone()))
    }

    pub fn pending(&self) -> Option<usize> {
        self.frame.pending
    }

    fn with(&self, source: String, tail: Option<usize>) -> Self {
        Self::build(source, self.settings.clone(), None, tail)
    }

    /// The same document with the selection somewhere else.
    pub fn moved(&self, selection: Range<usize>) -> Change {
        let model = Self::build(self.source.clone(), self.settings.clone(), self.pending.clone(), self.tail);
        Change { model, selection }
    }

    fn with_pending(&self, source: String, pending: Pending) -> Option<Change> {
        let model = Self::build(source, self.settings.clone(), Some(pending), None);
        let caret = model.frame.pending?;
        Some(Change { model, selection: caret..caret })
    }

    // Places

    pub fn leaf_at(&self, at: usize) -> Option<usize> {
        let next = self.frame.leaves.partition_point(|leaf| leaf.text.end < at);
        self.frame.leaves.get(next).filter(|leaf| leaf.text.start <= at && leaf.kind != LeafKind::Fixed).map(|_| next)
    }

    /// The nearest place where text can be typed.
    pub fn snap(&self, at: usize, forward: bool) -> usize {
        if self.leaf_at(at).is_some() {
            return at;
        }
        let editable = |leaf: &&Leaf| leaf.kind != LeafKind::Fixed;
        let next = self.frame.leaves.iter().filter(editable).find(|leaf| leaf.text.start > at).map(|leaf| leaf.text.start);
        let previous = self.frame.leaves.iter().rev().filter(editable).find(|leaf| leaf.text.end < at).map(|leaf| leaf.text.end);
        if forward { next.or(previous) } else { previous.or(next) }.unwrap_or(at)
    }

    fn unit_offset(&self, run: &Run, units: usize) -> usize {
        let mut count = 0;
        for (offset, character) in self.source[run.source.clone()].char_indices() {
            if count >= units {
                return run.source.start + offset;
            }
            count += character.len_utf16();
        }
        run.source.end
    }

    /// Where text typed at `at` goes in the source: inside an emphasis it follows, but
    /// outside a link or code it follows.
    pub fn source_at(&self, at: usize) -> usize {
        let Some(leaf) = self.leaf_at(at).map(|leaf| &self.frame.leaves[leaf]) else {
            return self.source.len();
        };
        if at <= leaf.text.start {
            return leaf.inline.start;
        }
        let index = self.frame.runs.partition_point(|run| run.end() < at);
        let Some(run) = self.frame.runs.get(index).filter(|run| run.at < at) else {
            return leaf.inline.end;
        };
        if at < run.end() {
            return if run.verbatim { self.unit_offset(run, at - run.at) } else { run.source.start };
        }
        let mut offset = run.source.end;
        let mut span = run.span;
        let next = self.frame.runs.get(index + 1).filter(|next| next.at == at);
        while let Some(index) = span {
            let around = &self.frame.spans[index];
            let continues = next.is_some_and(|next| next.source.start >= around.inner.start && next.source.end <= around.source.end);
            if around.style & (LINK | CODE) != 0 && !continues {
                offset = around.source.end;
            }
            span = around.parent;
        }
        offset
    }

    /// The place between the text before and after `at`, with the marks around either one.
    fn cut_at(&self, at: usize) -> usize {
        let mut offset = self.source_at(at);
        let index = self.frame.runs.partition_point(|run| run.end() < at);
        let Some(run) = self.frame.runs.get(index).filter(|run| run.end() == at) else { return offset };
        let next = self.frame.runs.get(index + 1);
        let mut span = run.span;
        while let Some(index) = span {
            let around = &self.frame.spans[index];
            if next.is_none_or(|next| next.source.start >= around.source.end) {
                offset = offset.max(around.source.end);
            }
            span = around.parent;
        }
        offset
    }

    /// Where a place in the source is on screen.
    pub fn display_at(&self, offset: usize) -> usize {
        let runs = self.frame.runs.iter().filter(|run| run.kind != RunKind::Synthetic && run.kind != RunKind::Task);
        let mut best = None;
        for run in runs {
            if run.source.start <= offset && offset <= run.source.end {
                let at = if offset == run.source.end {
                    run.end()
                } else if run.verbatim {
                    run.at + self.source[run.source.start..offset].encode_utf16().count()
                } else {
                    run.at
                };
                return at;
            }
            if run.source.end < offset {
                best = Some((run.source.end, run.end()));
            }
        }
        // Between two runs: an empty paragraph or the marks around some text.
        let leaf = self.frame.leaves.iter().filter(|leaf| leaf.kind != LeafKind::Fixed)
            .find(|leaf| leaf.inline.start <= offset && offset <= leaf.inline.end.max(leaf.block.end));
        match (leaf, best) {
            (Some(leaf), Some((source, at))) if source >= leaf.inline.start => at.clamp(leaf.text.start, leaf.text.end),
            (Some(leaf), _) => leaf.text.start,
            (None, Some((_, at))) => self.snap(at, false),
            (None, None) => self.snap(0, true),
        }
    }

    // Typing and deleting

    /// A character from the keyboard.
    pub fn input(&self, range: Range<usize>, text: &str, style: Option<u8>) -> Option<Change> {
        if range.is_empty()
            && matches!(text, " " | "`")
            && let Some(change) = self.block_shortcut(range.start, text)
        {
            return Some(change);
        }
        self.type_text(range, text, style)
    }

    pub fn key(&self, key: Key, range: Range<usize>) -> Option<Change> {
        let at = self.place(range.clone()).start;
        let leaf = &self.frame.leaves[self.leaf_at(at)?];
        let cell = matches!(leaf.kind, LeafKind::Cell { .. });
        let go = |at: usize| Some(self.moved(at..at));
        match key {
            Key::Enter if cell => self.next_cell(at, 1, true).map_or_else(|| self.after_block(at), go),
            Key::Enter => self.enter(range),
            Key::Line => self.new_line(range),
            Key::Below => self.after_block(at),
            Key::Tab if cell => self.next_cell(at, 1, false).map_or_else(|| self.after_block(at), go),
            Key::BackTab if cell => self.next_cell(at, -1, false).and_then(go),
            Key::Tab if leaf.kind == LeafKind::Code => self.type_text(range, "    ", None),
            Key::Tab => self.indent(at),
            Key::BackTab => self.outdent(at),
            _ if !range.is_empty() => self.type_text(range, "", None),
            Key::Backspace | Key::BackspaceWord if at == leaf.text.start => self.backspace_at_start(at),
            Key::Delete | Key::DeleteWord if at == leaf.text.end => self.delete_at_end(at),
            Key::Backspace => self.type_text(self.step(leaf, at, false)..at, "", None),
            Key::Delete => self.type_text(at..self.step(leaf, at, true), "", None),
            Key::BackspaceWord => self.type_text(self.word_step(leaf, at, false)..at, "", None),
            Key::DeleteWord => self.type_text(at..self.word_step(leaf, at, true), "", None),
        }
    }

    /// The next place for the caret inside a paragraph, past a whole character.
    fn step(&self, leaf: &Leaf, at: usize, forward: bool) -> usize {
        let text = &self.frame.text;
        let mut to = at;
        loop {
            if to == if forward { leaf.text.end } else { leaf.text.start } {
                return to;
            }
            to = if forward { to + 1 } else { to - 1 };
            // The second half of a pair, joined and combining characters belong to the one before.
            let joined = to < leaf.text.end && matches!(text[to], 0xdc00..=0xdfff | 0x200d | 0xfe00..=0xfe0f | 0x0300..=0x036f)
                || to > leaf.text.start && text[to - 1] == 0x200d;
            if !joined {
                return to;
            }
        }
    }

    fn word_step(&self, leaf: &Leaf, at: usize, forward: bool) -> usize {
        let mut to = at;
        let class = |at: usize| match char::from_u32(self.frame.text[at].into()) {
            Some(character) if character.is_whitespace() => 0,
            Some(character) if !character.is_alphanumeric() && character != '_' => 1,
            _ => 2,
        };
        let more = |to: usize| if forward { to < leaf.text.end } else { to > leaf.text.start };
        let near = |to: usize| class(if forward { to } else { to - 1 });
        let next = |to: usize| if forward { to + 1 } else { to - 1 };
        while !forward && more(to) && near(to) == 0 {
            to = next(to);
        }
        if more(to) {
            let kind = near(to);
            while more(to) && near(to) == kind {
                to = next(to);
            }
        }
        while forward && more(to) && near(to) == 0 {
            to = next(to);
        }
        to
    }

    fn kinds(&self) -> impl Iterator<Item = LeafKind> {
        self.frame.leaves.iter().map(|leaf| leaf.kind)
    }

    /// Whether `model` is this document with `expected` as its text and nothing else changed.
    fn fits(&self, model: &Self, expected: &[u16]) -> bool {
        model.frame.text == expected && self.kinds().eq(model.kinds())
    }

    fn unit_text(&self, range: Range<usize>) -> String {
        String::from_utf16_lossy(&self.frame.text[range])
    }

    fn leaf_runs(&self, leaf: &Leaf) -> impl Iterator<Item = &Run> {
        let first = self.frame.runs.partition_point(|run| run.at < leaf.text.start);
        self.frame.runs[first..].iter().take_while(|run| run.at < leaf.text.end)
    }

    /// The source with the text of `range`, inside one paragraph, replaced by `value`, and the
    /// place after it. Marks around the text stay.
    fn patch(&self, leaf: &Leaf, range: Range<usize>, value: &str) -> Option<(String, usize, isize)> {
        let source = &self.source;
        if let Some(pending) = self.pending.as_ref().filter(|_| self.frame.pending == Some(range.start) && range.is_empty()) {
            let (head, rest) = source.split_at(pending.at);
            let after = pending.at + pending.before.len() + value.len();
            let text = [head, &pending.before, value, &pending.after, rest].concat();
            let added = text.len() as isize - source.len() as isize;
            return Some((text, after, added));
        }
        if leaf.text.is_empty() {
            let [before, after] = leaf.wrap.map(|wrap| wrap.replace('\n', self.settings.eol));
            let at = leaf.inline.start;
            let text = [&source[..at], &before, value, &after, &source[at..]].concat();
            let added = text.len() as isize - source.len() as isize;
            return Some((text, at + before.len() + value.len(), added));
        }
        if range == leaf.text {
            let text = [&source[..leaf.inline.start], value, &source[leaf.inline.end..]].concat();
            let added = text.len() as isize - source.len() as isize;
            return Some((text, leaf.inline.start + value.len(), added));
        }
        let mut cuts = Vec::new();
        for run in self.leaf_runs(leaf).filter(|run| run.at < range.end && run.end() > range.start) {
            let (from, to) = (range.start.max(run.at), range.end.min(run.end()));
            if from == run.at && to == run.end() {
                cuts.push(run.source.clone());
            } else if run.verbatim {
                cuts.push(self.unit_offset(run, from - run.at)..self.unit_offset(run, to - run.at));
            } else {
                return None;
            }
        }
        let mut at = self.source_at(range.start);
        if range.is_empty() && self.leaf_runs(leaf).any(|run| !run.verbatim && run.at < range.start && range.start < run.end()) {
            return None;
        }
        if let Some(cut) = cuts.first() {
            at = at.min(cut.start);
        }
        let mut text = String::with_capacity(source.len() + value.len());
        text.push_str(&source[..at]);
        text.push_str(value);
        let mut from = at;
        for cut in cuts {
            text.push_str(&source[from..cut.start.max(from)]);
            from = cut.end.max(from);
        }
        text.push_str(&source[from..]);
        let added = text.len() as isize - source.len() as isize;
        Some((text, at + value.len(), added))
    }

    fn tail_after(&self, source: &str, after: usize, added: isize) -> Option<usize> {
        if source[..after].ends_with([' ', '\t']) {
            return Some(after);
        }
        let tail = self.tail?.checked_add_signed(added)?;
        (tail <= source.len() && source.is_char_boundary(tail)).then_some(tail)
    }

    /// Types `text` over the selection. `style` is set when the user switched a style on or
    /// off without a selection.
    pub fn type_text(&self, range: Range<usize>, text: &str, style: Option<u8>) -> Option<Change> {
        let range = self.place(range);
        let [first, last] = [range.start, range.end].map(|at| self.leaf_at(at));
        let (first, last) = (first?, last?);
        if first != last {
            return self.replace_across(first, last, range, text);
        }
        if range.is_empty() && text.is_empty() {
            return None;
        }
        let leaf = &self.frame.leaves[first];
        if let Some(style) = style.filter(|_| leaf.kind != LeafKind::Code) {
            let pieces = [Piece { text: text.to_owned(), raw: None, style, link: None }];
            if let Some(change) = self.rewrite(leaf, range.clone(), &pieces) {
                return Some(change);
            }
        }
        if range.is_empty()
            && let Some(change) = self.auto_format(leaf, range.start, text)
        {
            return Some(change);
        }
        let expected = self.expected(range.clone(), text);
        let caret = range.start + text.encode_utf16().count();
        let selection = caret..caret;
        let raw = self.patch(leaf, range.clone(), text);
        if let Some((source, after, added)) = &raw {
            let model = self.with(source.clone(), self.tail_after(source, *after, *added));
            if self.fits(&model, &expected) {
                return Some(Change { model, selection });
            }
        }
        if text.is_empty() && range == leaf.text && leaf.kind == LeafKind::Paragraph {
            let source = [&self.source[..leaf.inline.start], &self.source[leaf.inline.end..]].concat();
            return self.with_pending(source, Pending { at: leaf.inline.start, ..Pending::default() });
        }
        if let LeafKind::Heading(level) = leaf.kind
            && text.is_empty() && range == leaf.text
        {
            let source = [&self.source[..leaf.block.start], &"#".repeat(usize::from(level)), " ", &self.source[self.block_end(leaf)..]].concat();
            return Some(Change { model: self.with(source, None), selection: range.start..range.start });
        }
        if leaf.kind != LeafKind::Code {
            let escaped = escape_all(text);
            if escaped != text
                && let Some((source, after, added)) = self.patch(leaf, range.clone(), &escaped)
            {
                let model = self.with(source.clone(), self.tail_after(&source, after, added));
                if self.fits(&model, &expected) {
                    return Some(Change { model, selection });
                }
            }
            let inherited = Piece { text: text.to_owned(), raw: None, style: self.style_at(range.start), link: self.link_at(range.start) };
            if let Some(change) = self.rewrite(leaf, range.clone(), &[inherited]) {
                return Some(change);
            }
        }
        if let (LeafKind::Cell { .. }, Some((source, after, added))) = (leaf.kind, &raw) {
            // Without a text in it, the first or last cell needs the bars around the row.
            let (start, end) = (self.line_start(leaf.block.start), self.line_end(leaf.block.end).checked_add_signed(*added)?);
            let place = start + self.source[start..].len() - self.source[start..].trim_start_matches(['>', ' ', '\t']).len();
            let last = if source[..end].trim_end().ends_with('|') { " |" } else { "|" };
            let model = self.with([&source[..place], "|", &source[place..end], last, &source[end..]].concat(), None);
            if after >= &place && self.fits(&model, &expected) {
                return Some(Change { model, selection });
            }
        }
        if text.is_empty() && leaf.kind != LeafKind::Code {
            let wider = self.widen(leaf, range.clone());
            if wider != range {
                return self.type_text(wider, text, None);
            }
        }
        // A space that Markdown drops, for example at the start of a line.
        if text.trim().is_empty() && !text.is_empty() {
            return None;
        }
        let (source, after, added) = raw?;
        let model = self.with(source.clone(), self.tail_after(&source, after, added));
        let caret = model.display_at(after);
        Some(Change { model, selection: caret..caret })
    }

    /// Adds the spaces and line ends that cannot stay when `range` is taken out.
    fn widen(&self, leaf: &Leaf, mut range: Range<usize>) -> Range<usize> {
        let text = &self.frame.text;
        let blank = |at: usize| matches!(text[at], 9 | 32 | LINE);
        let line = |at: usize| self.frame.runs.iter().any(|run| run.kind == RunKind::Break && run.at == at);
        while range.start == leaf.text.start && range.end < leaf.text.end && blank(range.end) {
            range.end += 1;
        }
        while range.end == leaf.text.end && range.start > leaf.text.start && blank(range.start - 1) {
            range.start -= 1;
        }
        while range.start > leaf.text.start && range.end < leaf.text.end && blank(range.start - 1) && line(range.end) {
            range.start -= 1;
        }
        while range.start > leaf.text.start && range.end < leaf.text.end && line(range.start - 1) && blank(range.end) {
            range.end += 1;
        }
        range
    }

    fn expected(&self, range: Range<usize>, text: &str) -> Vec<u16> {
        let all = &self.frame.text;
        let typed = text.encode_utf16().map(|unit| if unit == 10 { LINE } else { unit });
        all[..range.start].iter().copied().chain(typed).chain(all[range.end..].iter().copied()).collect()
    }

    /// Writes the marks of one paragraph anew, with `middle` in place of `range`.
    fn rewrite(&self, leaf: &Leaf, range: Range<usize>, middle: &[Piece]) -> Option<Change> {
        if self.frame.pending == Some(range.start) && range.is_empty() || leaf.text.is_empty() {
            let text = emit(middle.to_vec(), "*", matches!(leaf.kind, LeafKind::Cell { .. }));
            let (source, after, added) = self.patch(leaf, range.clone(), &text)?;
            let model = self.with(source.clone(), self.tail_after(&source, after, added));
            let caret = range.start + middle.iter().map(|piece| piece.text.encode_utf16().count()).sum::<usize>();
            let expected = self.expected(range, &middle.iter().map(|piece| piece.text.as_str()).collect::<String>());
            return self.fits(&model, &expected).then_some(Change { model, selection: caret..caret });
        }
        let typed: String = middle.iter().map(|piece| piece.text.as_str()).collect();
        let expected = self.expected(range.clone(), &typed);
        let caret = range.start + typed.encode_utf16().count();
        for strict in [false, true] {
            for italic in ["*", "_"] {
                let mut pieces = self.pieces(leaf, leaf.text.start..range.start);
                pieces.extend_from_slice(middle);
                pieces.extend(self.pieces(leaf, range.end..leaf.text.end));
                let text = self.emit_leaf(leaf, pieces, italic, strict);
                let source = [&self.source[..leaf.inline.start], &text, &self.source[leaf.inline.end..]].concat();
                let end = leaf.inline.start + text.len();
                let model = self.with(source, text.ends_with([' ', '\t']).then_some(end));
                let styled = middle.iter().all(|piece| piece.text.trim().is_empty() || model.style_at(caret) == piece.style & !(LINK | CODE)
                    || model.shown_style(caret.saturating_sub(1)) == piece.style);
                if self.fits(&model, &expected) && styled {
                    return Some(Change { model, selection: caret..caret });
                }
            }
        }
        None
    }

    fn emit_leaf(&self, leaf: &Leaf, mut pieces: Vec<Piece>, italic: &str, strict: bool) -> String {
        if strict {
            for piece in pieces.iter_mut().filter(|piece| piece.style & CODE == 0) {
                if piece.raw.as_ref().is_some_and(|raw| !raw.contains(['\n', '\r']) && !raw.starts_with("![")) {
                    piece.raw = None;
                }
            }
        }
        let mut text = emit(pieces, italic, matches!(leaf.kind, LeafKind::Cell { .. }));
        if strict {
            let digits = text.bytes().take_while(u8::is_ascii_digit).count();
            if text.starts_with(['-', '+', '#', '>', '=', '|', ':']) {
                text.insert(0, '\\');
            } else if digits > 0 && text[digits..].starts_with(['.', ')']) {
                text.insert(digits, '\\');
            }
        }
        text
    }

    /// The style a character typed at `at` gets.
    pub fn style_at(&self, at: usize) -> u8 {
        let Some(leaf) = self.leaf_at(at).map(|leaf| &self.frame.leaves[leaf]) else { return 0 };
        if at <= leaf.text.start {
            return 0;
        }
        let before = self.shown_style(at - 1);
        let after = if at < leaf.text.end { self.shown_style(at) } else { 0 };
        before & !(LINK | CODE) | before & after & (LINK | CODE)
    }

    /// The style of the character at `at`.
    pub fn shown_style(&self, at: usize) -> u8 {
        let index = self.frame.runs.partition_point(|run| run.end() <= at);
        self.frame.runs.get(index).filter(|run| run.at <= at).map_or(0, |run| run.style)
    }

    fn span_link(&self, mut span: Option<usize>) -> Option<Link> {
        while let Some(index) = span {
            let around = &self.frame.spans[index];
            if around.style == LINK {
                let open = &self.source[around.source.start..around.inner.start];
                let close = &self.source[around.inner.end..around.source.end];
                let text = &self.source[around.inner.clone()];
                let full = if open == "<" { link_end(&around.url) } else { format!("][{text}]") };
                let short = open == "<" || close == "]" || close == "][]";
                return Some(Link {
                    open: open.to_owned(),
                    close: close.to_owned(),
                    text: short.then(|| text.to_owned()),
                    full: if short { full } else { close.to_owned() },
                });
            }
            span = around.parent;
        }
        None
    }

    fn link_at(&self, at: usize) -> Option<Link> {
        if self.style_at(at) & LINK == 0 {
            return None;
        }
        let index = self.frame.runs.partition_point(|run| run.end() <= at);
        self.span_link(self.frame.runs.get(index)?.span)
    }

    /// The selection moved to where text can be typed. An image or a tag is selected as a whole.
    fn place(&self, range: Range<usize>) -> Range<usize> {
        let start = self.snap(range.start, true);
        let mut range = start..self.snap(range.end, false).max(start);
        let empty = range.is_empty();
        let inside = |at: usize| self.frame.runs.iter().find(|run| matches!(run.kind, RunKind::Image | RunKind::Html) && run.at < at && at < run.end());
        if let Some(image) = inside(range.start) {
            range.start = if empty { image.end() } else { image.at };
        }
        range.end = if empty { range.start } else { inside(range.end).map_or(range.end, Run::end) };
        range
    }

    fn pieces(&self, leaf: &Leaf, range: Range<usize>) -> Vec<Piece> {
        self.leaf_runs(leaf)
            .filter(|run| run.at < range.end && run.end() > range.start)
            .map(|run| {
                let (from, to) = (range.start.max(run.at), range.end.min(run.end()));
                let raw = if run.verbatim {
                    Some(self.source[self.unit_offset(run, from - run.at)..self.unit_offset(run, to - run.at)].to_owned())
                } else {
                    (from == run.at && to == run.end()).then(|| self.source[run.source.clone()].to_owned())
                };
                Piece { text: self.unit_text(from..to), raw, style: run.style, link: self.span_link(run.span) }
            })
            .collect()
    }

    /// `**bold**`, `*italic*`, `~~struck~~`, `` `code` `` and `[text](address)` turn into what
    /// they mean when their last character is typed.
    fn auto_format(&self, leaf: &Leaf, at: usize, typed: &str) -> Option<Change> {
        if !matches!(typed, "*" | "_" | "~" | "`" | ")") || leaf.kind == LeafKind::Code || self.style_at(at) & CODE != 0 {
            return None;
        }
        let units = &self.frame.text[leaf.text.start..at];
        let line = String::from_utf16(units).ok()?;
        let (open, marks, style) = match typed {
            ")" => {
                let address = line.rfind("](")?;
                let open = line[..address].rfind('[')?;
                let (text, url) = (&line[open + 1..address], &line[address + 2..]);
                if text.trim().is_empty() || url.is_empty() || url.contains([' ', '(', ')']) || line[..open].ends_with('!') {
                    return None;
                }
                let count = |text: &str| text.encode_utf16().count();
                let text = leaf.text.start + count(&line[..=open])..leaf.text.start + count(&line[..address]);
                return self.link_text(leaf, text.start - 1..at, text, url);
            }
            "~" => ("~~", 2, STRIKE),
            "`" => ("`", 1, CODE),
            "_" => ("_", 1, ITALIC),
            _ if line.ends_with('*') => ("**", 2, BOLD),
            _ => ("*", 1, ITALIC),
        };
        let content = line.strip_suffix(&open[1..])?;
        let start = content.rfind(open)?;
        let (before, text) = (&content[..start], &content[start + marks..]);
        let mark = open.chars().next()?;
        if text.is_empty() || text.starts_with(char::is_whitespace) || text.ends_with(char::is_whitespace)
            || text.contains(mark) || before.ends_with(mark)
            || mark == '_' && before.ends_with(char::is_alphanumeric)
        {
            return None;
        }
        let from = leaf.text.start + before.encode_utf16().count();
        let inner = from + marks..at - (marks - 1);
        if self.leaf_runs(leaf).any(|run| run.at < inner.end && run.end() > inner.start && run.style & CODE != 0) {
            return None;
        }
        let mut middle = self.pieces(leaf, inner);
        for piece in &mut middle {
            piece.style |= style;
            if style == CODE {
                piece.raw = None;
            }
        }
        self.rewrite(leaf, from..at, &middle)
    }

    fn link_text(&self, leaf: &Leaf, range: Range<usize>, text: Range<usize>, url: &str) -> Option<Change> {
        let mut middle = self.pieces(leaf, text);
        for piece in &mut middle {
            piece.style |= LINK;
            piece.link = Some(Link::new(url));
        }
        self.rewrite(leaf, range, &middle)
    }

    /// Inserts Markdown from the clipboard.
    pub fn paste(&self, range: Range<usize>, text: &str) -> Option<Change> {
        let range = self.place(range);
        let leaf = self.leaf_at(range.start)?;
        if self.leaf_at(range.end) != Some(leaf) {
            let change = self.type_text(range, "", None)?;
            return change.model.paste(change.selection, text);
        }
        let leaf = &self.frame.leaves[leaf];
        let lines: Vec<_> = text.replace("\r\n", "\n").replace('\r', "\n").split('\n').map(str::to_owned).collect();
        let text = match leaf.kind {
            LeafKind::Cell { .. } => lines.join(" ").replace('|', "\\|"),
            LeafKind::Heading(_) => lines.join(" "),
            _ => {
                let prefix = self.continuation(leaf);
                let mut text = String::new();
                for (index, line) in lines.iter().enumerate() {
                    if index > 0 {
                        text.push_str(self.settings.eol);
                        text.push_str(if line.is_empty() { prefix.trim_end() } else { &prefix });
                    }
                    text.push_str(line);
                }
                text
            }
        };
        if text.is_empty() {
            return None;
        }
        let (source, after, added) = self.patch(leaf, range.clone(), &text)
            .or_else(|| self.patch(leaf, leaf.text.clone(), &format!("{}{text}{}",
                self.emit_leaf(leaf, self.pieces(leaf, leaf.text.start..range.start), "*", false),
                self.emit_leaf(leaf, self.pieces(leaf, range.end..leaf.text.end), "*", false))))?;
        let model = self.with(source.clone(), self.tail_after(&source, after, added));
        let caret = model.display_at(after);
        Some(Change { model, selection: caret..caret })
    }

    fn replace_across(&self, first: usize, last: usize, range: Range<usize>, text: &str) -> Option<Change> {
        let editable = |leaf: &&Leaf| leaf.kind != LeafKind::Fixed;
        let leaves = &self.frame.leaves;
        let all = leaves.iter().find(editable)?.text.start >= range.start
            && leaves.iter().rev().find(editable)?.text.end <= range.end;
        if all {
            let change = self.with_pending(String::new(), Pending::default())?;
            return if text.is_empty() { Some(change) } else { change.model.type_text(change.selection, text, None) };
        }
        let flowing = |leaf: &Leaf| matches!(leaf.kind, LeafKind::Paragraph | LeafKind::Heading(_));
        let (from, to) = (&leaves[first], &leaves[last]);
        if !flowing(from) || !flowing(to) {
            return self.clear(first..last + 1, range, text);
        }
        let mut pieces = self.pieces(from, from.text.start..range.start);
        if !text.is_empty() {
            pieces.push(Piece { text: text.to_owned(), raw: None, style: self.style_at(range.start) & !(LINK | CODE), link: None });
        }
        pieces.extend(self.pieces(to, range.end..to.text.end));
        let (mut start, mut heading) = (from.inline.start, String::new());
        let end = if matches!(to.kind, LeafKind::Heading(_)) { self.block_end(to) } else { to.inline.end };
        if let LeafKind::Heading(level) = from.kind
            && !self.source[from.block.start..].starts_with('#')
        {
            start = from.block.start;
            heading = "#".repeat(usize::from(level)) + " ";
        }
        let caret = range.start + text.encode_utf16().count();
        if pieces.is_empty() && from.kind == LeafKind::Paragraph {
            let source = [&self.source[..start], &self.source[end..]].concat();
            return self.with_pending(source, Pending { at: start, ..Pending::default() });
        }
        if from.text.is_empty() {
            heading.insert_str(0, from.wrap[0]);
        }
        // What links refer to is not on screen and stays.
        let prefix = self.continuation(from);
        let mut kept = String::new();
        for definition in self.frame.definitions.iter().filter(|definition| definition.start >= start && definition.end <= end) {
            kept.push_str(&format!("{eol}{}{eol}{prefix}{}", prefix.trim_end(), self.source[definition.clone()].trim_end(), eol = self.settings.eol));
        }
        let shown = |text: &str| text.chars().filter(|character| !character.is_whitespace()).collect::<String>();
        let expected = shown(&pieces.iter().map(|piece| piece.text.as_str()).collect::<String>());
        let mut changes = [false, true].into_iter().map(|strict| {
            let value = heading.clone() + &self.emit_leaf(from, pieces.clone(), "*", strict);
            let after = start + value.len();
            let model = self.with([&self.source[..start], &value, &kept, &self.source[end..]].concat(), value.ends_with([' ', '\t']).then_some(after));
            let caret = model.snap(caret.min(model.frame.text.len()), false);
            Change { model, selection: caret..caret }
        });
        let fits = |change: &Change| change.model.frame.leaves.get(first).is_some_and(|leaf| shown(&change.model.unit_text(leaf.text.clone())) == expected);
        let change = changes.next()?;
        if fits(&change) { Some(change) } else { Some(changes.find(fits).unwrap_or(change)) }
    }

    /// Empties the selected part of every paragraph and keeps the structure around them.
    fn clear(&self, leaves: Range<usize>, range: Range<usize>, text: &str) -> Option<Change> {
        let parts: Vec<_> = self.frame.leaves[leaves].iter().filter(|leaf| leaf.kind != LeafKind::Fixed)
            .map(|leaf| (leaf, range.start.max(leaf.text.start)..range.end.min(leaf.text.end)))
            .filter(|(_, part)| part.start < part.end)
            .collect();
        let mut source = self.source.clone();
        for (leaf, part) in parts.iter().rev() {
            // The replacement in one paragraph does not move the ones before it.
            let (patched, ..) = self.patch(leaf, part.clone(), "").or_else(|| {
                let mut pieces = self.pieces(leaf, leaf.text.start..part.start);
                pieces.extend(self.pieces(leaf, part.end..leaf.text.end));
                self.patch(leaf, leaf.text.clone(), &self.emit_leaf(leaf, pieces, "*", false))
            })?;
            let kept = self.source.len() - leaf.block.end;
            source = [&patched[..patched.len() - kept], &source[leaf.block.end..]].concat();
        }
        let mut model = self.with(source, None);
        let fixed = |model: &Self| model.kinds().filter(|kind| matches!(kind, LeafKind::Cell { .. } | LeafKind::Code)).count();
        if fixed(self) != fixed(&model) {
            // Some text needs other marks around it, so every paragraph is changed on its own.
            model = self.with(self.source.clone(), None);
            for (_, part) in parts.into_iter().rev() {
                model = model.type_text(part, "", None)?.model;
            }
        }
        let caret = model.snap(range.start.min(model.frame.text.len()), false);
        if text.is_empty() {
            return Some(Change { model, selection: caret..caret });
        }
        model.type_text(caret..caret, text, None)
    }

    // Lines

    fn line_start(&self, at: usize) -> usize {
        self.source[..at].rfind(['\n', '\r']).map_or(0, |end| end + 1)
    }

    fn line_end(&self, at: usize) -> usize {
        self.source[at..].find(['\n', '\r']).map_or(self.source.len(), |end| at + end)
    }

    fn block_end(&self, leaf: &Leaf) -> usize {
        leaf.block.start + self.source[leaf.block.clone()].trim_end_matches(['\n', '\r']).len()
    }

    /// Whether the line after `at` starts something without a blank line in between.
    fn text_follows(&self, at: usize) -> bool {
        let end = self.line_end(at);
        let rest = &self.source[end..];
        let rest = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix(['\n', '\r'])).unwrap_or_default();
        rest.lines().next().is_some_and(|line| !line.trim_matches(['>', ' ', '\t', '\r']).is_empty())
    }

    fn text_precedes(&self, line_start: usize) -> bool {
        let before = &self.source[..line_start];
        let before = before.strip_suffix("\r\n").or_else(|| before.strip_suffix(['\n', '\r'])).unwrap_or_default();
        before.rsplit(['\n', '\r']).next().is_some_and(|line| !line.trim_matches(['>', ' ', '\t']).is_empty())
    }

    /// What a line of the same block starts with: quote marks, and spaces below a bullet.
    fn continuation(&self, leaf: &Leaf) -> String {
        let mut end = leaf.block.start;
        if leaf.first
            && let Some(task) = leaf.container.and_then(|item| self.frame.containers[item].task.as_ref())
        {
            end = task.start;
        }
        if leaf.kind == LeafKind::Code
            && let Some(run) = self.leaf_runs(leaf).next()
            && !self.source[leaf.block.start..].starts_with(['`', '~'])
        {
            end = run.source.start;
        }
        below(&self.source[self.line_start(end)..end])
    }

    /// The list item a paragraph is in.
    fn item(&self, leaf: &Leaf) -> Option<usize> {
        self.item_from(leaf.container)
    }

    fn item_from(&self, mut container: Option<usize>) -> Option<usize> {
        while let Some(index) = container {
            if self.frame.containers[index].kind != ContainerKind::Quote {
                return Some(index);
            }
            container = self.frame.containers[index].parent;
        }
        None
    }

    fn marker_start(&self, item: &Container) -> usize {
        let raw = &self.source[item.source.clone()];
        item.source.start + raw.len() - raw.trim_start_matches([' ', '\t']).len()
    }

    fn marker(&self, item: usize) -> Marker {
        let container = &self.frame.containers[item];
        let start = self.marker_start(container);
        let line = &self.source[start..self.line_end(start)];
        let digits = line.bytes().take_while(u8::is_ascii_digit).count();
        let marks = (digits + 1).min(line.len());
        let spaces = line[marks..].bytes().take_while(|&byte| byte == b' ' || byte == b'\t').count();
        let content = start + marks + if spaces > 4 { 1 } else { spaces };
        let mut text = content;
        if let Some(task) = &container.task {
            text = task.end + usize::from(self.source[task.end..].starts_with([' ', '\t']));
        }
        Marker { start, marks: start..start + marks, content, text }
    }

    /// The marks of an item that follows `item`, ready for its text.
    fn next_marker(&self, item: usize) -> (String, usize) {
        let marker = self.marker(item);
        let marks = &self.source[marker.marks.clone()];
        let next = match marks[..marks.len().saturating_sub(1)].parse::<u64>() {
            Ok(number) => format!("{}{}", number.saturating_add(1), &marks[marks.len() - 1..]),
            Err(_) => marks.to_owned(),
        };
        let task = if self.frame.containers[item].task.is_some() { "[ ] " } else { "" };
        let prefix = below(&self.source[self.line_start(marker.start)..marker.start]);
        let marks = format!("{next} {task}");
        let length = marks.len();
        (prefix + &marks, length)
    }

    /// Enter: a new paragraph, item or line of code.
    pub fn enter(&self, range: Range<usize>) -> Option<Change> {
        if !range.is_empty() {
            let change = self.type_text(range, "", None)?;
            return change.model.enter(change.selection);
        }
        let at = self.snap(range.start, true);
        let leaf = &self.frame.leaves[self.leaf_at(at)?];
        let eol = self.settings.eol;
        let prefix = self.continuation(leaf);
        let blank = prefix.trim_end().to_owned();
        match leaf.kind {
            LeafKind::Cell { .. } | LeafKind::Fixed => return None,
            LeafKind::Code => {
                let (source, after, added) = self.patch(leaf, at..at, &format!("{eol}{prefix}"))?;
                let model = self.with(source, None);
                let _ = (after, added);
                let caret = (at + 1).min(model.frame.text.len());
                return Some(Change { model, selection: caret..caret });
            }
            _ => {}
        }
        let item = if leaf.first { self.item(leaf) } else { None };
        if leaf.text.is_empty() {
            return match (item, &self.pending) {
                (Some(_), _) => self.leave_item(leaf),
                // One empty paragraph is all that Markdown can hold.
                (None, Some(_)) => None,
                (None, None) => self.new_paragraph(self.block_end(leaf), &prefix),
            };
        }
        if at == leaf.text.end {
            let end = if matches!(leaf.kind, LeafKind::Heading(_)) { self.block_end(leaf) } else { leaf.inline.end };
            let Some(item) = item else { return self.new_paragraph(end, &prefix) };
            let (next, marker) = self.next_marker(item);
            return self.with_pending(self.source.clone(), Pending { at: end, before: format!("{eol}{next}"), after: String::new(), marker });
        }
        if at == leaf.text.start {
            let (place, before, after, marker) = if let Some(item) = item {
                let marker = self.marker(item);
                let line = below(&self.source[self.line_start(marker.start)..marker.start]);
                let marks = self.source[marker.start..marker.content].trim_end().to_owned() + " "
                    + if self.frame.containers[item].task.is_some() { "[ ] " } else { "" };
                let length = marks.len();
                (marker.start, marks, format!("{eol}{line}"), length)
            } else {
                let line = self.line_start(leaf.block.start);
                let before = if !leaf.first && self.text_precedes(line) { format!("{eol}{prefix}") } else { String::new() };
                (leaf.block.start, before, format!("{eol}{blank}{eol}{prefix}"), 0)
            };
            return self.with_pending(self.source.clone(), Pending { at: place, before, after, marker });
        }
        let middle = match item {
            Some(item) => eol.to_owned() + &self.next_marker(item).0,
            None => format!("{eol}{blank}{eol}{prefix}"),
        };
        let mut left = self.pieces(leaf, leaf.text.start..at);
        let mut right = self.pieces(leaf, at..leaf.text.end);
        while left.last().is_some_and(|piece| piece.text.trim().is_empty()) {
            left.pop();
        }
        while right.first().is_some_and(|piece| piece.text.trim().is_empty()) {
            right.remove(0);
        }
        if let Some(piece) = right.first_mut() {
            piece.text = piece.text.trim_start().to_owned();
            piece.raw = piece.raw.as_ref().map(|raw| raw.trim_start().to_owned());
        }
        if left.is_empty() || right.is_empty() {
            return None;
        }
        let (start, end) = match leaf.kind {
            LeafKind::Heading(_) if !self.source[leaf.block.start..].starts_with('#') => (leaf.block.start, self.block_end(leaf)),
            LeafKind::Heading(_) => (leaf.inline.start, self.block_end(leaf)),
            _ => (leaf.inline.start, leaf.inline.end),
        };
        let heading = match leaf.kind {
            LeafKind::Heading(level) if start != leaf.inline.start => "#".repeat(usize::from(level)) + " ",
            _ => String::new(),
        };
        let below = if matches!(leaf.kind, LeafKind::Heading(_)) && self.text_follows(end) { format!("{eol}{blank}") } else { String::new() };
        // Marks that end before the caret stay as they are written, if possible.
        let cut = self.cut_at(at);
        let mut texts = Vec::new();
        if !self.crossed(leaf, at) && start == leaf.inline.start {
            texts.push((
                self.source[start..cut].trim_end().to_owned(),
                self.source[cut..leaf.inline.end].trim_start_matches([' ', '\t', '\r', '\n']).to_owned(),
            ));
        }
        for strict in [false, true] {
            texts.push((self.emit_leaf(leaf, left.clone(), "*", strict), self.emit_leaf(leaf, right.clone(), "*", strict)));
        }
        let shown = |pieces: &[Piece]| pieces.iter().flat_map(|piece| piece.text.chars()).filter(|character| !character.is_whitespace()).collect::<String>();
        let expected = [shown(&left), shown(&right)];
        let mut changes = texts.into_iter().map(|(left, right)| {
            let head = [&self.source[..start], &heading, &left, &middle].concat();
            let place = head.len();
            let model = self.with([&head, &right, &below, &self.source[end..]].concat(), None);
            let caret = model.start_of(place);
            Change { model, selection: caret..caret }
        });
        let index = self.leaf_at(at)?;
        let fits = |change: &Change| change.model.frame.leaves.len() == self.frame.leaves.len() + 1
            && [index, index + 1].into_iter().zip(&expected).all(|(leaf, text)| {
                let leaf = change.model.frame.leaves[leaf].text.clone();
                change.model.unit_text(leaf).chars().filter(|character| !character.is_whitespace()).eq(text.chars())
            });
        let first = changes.next()?;
        if fits(&first) {
            return Some(first);
        }
        Some(changes.find(fits).unwrap_or(first))
    }

    /// Whether an emphasis, link or code has text on both sides of `at`.
    fn crossed(&self, leaf: &Leaf, at: usize) -> bool {
        // The marks of a line end cannot stay at the end of a paragraph.
        if self.leaf_runs(leaf).any(|run| run.kind == RunKind::Break && (run.at == at || run.end() == at)) {
            return true;
        }
        let spans = |run: &Run| {
            let (mut list, mut span) = (Vec::new(), run.span);
            while let Some(index) = span {
                list.push(index);
                span = self.frame.spans[index].parent;
            }
            list
        };
        let before = self.leaf_runs(leaf).filter(|run| run.at < at).last().map(spans).unwrap_or_default();
        let after = self.leaf_runs(leaf).find(|run| run.end() > at).map(spans).unwrap_or_default();
        before.iter().any(|span| after.contains(span))
    }

    fn start_of(&self, place: usize) -> usize {
        self.frame.leaves.iter().filter(|leaf| leaf.kind != LeafKind::Fixed)
            .find(|leaf| leaf.inline.start >= place || leaf.inline.end > place)
            .map_or_else(|| self.display_at(place), |leaf| leaf.text.start)
    }

    fn new_paragraph(&self, at: usize, prefix: &str) -> Option<Change> {
        let (eol, blank) = (self.settings.eol, prefix.trim_end());
        let after = if self.text_follows(at) { format!("{eol}{blank}") } else { String::new() };
        self.with_pending(self.source.clone(), Pending { at, before: format!("{eol}{blank}{eol}{prefix}"), after, marker: 0 })
    }

    /// An empty paragraph below everything, to leave a table or code at the end.
    pub fn append(&self) -> Option<Change> {
        let before = if self.source.ends_with(['\n', '\r']) { self.settings.eol.to_owned() } else { self.settings.eol.repeat(2) };
        self.with_pending(self.source.clone(), Pending { at: self.source.len(), before, ..Pending::default() })
    }

    /// Ctrl+Enter: a new paragraph after the block.
    pub fn after_block(&self, at: usize) -> Option<Change> {
        let leaf = &self.frame.leaves[self.leaf_at(at)?];
        if leaf.text.is_empty() && self.pending.is_some() {
            return None;
        }
        if !matches!(leaf.kind, LeafKind::Cell { .. }) {
            return self.new_paragraph(self.block_end(leaf), &self.continuation(leaf));
        }
        // The table ends before the first line without a row.
        let last = self.frame.leaves.iter().skip_while(|other| !std::ptr::eq(*other, leaf))
            .take_while(|other| matches!(other.kind, LeafKind::Cell { .. })
                && self.source.get(leaf.block.end..other.block.start).is_none_or(|gap| !gap.contains("\n\n") && !gap.contains("\n\r\n")))
            .last()?;
        let end = self.line_end(last.block.end);
        let start = self.line_start(last.block.start);
        let prefix: String = self.source[start..].chars().take_while(|&character| matches!(character, '>' | ' ')).collect();
        self.new_paragraph(end, &prefix)
    }

    /// Enter or Backspace in an item without text ends the list, or goes one level up.
    fn leave_item(&self, leaf: &Leaf) -> Option<Change> {
        let eol = self.settings.eol;
        if let Some(pending) = self.pending.as_ref().filter(|pending| pending.marker > 0) {
            // The item is not in the source yet.
            let line = pending.before[..pending.before.len() - pending.marker].rsplit(['\n', '\r']).next().unwrap_or_default();
            let parent = self.item(leaf).and_then(|item| self.item_from(self.frame.containers[item].parent));
            let start = self.line_start(pending.at);
            let own = self.source[start..pending.at].trim_matches([' ', '\t', '>']).is_empty();
            let next = if pending.after.is_empty() {
                if let Some(parent) = parent {
                    let (next, marker) = self.next_marker(parent);
                    Pending { at: pending.at, before: format!("{eol}{next}"), after: String::new(), marker }
                } else {
                    let after = if self.text_follows(pending.at) { format!("{eol}{}", line.trim_end()) } else { String::new() };
                    Pending { at: pending.at, before: format!("{eol}{}{eol}{line}", line.trim_end()), after, marker: 0 }
                }
            } else if let Some(parent) = parent.filter(|_| own) {
                // The item was to go in front of another one.
                let (next, marker) = self.next_marker(parent);
                Pending { at: start, before: next, after: eol.to_owned(), marker }
            } else {
                let prefix = below(&self.source[start..pending.at]);
                let before = if self.text_precedes(start) { format!("{eol}{prefix}") } else { String::new() };
                Pending { at: pending.at, before, after: format!("{eol}{}{eol}{prefix}", prefix.trim_end()), marker: 0 }
            };
            let settled = Self::new(self.source.clone(), self.settings.clone());
            let change = self.with_pending(self.source.clone(), next);
            // Nothing else may become code by the way.
            let code = |model: &Self| model.kinds().filter(|kind| *kind == LeafKind::Code).count();
            return change.filter(|change| (own || pending.after.is_empty()) && code(&change.model) == code(&settled))
                .or_else(|| {
                    let caret = settled.display_at(pending.at);
                    Some(Change { model: settled, selection: caret..caret })
                });
        }
        let item = self.item(leaf)?;
        let marker = self.marker(item);
        let (start, end) = (self.line_start(marker.start), self.line_end(marker.start));
        let source = [&self.source[..start], &self.source[end..]].concat();
        if let Some(parent) = self.item_from(self.frame.containers[item].parent) {
            let (next, marker) = self.next_marker(parent);
            return self.with_pending(source, Pending { at: start, before: next, after: String::new(), marker });
        }
        let prefix = below(&self.source[start..marker.start]);
        let blank = prefix.trim_end();
        let before = if self.text_precedes(start) { format!("{blank}{eol}{prefix}") } else { prefix.clone() };
        let after = if self.text_follows(end) { format!("{eol}{blank}") } else { String::new() };
        self.with_pending(source, Pending { at: start, before, after, marker: 0 })
    }

    /// Backspace at the start of a paragraph.
    pub fn backspace_at_start(&self, at: usize) -> Option<Change> {
        let index = self.leaf_at(at)?;
        let leaf = &self.frame.leaves[index];
        let previous = self.frame.leaves[..index].iter().rposition(|leaf| leaf.kind != LeafKind::Fixed || !leaf.text.is_empty() || !leaf.inline.is_empty());
        if leaf.text.is_empty() && leaf.first {
            return self.leave_item(leaf);
        }
        if let Some(pending) = self.pending.as_ref().filter(|_| leaf.text.is_empty()) {
            let model = Self::new(self.source.clone(), self.settings.clone());
            let caret = match previous {
                Some(previous) if self.frame.leaves[previous].kind != LeafKind::Fixed => self.frame.leaves[previous].text.end,
                _ => model.display_at(pending.at),
            };
            let caret = model.snap(caret.min(model.frame.text.len()), false);
            return Some(Change { model, selection: caret..caret });
        }
        if leaf.first {
            return self.remove_item(index);
        }
        match leaf.kind {
            LeafKind::Heading(_) => return self.set_heading(at..at, 0),
            LeafKind::Code if leaf.text.is_empty() => {
                let source = [&self.source[..leaf.block.start], &self.source[self.block_end(leaf)..]].concat();
                return self.with_pending(source, Pending { at: leaf.block.start, ..Pending::default() });
            }
            LeafKind::Paragraph => {}
            _ => return None,
        }
        let previous = previous?;
        let before = &self.frame.leaves[previous];
        match before.kind {
            LeafKind::Paragraph | LeafKind::Heading(_) => self.replace_across(previous, index, before.text.end..leaf.text.start, ""),
            LeafKind::Fixed => self.remove_rule(before, at),
            _ => Some(self.moved(before.text.end..before.text.end)),
        }
    }

    /// Delete at the end of a paragraph.
    pub fn delete_at_end(&self, at: usize) -> Option<Change> {
        let index = self.leaf_at(at)?;
        let leaf = &self.frame.leaves[index];
        let next = self.frame.leaves.get(index + 1)?;
        let flowing = |leaf: &Leaf| matches!(leaf.kind, LeafKind::Paragraph | LeafKind::Heading(_));
        if self.pending.is_some() && leaf.text.is_empty() {
            let model = Self::new(self.source.clone(), self.settings.clone());
            let caret = model.snap(at.min(model.frame.text.len()), true);
            return Some(Change { model, selection: caret..caret });
        }
        if next.kind == LeafKind::Fixed {
            return self.remove_rule(next, at);
        }
        (flowing(leaf) && flowing(next)).then(|| self.replace_across(index, index + 1, leaf.text.end..next.text.start, ""))?
    }

    /// Removes a rule. Raw HTML is changed in the source only.
    fn remove_rule(&self, rule: &Leaf, at: usize) -> Option<Change> {
        if !rule.text.is_empty() || rule.inline.is_empty() {
            return None;
        }
        let start = self.line_start(rule.block.start);
        let end = self.line_end(rule.block.start);
        let rest = &self.source[end..];
        let next = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix(['\n', '\r'])).unwrap_or(rest);
        let model = self.with([&self.source[..start], next].concat(), None);
        let caret = if at > rule.text.start { at - 1 } else { at };
        let caret = model.snap(caret.min(model.frame.text.len()), false);
        Some(Change { model, selection: caret..caret })
    }

    /// Shift+Enter: a line end inside the paragraph.
    pub fn new_line(&self, range: Range<usize>) -> Option<Change> {
        if !range.is_empty() {
            let change = self.type_text(range, "", None)?;
            return change.model.new_line(change.selection);
        }
        let at = self.snap(range.start, true);
        let leaf = &self.frame.leaves[self.leaf_at(at)?];
        let line = format!("\\{}{}", self.settings.eol, self.continuation(leaf));
        match leaf.kind {
            LeafKind::Code => return self.enter(range),
            LeafKind::Paragraph if !leaf.text.is_empty() && at > leaf.text.start => {}
            _ => return None,
        }
        if at == leaf.text.end {
            return self.with_pending(self.source.clone(), Pending { at: leaf.inline.end, before: line, ..Pending::default() });
        }
        let (source, ..) = self.patch(leaf, at..at, &line)?;
        let model = self.with(source, None);
        self.fits(&model, &self.expected(at..at, "\n")).then_some(Change { model, selection: at + 1..at + 1 })
    }

    // Styles

    fn selected(&self, range: &Range<usize>) -> Vec<usize> {
        self.frame.leaves.iter().enumerate()
            .filter(|(_, leaf)| leaf.kind != LeafKind::Fixed
                && if range.is_empty() { leaf.text.start <= range.start && range.start <= leaf.text.end }
                else { leaf.text.start < range.end && leaf.text.end > range.start || leaf.text.is_empty() && range.contains(&leaf.text.start) })
            .map(|(index, _)| index)
            .collect()
    }

    /// The word around `at`, which a style without a selection applies to.
    pub fn word(&self, at: usize) -> Range<usize> {
        let Some(leaf) = self.leaf_at(at).map(|leaf| &self.frame.leaves[leaf]) else { return at..at };
        let letter = |at: usize| {
            let unit = self.frame.text[at];
            (0xd800..0xe000).contains(&unit) || char::from_u32(unit.into()).is_some_and(|character| character.is_alphanumeric() || character == '_')
        };
        let (mut start, mut end) = (at, at);
        while start > leaf.text.start && letter(start - 1) {
            start -= 1;
        }
        while end < leaf.text.end && letter(end) {
            end += 1;
        }
        if start < at && at < end { start..end } else { at..at }
    }

    /// Whether every letter in `range` has the style.
    fn has_style(&self, range: &Range<usize>, style: u8) -> bool {
        // Punctuation at the edge may have to stay without it, so it counts only on its own.
        let mut found = [None; 2];
        for leaf in self.selected(range).into_iter().map(|leaf| &self.frame.leaves[leaf]).filter(|leaf| leaf.kind != LeafKind::Code) {
            for run in self.leaf_runs(leaf).filter(|run| run.at < range.end && run.end() > range.start) {
                let text = self.unit_text(run.at.max(range.start)..run.end().min(range.end));
                let has = run.style & style != 0;
                for (found, any) in found.iter_mut().zip([text.contains(char::is_alphanumeric), !text.trim().is_empty()]) {
                    if any {
                        *found = Some(found.unwrap_or(true) && has);
                    }
                }
            }
        }
        found[0].or(found[1]).unwrap_or(false)
    }

    pub fn toggle_style(&self, range: Range<usize>, style: u8) -> Option<Change> {
        let on = !self.has_style(&range, style);
        self.restyle(range, |piece| {
            piece.style = if on { piece.style | style } else { piece.style & !style };
            if style == CODE && piece.raw.as_ref().is_none_or(|raw| !raw.starts_with("![")) {
                piece.raw = None;
            }
        }, |shown| (shown & style != 0) == on)
    }

    /// Links the selection, or removes the link when `url` is none.
    pub fn set_link(&self, range: Range<usize>, url: Option<&str>) -> Option<Change> {
        let link = url.map(Link::new);
        self.restyle(range, |piece| {
            piece.link.clone_from(&link);
            piece.style = piece.style & !LINK | if link.is_some() { LINK } else { 0 };
        }, |shown| (shown & LINK != 0) == url.is_some())
    }

    fn restyle(&self, range: Range<usize>, change: impl Fn(&mut Piece), wanted: impl Fn(u8) -> bool) -> Option<Change> {
        let units = &self.frame.text;
        let letter = |at: usize| (0xd800..0xe000).contains(&units[at]) || char::from_u32(units[at].into()).is_some_and(char::is_alphanumeric);
        let mut parts = Vec::new();
        for leaf in self.selected(&range).into_iter().rev().map(|leaf| &self.frame.leaves[leaf]) {
            let part = range.start.max(leaf.text.start)..range.end.min(leaf.text.end);
            if leaf.kind != LeafKind::Code && part.start < part.end {
                parts.push((leaf, part));
            }
        }
        if parts.is_empty() {
            return None;
        }
        // Emphasis cannot begin or end at punctuation next to a letter, as in **"word"**s.
        for (plain, italic) in [(false, "*"), (false, "_"), (true, "*"), (true, "_")] {
            let mut source = self.source.clone();
            if plain {
                for (_, part) in &mut parts {
                    while part.len() > 1 && !letter(part.start) {
                        part.start += 1;
                    }
                    while part.len() > 1 && !letter(part.end - 1) {
                        part.end -= 1;
                    }
                }
            }
            for (leaf, part) in &parts {
                let mut pieces = self.pieces(leaf, leaf.text.start..part.start);
                let mut middle = self.pieces(leaf, part.clone());
                middle.iter_mut().for_each(&change);
                if plain && middle.iter().all(|piece| piece.style & CODE != 0) {
                    middle.iter_mut().for_each(|piece| piece.style &= CODE | LINK);
                }
                pieces.append(&mut middle);
                pieces.extend(self.pieces(leaf, part.end..leaf.text.end));
                source.replace_range(leaf.inline.clone(), &self.emit_leaf(leaf, pieces, italic, false));
            }
            let model = self.with(source, None);
            let styled = |at: usize| {
                char::from_u32(units[at].into()).is_some_and(|character| character.is_whitespace() || character.is_control()) || wanted(model.shown_style(at))
            };
            if self.kinds().eq(model.kinds()) && same_text(units, &model.frame.text) && parts.iter().all(|(_, part)| part.clone().all(styled)) {
                return Some(Change { model, selection: range });
            }
        }
        None
    }

    /// Writes a link whose text is its address.
    pub fn insert_link(&self, at: usize, url: &str) -> Option<Change> {
        let at = self.place(at..at).start;
        let leaf = &self.frame.leaves[self.leaf_at(at)?];
        self.rewrite(leaf, at..at, &[Piece { text: url.to_owned(), raw: None, style: LINK, link: Some(Link::new(url)) }])
    }

    /// The address of the link at `at` and the text it covers.
    pub fn link(&self, at: usize) -> Option<(Range<usize>, String)> {
        let index = self.frame.runs.partition_point(|run| run.end() < at);
        let run = self.frame.runs[index..].iter().take(2).find(|run| run.at <= at && run.style & LINK != 0)?;
        let mut span = run.span;
        while let Some(index) = span {
            let around = &self.frame.spans[index];
            if around.style == LINK {
                let covered = |run: &&Run| run.source.start >= around.source.start && run.source.end <= around.source.end && run.len > 0
                    && run.kind != RunKind::Synthetic;
                let start = self.frame.runs.iter().find(covered)?.at;
                let end = self.frame.runs.iter().rev().find(covered)?.end();
                return Some((start..end, around.url.clone()));
            }
            span = around.parent;
        }
        None
    }

    pub fn format(&self, range: &Range<usize>) -> Format {
        let Some(leaf) = self.leaf_at(self.snap(range.start, true)).map(|leaf| &self.frame.leaves[leaf]) else {
            return Format::default();
        };
        let mut style = 0;
        for bit in [BOLD, ITALIC, STRIKE, CODE, LINK] {
            let on = if !range.is_empty() { self.has_style(range, bit) }
                else if bit & (CODE | LINK) != 0 { range.start > leaf.text.start && self.shown_style(range.start - 1) & bit != 0 }
                else { self.style_at(range.start) & bit != 0 };
            style |= if on { bit } else { 0 };
        }
        let list = if leaf.first { self.item(leaf) } else { None }.map(|item| {
            let item = &self.frame.containers[item];
            if item.task.is_some() { List::Task } else if item.kind == ContainerKind::Number { List::Number } else { List::Bullet }
        });
        Format {
            style,
            heading: if let LeafKind::Heading(level) = leaf.kind { level } else { 0 },
            list,
            editable: leaf.kind != LeafKind::Code,
        }
    }

    // Blocks

    /// The selection in a document whose paragraphs are the same ones, only written otherwise.
    fn keep(&self, model: Self, range: &Range<usize>) -> Change {
        let place = |at: usize| {
            let at = self.snap(at, true);
            let index = self.leaf_at(at)?;
            let leaf = model.frame.leaves.get(index)?;
            Some((leaf.text.start + at - self.frame.leaves[index].text.start).min(leaf.text.end))
        };
        let start = place(range.start).unwrap_or_else(|| model.snap(0, true));
        let end = if range.is_empty() { start } else { place(range.end).unwrap_or(start).max(start) };
        Change { model, selection: start..end }
    }

    /// Changes the unwritten paragraph instead of the source.
    fn change_pending(&self, change: impl Fn(&mut Pending)) -> Option<Change> {
        let mut pending = self.pending.clone()?;
        change(&mut pending);
        self.with_pending(self.source.clone(), pending)
    }

    /// Makes the selected paragraphs headings of `level`, or plain ones for 0 or when all of
    /// them have that level.
    pub fn set_heading(&self, range: Range<usize>, level: u8) -> Option<Change> {
        let flowing: Vec<_> = self.selected(&range).into_iter()
            .filter(|&leaf| matches!(self.frame.leaves[leaf].kind, LeafKind::Paragraph | LeafKind::Heading(_))).collect();
        let level = if flowing.iter().all(|&leaf| self.frame.leaves[leaf].kind == LeafKind::Heading(level)) { 0 } else { level };
        let marks = if level > 0 { "#".repeat(usize::from(level)) + " " } else { String::new() };
        if self.pending.is_some() && flowing.len() == 1 && self.frame.leaves[flowing[0]].text.is_empty() {
            return self.change_pending(|pending| {
                let plain = pending.before.trim_end_matches([' ', '#']).len();
                if pending.before[plain..].contains('#') {
                    let kept = pending.before[plain..].find('#').unwrap_or(0);
                    pending.before.truncate(plain + kept);
                }
                pending.before.push_str(&marks);
            });
        }
        let (mut source, mut changed) = (self.source.clone(), false);
        for leaf in flowing.into_iter().rev().map(|leaf| &self.frame.leaves[leaf]) {
            // The box of a task is only one in front of a plain paragraph.
            let task = leaf.container.filter(|_| leaf.first && level > 0).and_then(|item| self.frame.containers[item].task.as_ref());
            let (start, end) = match leaf.kind {
                LeafKind::Heading(_) => (leaf.block.start, self.block_end(leaf)),
                _ => (task.map_or(leaf.inline.start, |task| task.start), leaf.inline.end),
            };
            let mut text = self.source[leaf.inline.clone()].to_owned();
            if level > 0 && text.contains(['\n', '\r']) {
                let mut pieces = self.pieces(leaf, leaf.text.clone());
                for piece in pieces.iter_mut().filter(|piece| piece.raw.as_ref().is_some_and(|raw| raw.contains(['\n', '\r']))) {
                    (piece.raw, piece.text) = (None, " ".to_owned());
                }
                text = emit(pieces, "*", false);
            }
            let (eol, prefix) = (self.settings.eol, self.continuation(leaf));
            let blank = prefix.trim_end();
            if level == 0 && self.text_follows(end) {
                text.push_str(&format!("{eol}{blank}"));
            }
            let space = if leaf.text.is_empty() && level > 0 && leaf.kind == LeafKind::Paragraph { leaf.wrap[0] } else { "" };
            source.replace_range(start..end, &format!("{space}{marks}{text}"));
            let line = self.line_start(start);
            if level == 0 && !leaf.first && self.text_precedes(line) {
                source.insert_str(line, &format!("{blank}{eol}"));
            }
            changed = true;
        }
        changed.then(|| self.keep(self.with(source, None), &range))
    }

    /// Applies `change` to the lines from `start` to `end`. The first line is marked.
    fn change_lines(&self, source: &mut String, start: usize, end: usize, change: impl Fn(&str, bool) -> String) {
        let first = self.line_start(start);
        let end = first.max(end);
        let mut text = String::new();
        let mut rest = &self.source[first..self.line_end(end)];
        let mut top = true;
        while !rest.is_empty() || top {
            let stop = rest.find(['\n', '\r']).unwrap_or(rest.len());
            let ending = if rest[stop..].starts_with("\r\n") { 2 } else { usize::from(stop < rest.len()) };
            text.push_str(&change(&rest[..stop], top));
            text.push_str(&rest[stop..stop + ending]);
            rest = &rest[stop + ending..];
            top = false;
        }
        source.replace_range(first..self.line_end(end), &text);
    }

    fn item_end(&self, item: usize) -> usize {
        let range = &self.frame.containers[item].source;
        range.start + self.source[range.clone()].trim_end().len()
    }

    pub fn set_list(&self, range: Range<usize>, list: List) -> Option<Change> {
        let flowing: Vec<_> = self.selected(&range).into_iter()
            .filter(|&leaf| matches!(self.frame.leaves[leaf].kind, LeafKind::Paragraph | LeafKind::Heading(_))).collect();
        if list == List::Task && flowing.iter().any(|&leaf| matches!(self.frame.leaves[leaf].kind, LeafKind::Heading(_))) {
            let change = self.set_heading(range, 0)?;
            return change.model.set_list(change.selection, list);
        }
        let is_list = |leaf: &Leaf| self.format(&(leaf.text.start..leaf.text.start)).list == Some(list);
        if self.pending.is_some() && flowing.len() == 1 && self.frame.leaves[flowing[0]].text.is_empty() {
            let leaf = &self.frame.leaves[flowing[0]];
            if is_list(leaf) {
                return self.leave_item(leaf);
            }
            return self.change_pending(|pending| {
                pending.before.truncate(pending.before.len() - pending.marker);
                let marks = list_marks(list, 1);
                pending.marker = marks.len();
                pending.before.push_str(&marks);
            });
        }
        if let [leaf] = flowing[..]
            && self.frame.leaves[leaf].text.is_empty()
            && is_list(&self.frame.leaves[leaf])
        {
            return self.leave_item(&self.frame.leaves[leaf]);
        }
        if !flowing.is_empty() && flowing.iter().all(|&leaf| is_list(&self.frame.leaves[leaf])) {
            let mut change = self.remove_item(flowing[0])?;
            for &leaf in &flowing[1..] {
                change = change.model.remove_item(leaf)?;
            }
            return Some(self.keep(change.model, &range));
        }
        let (mut source, mut number, mut changed) = (self.source.clone(), flowing.len(), false);
        for leaf in flowing.into_iter().rev().map(|leaf| &self.frame.leaves[leaf]) {
            let marks = list_marks(list, number);
            let width = marks.find(' ').map_or(marks.len(), |space| space + 1);
            number -= 1;
            let item = if leaf.first { self.item(leaf) } else { None };
            if let Some(item) = item {
                let marker = self.marker(item);
                let column = marker.start - self.line_start(marker.start);
                let old = marker.content - marker.start;
                self.change_lines(&mut source, marker.start, self.item_end(item), |line, first| {
                    if first {
                        let text = marker.text - self.line_start(marker.start);
                        return format!("{}{marks}{}", &line[..column], line.get(text..).unwrap_or_default());
                    }
                    shift_line(line, column, width as isize - old as isize)
                });
            } else {
                let start = leaf.block.start;
                let column = start - self.line_start(start);
                self.change_lines(&mut source, start, self.block_end(leaf), |line, first| {
                    if first { format!("{}{marks}{}", &line[..column], &line[column..]) } else { shift_line(line, column, width as isize) }
                });
            }
            changed = true;
        }
        changed.then(|| self.keep(self.with(source, None), &range))
    }

    /// Makes an item a paragraph again.
    fn remove_item(&self, index: usize) -> Option<Change> {
        let leaf = &self.frame.leaves[index];
        let item = self.item(leaf).filter(|_| leaf.first)?;
        let marker = self.marker(item);
        let line = self.line_start(marker.start);
        let column = marker.start - line;
        let width = marker.content - marker.start;
        let end = self.item_end(item);
        let (eol, prefix) = (self.settings.eol, below(&self.source[line..marker.start]));
        let blank = prefix.trim_end();
        let mut source = self.source.clone();
        if self.text_follows(end) {
            source.insert_str(self.line_end(end), &format!("{eol}{blank}"));
        }
        let before = if self.text_precedes(line) { format!("{blank}{eol}") } else { String::new() };
        let text = marker.text - line;
        let mut lines = self.source.clone();
        self.change_lines(&mut lines, marker.start, end, |line, first| {
            if first { format!("{before}{prefix}{}", line.get(text..).unwrap_or_default()) } else { shift_line(line, column, -(width as isize)) }
        });
        // Both changes are made from the end, so that the places stay valid.
        let kept = self.source.len() - self.line_end(end);
        let source = [&lines[..lines.len() - kept], &source[self.line_end(end)..]].concat();
        let model = self.with(source, None);
        Some(self.keep(model, &(leaf.text.start..leaf.text.start)))
    }

    /// Tab: the item goes below the one before it.
    pub fn indent(&self, at: usize) -> Option<Change> {
        let index = self.leaf_at(at)?;
        let leaf = &self.frame.leaves[index];
        if !leaf.first {
            return None;
        }
        if let Some(pending) = self.pending.as_ref().filter(|pending| pending.marker > 0 && leaf.text.is_empty()) {
            let base = self.with(self.source.clone(), None);
            let previous = base.frame.leaves.iter().rev().find(|leaf| leaf.inline.start <= pending.at && leaf.kind != LeafKind::Fixed)?;
            let marker = base.marker(base.item(previous)?);
            let line = pending.before.len() - pending.marker;
            let column = marker.start - base.line_start(marker.start);
            if pending.before[..line].len() - self.settings.eol.len() > column {
                return None;
            }
            return self.change_pending(|pending| pending.before.insert_str(line, &" ".repeat(marker.content - marker.start)));
        }
        let item = self.item(leaf)?;
        let container = &self.frame.containers[item];
        let previous = self.frame.containers[..item].iter().rposition(|other| other.parent == container.parent
            && other.kind == container.kind && other.source.end <= container.source.start)?;
        let between = &self.source[self.item_end(previous)..container.source.start];
        if !between.trim_matches([' ', '\t', '\r', '\n', '>']).is_empty() {
            return None;
        }
        let (above, marker) = (self.marker(previous), self.marker(item));
        let width = above.content - above.start;
        let column = marker.start - self.line_start(marker.start);
        let old = &self.source[marker.marks.clone()];
        let marks = if container.kind == ContainerKind::Number {
            // A list below a paragraph has to start with 1.
            let child = self.frame.containers.iter().rposition(|other| other.parent == Some(previous) && other.kind == ContainerKind::Number);
            let number = child.map(|child| self.marker(child)).and_then(|child| self.source[child.marks.start..child.marks.end - 1].parse::<u64>().ok());
            format!("{}{}", number.map_or(1, |number| number.saturating_add(1)), &old[old.len() - 1..])
        } else {
            old.to_owned()
        };
        let wider = (width + marks.len()) as isize - old.len() as isize;
        let mut source = self.source.clone();
        self.change_lines(&mut source, marker.start, self.item_end(item), |line, first| {
            if first { format!("{}{}{marks}{}", &line[..column], " ".repeat(width), &line[column + old.len()..]) } else { shift_line(line, column, wider) }
        });
        let change = self.keep(self.with(source, None), &(at..at));
        self.kinds().eq(change.model.kinds()).then_some(change)
    }

    /// Shift+Tab: the item goes one level up.
    pub fn outdent(&self, at: usize) -> Option<Change> {
        let leaf = &self.frame.leaves[self.leaf_at(at)?];
        if !leaf.first {
            return None;
        }
        let pending = self.pending.as_ref().is_some_and(|pending| pending.marker > 0) && leaf.text.is_empty();
        if pending {
            return self.leave_item(leaf);
        }
        let item = self.item(leaf)?;
        let parent = self.item_from(self.frame.containers[item].parent)?;
        let (above, marker) = (self.marker(parent), self.marker(item));
        let (outer, inner) = (above.start - self.line_start(above.start), marker.start - self.line_start(marker.start));
        // An item on the line of its parent has nothing to move away from.
        if self.line_start(above.start) == self.line_start(marker.start) || inner <= outer {
            return None;
        }
        let mut source = self.source.clone();
        self.change_lines(&mut source, marker.start, self.item_end(item), |line, _| shift_line(line, outer, outer as isize - inner as isize));
        let change = self.keep(self.with(source, None), &(at..at));
        self.kinds().eq(change.model.kinds()).then_some(change)
    }

    /// Checks or clears the box of a task.
    pub fn toggle_task(&self, at: usize) -> Option<Change> {
        let run = self.frame.runs.iter().find(|run| run.kind == RunKind::Task && run.at <= at && at < run.end())?;
        let checked = !self.source[run.source.clone()].contains(' ');
        let mut source = self.source.clone();
        source.replace_range(run.source.clone(), if checked { "[ ]" } else { "[x]" });
        let caret = self.snap(run.end(), true);
        Some(self.keep(self.with(source, None), &(caret..caret)))
    }

    /// `- `, `1. `, `[] `, `# ` and three backticks at the start of a paragraph turn it into
    /// what they mean.
    fn block_shortcut(&self, at: usize, typed: &str) -> Option<Change> {
        let leaf = &self.frame.leaves[self.leaf_at(at)?];
        if leaf.kind != LeafKind::Paragraph || at - leaf.text.start > 6 {
            return None;
        }
        let marks = self.unit_text(leaf.text.start..at);
        if typed == "`" {
            return if marks == "``" && at == leaf.text.end { self.code_block(leaf) } else { None };
        }
        let list = match marks.as_str() {
            "-" | "*" | "+" => Some(List::Bullet),
            "1." | "1)" => Some(List::Number),
            "[]" | "[ ]" => Some(List::Task),
            _ => None,
        };
        let heading = if (1..=6).contains(&marks.len()) && marks.bytes().all(|byte| byte == b'#') { marks.len() as u8 } else { 0 };
        if list.is_none() && heading == 0 || list.is_some() && leaf.first && list != Some(List::Task) {
            return None;
        }
        let bare = self.type_text(leaf.text.start..at, "", None)?;
        match list {
            Some(list) => bare.model.set_list(bare.selection, list),
            None => bare.model.set_heading(bare.selection, heading),
        }
    }

    /// Code in place of a paragraph.
    fn code_block(&self, leaf: &Leaf) -> Option<Change> {
        let (eol, prefix) = (self.settings.eol, self.continuation(leaf));
        let end = leaf.inline.end;
        let after = if self.text_follows(end) { format!("{eol}{}", prefix.trim_end()) } else { String::new() };
        let head = format!("{}```{eol}{prefix}", &self.source[..leaf.inline.start]);
        let place = head.len();
        let model = self.with([&head, &format!("{eol}{prefix}```{after}"), &self.source[end..]].concat(), None);
        let caret = model.start_of(place);
        (model.leaf_kind(caret) == Some(LeafKind::Code)).then_some(Change { model, selection: caret..caret })
    }

    /// The cell to the right or below, for Tab and Enter in a table.
    pub fn next_cell(&self, at: usize, step: isize, row: bool) -> Option<usize> {
        let index = self.leaf_at(at)?;
        let LeafKind::Cell { columns, .. } = self.frame.leaves[index].kind else { return None };
        let target = index.checked_add_signed(if row { step * columns as isize } else { step })?;
        let leaf = self.frame.leaves.get(target)?;
        matches!(leaf.kind, LeafKind::Cell { .. }).then_some(leaf.text.start)
    }

    pub fn leaf_kind(&self, at: usize) -> Option<LeafKind> {
        self.leaf_at(at).map(|leaf| self.frame.leaves[leaf].kind)
    }
}

struct Marker {
    start: usize,
    marks: Range<usize>,
    /// Where the lines of the item are indented to.
    content: usize,
    /// Where its text starts, after the box of a task.
    text: usize,
}

fn list_marks(list: List, number: usize) -> String {
    match list {
        List::Bullet => "- ".to_owned(),
        List::Number => format!("{number}. "),
        List::Task => "- [ ] ".to_owned(),
    }
}

/// The start of a line below one that starts with `prefix`.
fn below(prefix: &str) -> String {
    prefix.chars().map(|character| if matches!(character, '>' | '\t') { character } else { ' ' }).collect()
}

/// Adds or removes spaces at a column that only indentation and quote marks come before.
fn shift_line(line: &str, column: usize, by: isize) -> String {
    let Some(head) = line.get(..column).filter(|head| head.bytes().all(|byte| matches!(byte, b' ' | b'\t' | b'>'))) else {
        return line.to_owned();
    };
    let rest = &line[column..];
    if by >= 0 {
        return if rest.is_empty() { line.to_owned() } else { format!("{head}{}{rest}", " ".repeat(by as usize)) };
    }
    let spaces = rest.bytes().take_while(|&byte| byte == b' ').count().min(by.unsigned_abs());
    let tab = usize::from(spaces == 0 && rest.starts_with('\t'));
    format!("{head}{}", &rest[spaces + tab..])
}

fn same_text(left: &[u16], right: &[u16]) -> bool {
    let plain = |unit: &u16| if *unit == LINE { 32 } else { *unit };
    left.len() == right.len() && left.iter().map(plain).eq(right.iter().map(plain))
}

fn link_end(url: &str) -> String {
    let url = url.trim();
    if url.contains([' ', '(', ')', '<', '>']) {
        format!("](<{}>)", url.replace(['<', '>'], ""))
    } else {
        format!("]({url})")
    }
}

/// Escapes every punctuation character, for text that would mean something else as it is.
fn escape_all(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_ascii_punctuation() {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

fn escape(text: &str, cell: bool) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if matches!(character, '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '&' | '~') || cell && character == '|' {
            escaped.push('\\');
        }
        escaped.push(if character == '\u{b}' { ' ' } else { character });
    }
    escaped
}

fn code_span(text: &str) -> String {
    let mut longest = 0;
    let mut current = 0;
    for character in text.chars() {
        current = if character == '`' { current + 1 } else { 0 };
        longest = longest.max(current);
    }
    let fence = "`".repeat(longest + 1);
    let pad = if text.starts_with('`') || text.ends_with('`') { " " } else { "" };
    format!("{fence}{pad}{text}{pad}{fence}")
}

#[derive(Clone, PartialEq)]
enum Mark {
    Style(u8),
    Link(Link),
}

/// Writes text with its styles as Markdown.
fn emit(pieces: Vec<Piece>, italic: &str, cell: bool) -> String {
    let mut parts: Vec<Piece> = Vec::with_capacity(pieces.len());
    for piece in pieces {
        let same = piece.raw.as_ref().is_none_or(|raw| *raw == piece.text);
        if piece.style & CODE != 0 || !same || piece.text.trim().is_empty() {
            parts.push(piece);
            continue;
        }
        // Emphasis cannot begin or end with a space.
        let core = piece.text.trim();
        let start = piece.text.len() - piece.text.trim_start().len();
        for range in [0..start, start..start + core.len(), start + core.len()..piece.text.len()] {
            if !range.is_empty() {
                let text = piece.text[range].to_owned();
                parts.push(Piece { raw: piece.raw.as_ref().map(|_| text.clone()), text, ..piece.clone() });
            }
        }
    }
    parts.retain(|piece| !piece.text.is_empty());
    let mut changed = true;
    while changed {
        changed = false;
        for index in 0..parts.len() {
            if parts[index].style & CODE != 0 || !parts[index].text.trim().is_empty() {
                continue;
            }
            for bit in [BOLD, ITALIC, STRIKE, LINK] {
                let neighbour = |other: Option<usize>| other.and_then(|other| parts.get(other)).is_some_and(|other| other.style & bit != 0);
                if parts[index].style & bit != 0 && !(neighbour(index.checked_sub(1)) && neighbour(Some(index + 1))) {
                    parts[index].style &= !bit;
                    if bit == LINK {
                        parts[index].link = None;
                    }
                    changed = true;
                }
            }
        }
    }
    let mut start = 0;
    while start < parts.len() {
        let end = start + parts[start..].iter().take_while(|part| part.link == parts[start].link).count();
        if let Some(link) = parts[start].link.clone().filter(|link| link.text.is_some()) {
            let text: Option<String> = parts[start..end].iter().map(|part| part.raw.as_deref()).collect();
            let marked = |part: &Piece| part.style & (BOLD | ITALIC | STRIKE);
            if text != link.text || parts[start..end].iter().any(|part| marked(part) != marked(&parts[start])) {
                let link = Link { open: "[".to_owned(), close: link.full.clone(), full: link.full, text: None };
                parts[start..end].iter_mut().for_each(|part| part.link = Some(link.clone()));
            }
        }
        start = end;
    }
    let marks = |piece: &Piece| {
        let mut marks: Vec<_> = piece.link.iter().cloned().map(Mark::Link).collect();
        marks.extend([BOLD, ITALIC, STRIKE].into_iter().filter(|bit| piece.style & bit != 0).map(Mark::Style));
        marks
    };
    let sign = |mark: &Mark, end: bool| match mark {
        Mark::Style(BOLD) => "**".to_owned(),
        Mark::Style(ITALIC) => italic.to_owned(),
        Mark::Style(_) => "~~".to_owned(),
        Mark::Link(link) => if end { link.close.clone() } else { link.open.clone() },
    };
    let mut out = String::new();
    let mut open: Vec<Mark> = Vec::new();
    let mut index = 0;
    while index < parts.len() {
        let mut wanted = marks(&parts[index]);
        let blank = parts[index].style & CODE == 0 && parts[index].text.trim().is_empty();
        if blank {
            // Marks cannot begin after or end before a space, so those that go on stay open.
            let next = parts.get(index + 1).map(marks).unwrap_or_default();
            wanted.retain(|mark| next.contains(mark));
        }
        while open.iter().any(|mark| !wanted.contains(mark)) {
            if let Some(mark) = open.pop() {
                out.push_str(&sign(&mark, true));
            }
        }
        let mut missing: Vec<_> = wanted.into_iter().filter(|mark| !blank && !open.contains(mark)).collect();
        // What lasts longest goes outside. Nothing fits into `<address>`.
        missing.sort_by_key(|mark| {
            let short = matches!(mark, Mark::Link(link) if link.text.is_some());
            (std::cmp::Reverse(parts[index..].iter().take_while(|part| marks(part).contains(mark)).count()), short)
        });
        for mark in missing {
            out.push_str(&sign(&mark, false));
            open.push(mark);
        }
        if parts[index].style & CODE == 0 {
            let piece = &parts[index];
            out.push_str(&piece.raw.clone().unwrap_or_else(|| escape(&piece.text, cell)));
            index += 1;
            continue;
        }
        let around = marks(&parts[index]);
        let mut text = String::new();
        while index < parts.len() && parts[index].style & CODE != 0 && marks(&parts[index]) == around {
            text.push_str(&parts[index].text);
            index += 1;
        }
        let text = if cell { text.replace('|', "\\|") } else { text };
        out.push_str(&code_span(&text));
    }
    while let Some(mark) = open.pop() {
        out.push_str(&sign(&mark, true));
    }
    out
}
