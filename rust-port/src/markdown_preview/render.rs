use std::fmt::Write;

use pulldown_cmark::{Alignment, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::workbench::Palette;

pub(super) struct ImageMark {
    pub token: String,
    pub url: String,
    pub alternate: String,
}

pub(super) struct Frame {
    pub rtf: String,
    pub images: Vec<ImageMark>,
}

pub(super) fn document(source: &str, width: i32, palette: Palette) -> Frame {
    let mut out =
        String::from(r"{\rtf1\ansi\uc1\deff0{\fonttbl{\f0 Segoe UI;}{\f1 Consolas;}}{\colortbl;");
    for color in [
        palette.text,
        palette.accent,
        palette.border,
        palette.control,
        palette.muted,
    ] {
        let _ = write!(
            out,
            r"\red{}\green{}\blue{};",
            color & 255,
            color >> 8 & 255,
            color >> 16 & 255
        );
    }
    out.push_str(r"}\fs22\cf1\pard\sa130 ");
    let mut images = Vec::new();
    let mut marker = String::from("\u{e000}notex-image");
    while source.contains(&marker) {
        marker.push('x');
    }
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut events = Parser::new_ext(source, options);
    let mut table = Table {
        width,
        ..Default::default()
    };
    let mut lists = Vec::<Option<u64>>::new();
    while let Some(event) = events.next() {
        match event {
            Event::Start(Tag::Image { dest_url, .. }) => {
                let mut alternate = String::new();
                let mut depth = 1;
                for event in events.by_ref() {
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
                if images.len() < super::images::MAX_IMAGES {
                    let token = format!("{marker}{}\u{e001}", images.len());
                    text(&mut out, &token);
                    images.push(ImageMark {
                        token,
                        url: dest_url.into_string(),
                        alternate,
                    });
                } else {
                    text(&mut out, &alternate);
                }
            }
            Event::Start(Tag::Heading { level, .. }) => {
                let size = match level {
                    HeadingLevel::H1 => 48,
                    HeadingLevel::H2 => 38,
                    HeadingLevel::H3 => 32,
                    HeadingLevel::H4 => 28,
                    HeadingLevel::H5 => 24,
                    HeadingLevel::H6 => 22,
                };
                let _ = write!(out, r"\pard\sb200\sa120 {{\b\fs{size} ");
            }
            Event::End(TagEnd::Heading(_)) => out.push_str(r"}\par\pard\sa130 "),
            Event::End(TagEnd::Paragraph) => out.push_str(r"\par "),
            Event::Start(Tag::Strong) => out.push_str(r"{\b "),
            Event::Start(Tag::Emphasis) => out.push_str(r"{\i "),
            Event::Start(Tag::Strikethrough) => out.push_str(r"{\strike "),
            Event::Start(Tag::Link { .. }) => out.push_str(r"{\cf2\ul "),
            Event::End(
                TagEnd::Strong | TagEnd::Emphasis | TagEnd::Strikethrough | TagEnd::Link,
            ) => out.push('}'),
            Event::Start(Tag::CodeBlock(_)) => {
                out.push_str(r"\pard\li160\ri160\sb90\sa90 {\f1\highlight4 ")
            }
            Event::End(TagEnd::CodeBlock) => out.push_str(r"}\par\pard\sa130 "),
            Event::Code(value) => {
                out.push_str(r"{\f1\highlight4 ");
                text(&mut out, &value);
                out.push('}');
            }
            Event::Start(Tag::BlockQuote(_)) => out.push_str(r"{\pard\li260\ri120\cf5 "),
            Event::End(TagEnd::BlockQuote(_)) => out.push_str(r"}\pard\sa130 "),
            Event::Start(Tag::List(start)) => lists.push(start),
            Event::End(TagEnd::List(_)) => {
                lists.pop();
                out.push_str(r"\pard\sa130 ");
            }
            Event::Start(Tag::Item) => {
                let _ = write!(out, r"\pard\li{}\fi-240\sa45 ", 300 * lists.len());
                if let Some(Some(number)) = lists.last_mut() {
                    let _ = write!(out, "{number}. ");
                    *number = number.saturating_add(1);
                } else {
                    out.push_str(r"\u8226? ");
                }
            }
            Event::End(TagEnd::Item) => out.push_str(r"\par "),
            Event::TaskListMarker(checked) => {
                out.push_str(if checked { r"\u9745? " } else { r"\u9744? " })
            }
            Event::Start(Tag::Table(columns)) => table.alignments = columns,
            Event::Start(Tag::TableHead) => table.start_row(&mut out, true),
            Event::Start(Tag::TableRow) => table.start_row(&mut out, false),
            Event::Start(Tag::TableCell) => table.start_cell(&mut out),
            Event::End(TagEnd::TableCell) => {
                out.push_str(r"}\cell ");
                table.column += 1;
            }
            Event::End(TagEnd::TableHead | TagEnd::TableRow) => out.push_str(r"\row "),
            Event::End(TagEnd::Table) => out.push_str(r"\pard\sa130\par "),
            Event::Rule => {
                out.push_str(r"\pard\sa120\brdrb\brdrs\brdrcf3\brdrw12 \par\pard\sa130 ")
            }
            Event::SoftBreak => out.push(' '),
            Event::HardBreak => out.push_str(r"\line "),
            Event::Text(value) | Event::Html(value) | Event::InlineHtml(value) => {
                text(&mut out, &value)
            }
            _ => {}
        }
    }
    out.push('}');
    Frame { rtf: out, images }
}

#[derive(Default)]
struct Table {
    alignments: Vec<Alignment>,
    width: i32,
    column: usize,
    header: bool,
}

impl Table {
    fn start_row(&mut self, out: &mut String, header: bool) {
        self.header = header;
        self.column = 0;
        let width = (self.width / self.alignments.len().max(1) as i32).max(360);
        out.push_str(r"\trowd\trgaph90\trleft0");
        for column in 1..=self.alignments.len() as i32 {
            for edge in ["t", "l", "b", "r"] {
                let _ = write!(out, r"\clbrdr{edge}\brdrs\brdrw12\brdrcf3");
            }
            if header {
                out.push_str(r"\clcbpat4");
            }
            let _ = write!(out, r"\cellx{}", column * width);
        }
        out.push(' ');
    }

    fn start_cell(&self, out: &mut String) {
        out.push_str(r"\pard\intbl\sa80\sb80");
        out.push_str(match self.alignments.get(self.column) {
            Some(Alignment::Center) => r"\qc {",
            Some(Alignment::Right) => r"\qr {",
            _ => r"\ql {",
        });
        if self.header {
            out.push_str(r"\b ");
        }
    }
}

fn text(out: &mut String, value: &str) {
    for unit in value.encode_utf16() {
        match unit {
            10 => out.push_str(r"\line "),
            13 => {}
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
}
