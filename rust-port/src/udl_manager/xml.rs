use std::{borrow::Cow, io, ops::Range};

use quick_xml::{
    Reader, XmlVersion,
    escape::{escape, resolve_predefined_entity},
    events::{BytesStart, Event},
};

use crate::editor::UserLanguage;

pub(super) const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_LANGUAGES: usize = 256;
const MAX_KEYWORD_BYTES: usize = 30_720;
const GLOBAL_KEYS: &[&str] = &[
    "caseIgnored",
    "allowFoldOfComments",
    "foldCompact",
    "forcePureLC",
    "decimalSeparator",
];
const PREFIX_KEYS: &[&str] = &[
    "Keywords1",
    "Keywords2",
    "Keywords3",
    "Keywords4",
    "Keywords5",
    "Keywords6",
    "Keywords7",
    "Keywords8",
];
const STYLE_KEYS: &[&str] = &[
    "fgColor",
    "bgColor",
    "colorStyle",
    "fontName",
    "fontStyle",
    "fontSize",
    "nesting",
];

#[derive(Clone, Copy)]
pub(super) enum Field {
    Global,
    Prefix,
    Keywords(&'static str),
    Style(&'static str),
}

impl Field {
    pub(super) fn all() -> Vec<Self> {
        let mut fields = vec![Self::Global, Self::Prefix];
        let mut keywords: Vec<_> = UserLanguage::keyword_groups().collect();
        keywords.sort_by_key(|name| {
            if *name == "Comments" {
                (0, *name)
            } else if *name == "Delimiters" {
                (2, *name)
            } else {
                (1, *name)
            }
        });
        fields.extend(keywords.into_iter().map(Self::Keywords));
        fields.extend(UserLanguage::style_names().iter().copied().map(Self::Style));
        fields
    }

    pub(super) fn label(self) -> String {
        match self {
            Self::Global => "Options · General".into(),
            Self::Prefix => "Options · Keyword prefixes".into(),
            Self::Keywords(name) if name.starts_with("Keywords") => {
                format!("Keywords · Group {}", &name["Keywords".len()..])
            }
            Self::Keywords(name) => name.into(),
            Self::Style(name) => format!("Style · {name}"),
        }
    }

    pub(super) fn hint(self) -> &'static str {
        match self {
            Self::Global => {
                "Use yes or no for toggles. Line comment position and decimal separator use 0–2. Blank uses the default."
            }
            Self::Prefix => {
                "Use yes to match words by prefix for that group. Use no or leave the value blank for whole-word matching."
            }
            Self::Keywords("Comments") => {
                "Prefix tokens with 00 (line start), 01 (line continuation), 02 (line end), 03 (block start), or 04 (block end). Example: 00// 03/* 04*/"
            }
            Self::Keywords("Delimiters") => {
                "For each of eight groups, enter numbered opening, escape, and closing tokens. Example: 00\" 01\\ 02\". The next group uses 03, 04, and 05."
            }
            Self::Keywords(_) => {
                "Separate tokens with spaces or newlines. Quoted phrases are supported in numbered keyword groups."
            }
            Self::Style(_) => {
                "Colors use RGB hex (such as 2266AA). Color flags use 1 for foreground, 2 for background. Font flags use 1 bold, 2 italic, 4 underline. Add flags to combine them."
            }
        }
    }

    fn section(self) -> &'static str {
        match self {
            Self::Global | Self::Prefix => "Settings",
            Self::Keywords(_) => "KeywordLists",
            Self::Style(_) => "Styles",
        }
    }

    fn node(self) -> (&'static str, Option<&'static str>) {
        match self {
            Self::Global => ("Global", None),
            Self::Prefix => ("Prefix", None),
            Self::Keywords(name) => ("Keywords", Some(name)),
            Self::Style(name) => ("WordsStyle", Some(name)),
        }
    }

    fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Global => GLOBAL_KEYS,
            Self::Prefix => PREFIX_KEYS,
            Self::Keywords(_) => &[],
            Self::Style(_) => STYLE_KEYS,
        }
    }
}

#[derive(Clone)]
pub(super) struct Definition {
    pub(super) name: String,
    pub(super) origin: Option<String>,
    pub(super) xml: String,
}

impl Definition {
    pub(super) fn create(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            origin: None,
            xml: format!(
                "<NotepadPlus>\n    <UserLang name=\"{}\" ext=\"\" udlVersion=\"2.1\">\n        <Settings />\n        <KeywordLists />\n        <Styles />\n    </UserLang>\n</NotepadPlus>\n",
                escape(name),
            ),
        }
    }

    pub(super) fn export_xml(&self) -> io::Result<String> {
        let root = self.root()?;
        let mut sections = ["Settings", "KeywordLists", "Styles"];
        visit_nodes(&self.xml, root.body.clone(), |node| {
            for section in &mut sections {
                if *section == node.tag.name().as_ref() {
                    *section = "";
                }
            }
            Ok(())
        })?;
        let missing = sections
            .iter()
            .filter(|name| !name.is_empty())
            .map(|name| format!("<{name} />"))
            .collect::<Vec<_>>();
        let mut output = self.xml.clone();
        if !missing.is_empty() {
            let (range, body) = append_child(&root, &missing.join("\n        "))?;
            output.replace_range(range, &body);
        }
        Ok(output.replace("\r\n", "\n").replace('\r', "\n"))
    }

    pub(super) fn extensions(&self) -> io::Result<String> {
        Ok(self.root()?.attribute("ext")?.unwrap_or_default())
    }

    pub(super) fn set_identity(&mut self, name: String, extensions: &str) -> io::Result<()> {
        let name = name.trim();
        if name.is_empty() || !valid_xml_text(name) || name.contains(['\n', '\r', '\t']) {
            return Err(invalid(
                "Enter a language name without line breaks or control characters.",
            ));
        }
        if !valid_xml_text(extensions) {
            return Err(invalid(
                "File extensions contain an invalid control character.",
            ));
        }
        let root = self.root()?;
        let previous_ext = root.attribute("ext")?.unwrap_or_default();
        if self.name == name && previous_ext == extensions {
            return Ok(());
        }
        let replacement = root.tag_with(&[("name", name), ("ext", extensions)], root.empty)?;
        let start = root.start.clone();
        self.xml.replace_range(start, &replacement);
        self.name = name.to_owned();
        Ok(())
    }

    pub(super) fn field(&self, field: Field) -> io::Result<String> {
        let root = self.root()?;
        let node = self.field_node(field, &root)?.1;
        if let Field::Keywords(_) = field {
            return node.map_or_else(|| Ok(String::new()), |node| read_text(&self.xml[node.body]));
        }
        let mut lines = Vec::new();
        for key in field.keys() {
            let value = node
                .as_ref()
                .map(|node| node.attribute(key))
                .transpose()?
                .flatten();
            lines.push(format!("{key}={}", value.unwrap_or_default()));
        }
        Ok(lines.join("\n"))
    }

    pub(super) fn set_field(&mut self, field: Field, text: &str) -> io::Result<()> {
        if !valid_xml_text(text) {
            return Err(invalid("The field contains an invalid control character."));
        }
        let (tag, name) = field.node();
        let root = self.root()?;
        let (section, existing) = self.field_node(field, &root)?;
        let (target, replacement) = if let Field::Keywords(_) = field {
            if text.trim().len() >= MAX_KEYWORD_BYTES {
                return Err(invalid(
                    "The keyword group exceeds the UDL lexer size limit.",
                ));
            }
            let text = escape(text);
            match existing {
                Some(node) if !node.empty => {
                    let comments = keyword_comments(&self.xml[node.body.clone()])?;
                    (node.body, format!("{text}{comments}"))
                }
                Some(node) => (
                    node.full(),
                    format!("{}{text}</{tag}>", node.tag_with(&[], false)?),
                ),
                None => append(
                    &root,
                    section.as_ref(),
                    field.section(),
                    format!(
                        "<{tag} name=\"{}\">{text}</{tag}>",
                        name.unwrap_or_default()
                    ),
                )?,
            }
        } else {
            let mut values = field_values(field, text)?;
            if let Some(node) = existing {
                (node.start.clone(), node.tag_with(&values, node.empty)?)
            } else {
                if let Some(name) = name {
                    values.insert(0, ("name", name));
                }
                let tag = render_tag(&BytesStart::new(tag), &values, true)?;
                append(&root, section.as_ref(), field.section(), tag)?
            }
        };
        self.xml.replace_range(target, &replacement);
        Ok(())
    }

    fn root(&self) -> io::Result<Node<'_>> {
        language_nodes(&self.xml)?
            .1
            .into_iter()
            .next()
            .ok_or_else(|| invalid("A UserLang definition is required."))
    }

    fn field_node<'a>(
        &'a self,
        field: Field,
        root: &Node<'a>,
    ) -> io::Result<(Option<Node<'a>>, Option<Node<'a>>)> {
        let mut section = None;
        let mut value = None;
        let (tag, name) = field.node();
        visit_nodes(&self.xml, root.body.clone(), |node| {
            if node.tag.name().as_ref() == field.section() {
                visit_nodes(&self.xml, node.body.clone(), |child| {
                    if child.tag.name().as_ref() == tag
                        && (name.is_none() || child.attribute("name")?.as_deref() == name)
                    {
                        value = Some(child);
                    }
                    Ok(())
                })?;
                section = Some(node);
            }
            Ok(())
        })?;
        Ok((section, value))
    }
}

pub(super) fn merge(entries: &mut Vec<Definition>, xml: &str, existing: bool) -> io::Result<()> {
    if xml.len() > MAX_BYTES {
        return Err(invalid("Language XML exceeds 4 MiB."));
    }
    let (wrapper, nodes) = language_nodes(xml)?;
    if nodes.is_empty() {
        return Err(invalid("Expected at least one UserLang definition."));
    }
    let names: Vec<_> = nodes
        .iter()
        .map(|node| {
            node.attribute("name")?
                .map(|name| name.trim().to_owned())
                .filter(|name| !name.is_empty())
                .ok_or_else(|| invalid("A language name is required."))
        })
        .collect::<io::Result<_>>()?;
    // Keep normal wrapper metadata, including attribution comments, on each
    // export. For a large wrapper, keep that metadata once so splitting a
    // valid source cannot multiply the shared metadata by the language count.
    let metadata_size = xml.len() - nodes.iter().map(|node| node.full().len()).sum::<usize>();
    let repeat_metadata = metadata_size <= 8192
        && xml
            .len()
            .saturating_add(metadata_size.saturating_mul(nodes.len() - 1))
            <= MAX_BYTES;
    let metadata_index = names
        .iter()
        .rposition(|name| name == &names[0])
        .unwrap_or(0);
    let mut updated = entries.clone();
    for (index, (node, name)) in nodes.iter().zip(names).enumerate() {
        let xml = if wrapper.is_some() && (repeat_metadata || index == metadata_index) {
            let ranges = nodes
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != index)
                .map(|(_, node)| node.full());
            let mut result = String::new();
            let mut last = 0;
            for range in ranges {
                result.push_str(&xml[last..range.start]);
                last = range.end;
            }
            result.push_str(&xml[last..]);
            utf8_declaration(result)?
        } else {
            let wrapper = wrapper.unwrap_or("<NotepadPlus>");
            format!("{wrapper}\n{}\n</NotepadPlus>\n", &xml[node.full()])
        };
        let position = updated.iter().position(|item| item.name == name);
        let origin = match position {
            Some(position) => updated[position].origin.clone(),
            None => existing.then(|| name.clone()),
        };
        let xml = upgrade_language(xml)?;
        let item = Definition { name, origin, xml };
        if !existing {
            UserLanguage::from_xml(&item.xml)?;
        }
        if let Some(position) = position {
            updated[position] = item;
        } else {
            updated.push(item);
        }
        check_limits(&updated)?;
    }
    *entries = updated;
    Ok(())
}

fn upgrade_language(mut xml: String) -> io::Result<String> {
    let root = language_nodes(&xml)?
        .1
        .into_iter()
        .next()
        .ok_or_else(|| invalid("A UserLang definition is required."))?;
    let version = root.attribute("udlVersion")?.unwrap_or_default();
    let legacy = version.is_empty() || version == "1.0";
    let mut updates = Vec::new();
    if legacy || version == "2.0" {
        updates.push((
            root.start.clone(),
            root.tag_with(&[("udlVersion", "2.1")], root.empty)?,
        ));
    }
    visit_nodes(&xml, root.body.clone(), |section| {
        visit_nodes(&xml, section.body, |node| {
            let section_name = section.tag.name();
            let node_name = node.tag.name();
            match (section_name.as_ref(), node_name.as_ref()) {
                ("Settings", "Prefix") if legacy => {
                    let mut values = Vec::new();
                    for (old, new) in [
                        ("words1", "Keywords1"),
                        ("words2", "Keywords2"),
                        ("words3", "Keywords3"),
                        ("words4", "Keywords4"),
                    ] {
                        if let Some(value) = node.attribute(old)?
                            && node.attribute(new)?.is_none()
                        {
                            values.push((new, value));
                        }
                    }
                    if !values.is_empty() {
                        let values: Vec<_> = values
                            .iter()
                            .map(|(key, value)| (*key, value.as_str()))
                            .collect();
                        updates.push((node.start.clone(), node.tag_with(&values, node.empty)?));
                    }
                }
                ("KeywordLists", "Keywords") => {
                    if let Some(name) = node.attribute("name")? {
                        let text = read_text(&xml[node.body.clone()])?;
                        let (current, words) =
                            UserLanguage::current_keywords(&name, text.trim(), legacy);
                        if current != name || matches!(words, Cow::Owned(_)) {
                            let start = node.tag_with(&[("name", current)], node.empty)?;
                            let replacement = if node.empty {
                                start
                            } else {
                                let comments = keyword_comments(&xml[node.body.clone()])?;
                                format!(
                                    "{start}{words}{comments}</Keywords>",
                                    words = escape(words.as_ref())
                                )
                            };
                            updates.push((node.full(), replacement));
                        }
                    }
                }
                ("Styles", "WordsStyle") => {
                    if let Some(name) = node.attribute("name")? {
                        let current = UserLanguage::current_style_name(&name);
                        if current != name {
                            updates.push((
                                node.start.clone(),
                                node.tag_with(&[("name", current)], node.empty)?,
                            ));
                        }
                    }
                }
                _ => {}
            }
            Ok(())
        })
    })?;
    for (range, replacement) in updates.into_iter().rev() {
        xml.replace_range(range, &replacement);
    }
    Ok(xml)
}

pub(super) fn load_legacy(entries: &mut Vec<Definition>, xml: &str) {
    let Ok((Some(_), nodes)) = language_nodes(xml) else {
        return;
    };
    for node in nodes {
        let source = format!("<NotepadPlus>\n{}\n</NotepadPlus>\n", &xml[node.full()]);
        let mut definitions = Vec::new();
        if merge(&mut definitions, &source, false).is_err() {
            continue;
        }
        let Some(item) = definitions.pop() else {
            continue;
        };
        if entries.iter().any(|entry| entry.name == item.name) {
            continue;
        }
        entries.push(item);
        if check_limits(entries).is_err() {
            entries.pop();
            break;
        }
    }
}

pub(super) fn check_limits(entries: &[Definition]) -> io::Result<()> {
    if entries.len() > MAX_LANGUAGES {
        return Err(invalid(
            "The catalog can contain at most 256 user defined languages.",
        ));
    }
    if entries.iter().map(|entry| entry.xml.len()).sum::<usize>() > MAX_BYTES {
        return Err(invalid(
            "Language definitions exceed the catalog's 4 MiB limit.",
        ));
    }
    Ok(())
}

fn utf8_declaration(mut xml: String) -> io::Result<String> {
    let mut reader = Reader::from_str(&xml);
    let start = position(&reader);
    if let Event::Decl(_) = reader.read_event().map_err(invalid)? {
        let end = position(&reader);
        xml.replace_range(start..end, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
    }
    Ok(xml)
}

fn field_values(field: Field, text: &str) -> io::Result<Vec<(&str, &str)>> {
    let mut values = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| invalid("Enter each setting as name=value on its own line."))?;
        let key = key.trim();
        let value = value.trim();
        if !field.keys().contains(&key) {
            return Err(invalid(format!("Unknown setting {key:?}.")));
        }
        if values.iter().any(|(previous, _)| *previous == key) {
            return Err(invalid(format!("Enter {key} only once.")));
        }
        let valid = value.is_empty()
            || match key {
                "forcePureLC" | "decimalSeparator" => matches!(value, "0" | "1" | "2"),
                "fgColor" | "bgColor" => {
                    let color = value.strip_prefix('#').unwrap_or(value);
                    color.len() == 6 && color.bytes().all(|byte| byte.is_ascii_hexdigit())
                }
                "colorStyle" => value.parse::<u8>().is_ok_and(|flags| flags <= 3),
                "fontStyle" => value.parse::<u8>().is_ok_and(|flags| flags <= 7),
                "fontSize" => value.parse::<u16>().is_ok(),
                "nesting" => value.parse::<i32>().is_ok(),
                "fontName" => true,
                _ => value.eq_ignore_ascii_case("yes") || value.eq_ignore_ascii_case("no"),
            };
        if !valid {
            return Err(invalid(format!("Invalid value for {key}: {value:?}.")));
        }
        values.push((key, value));
    }
    Ok(values)
}

fn valid_xml_text(text: &str) -> bool {
    text.chars().all(|value| {
        matches!(value, '\t' | '\n' | '\r' | ' '..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}')
    })
}

#[derive(Debug)]
struct Node<'a> {
    tag: BytesStart<'a>,
    start: Range<usize>,
    body: Range<usize>,
    end: usize,
    empty: bool,
}

impl Node<'_> {
    fn full(&self) -> Range<usize> {
        self.start.start..self.end
    }

    fn attribute(&self, name: &str) -> io::Result<Option<String>> {
        self.tag
            .try_get_attribute(name)
            .map_err(invalid)?
            .map(|attribute| {
                attribute
                    .normalized_value(XmlVersion::Explicit1_0)
                    .map(|value| value.into_owned())
                    .map_err(invalid)
            })
            .transpose()
    }

    fn tag_with(&self, attributes: &[(&str, &str)], empty: bool) -> io::Result<String> {
        render_tag(&self.tag, attributes, empty)
    }
}

fn append(
    root: &Node<'_>,
    section: Option<&Node<'_>>,
    section_name: &str,
    tag: String,
) -> io::Result<(Range<usize>, String)> {
    if let Some(section) = section {
        return append_child(section, &tag);
    }
    append_child(
        root,
        &format!("<{section_name}>\n            {tag}\n        </{section_name}>"),
    )
}

fn append_child(parent: &Node<'_>, child: &str) -> io::Result<(Range<usize>, String)> {
    if parent.empty {
        let name = parent.tag.name();
        let name = name.as_ref();
        Ok((
            parent.full(),
            format!(
                "{}\n        {child}\n    </{name}>",
                parent.tag_with(&[], false)?
            ),
        ))
    } else {
        let end = parent.body.end;
        Ok((end..end, format!("\n        {child}\n    ")))
    }
}

fn render_tag(
    original: &BytesStart<'_>,
    changes: &[(&str, &str)],
    empty: bool,
) -> io::Result<String> {
    let name = original.name();
    let mut tag = BytesStart::new(name.as_ref());
    for attribute in original.attributes() {
        let mut attribute = attribute.map_err(invalid)?;
        if !changes
            .iter()
            .any(|(key, _)| *key == attribute.key.as_ref())
        {
            // A double quote may appear literally in a single-quoted source attribute.
            if attribute.value.contains('"') {
                attribute.value = Cow::Owned(attribute.value.replace('"', "&quot;"));
            }
            tag.push_attribute(attribute);
        }
    }
    for (key, value) in changes {
        tag.push_attribute((*key, *value));
    }
    Ok(format!("<{}{}>", &*tag, if empty { " /" } else { "" }))
}

fn language_nodes(xml: &str) -> io::Result<(Option<&str>, Vec<Node<'_>>)> {
    let mut first = true;
    let mut wrapper = None;
    let mut nodes = Vec::new();
    let mut reader = Reader::from_str(xml);
    loop {
        let start = position(&reader);
        let event = reader.read_event().map_err(invalid)?;
        let (tag, empty) = match event {
            Event::Start(tag) => (tag, false),
            Event::Empty(tag) => (tag, true),
            Event::Eof => break,
            _ => continue,
        };
        let name = tag.name();
        if first {
            first = false;
            if name.as_ref() == "NotepadPlus" && !empty {
                wrapper = Some(&xml[start..position(&reader)]);
            }
        }
        if name.as_ref() == "UserLang" {
            nodes.push(read_node(&mut reader, tag, empty, start, 0)?);
            if nodes.len() > MAX_LANGUAGES {
                return Err(invalid(
                    "The XML contains more than 256 user defined languages.",
                ));
            }
        }
    }
    Ok((wrapper, nodes))
}

fn visit_nodes<'a>(
    xml: &'a str,
    range: Range<usize>,
    mut visit: impl FnMut(Node<'a>) -> io::Result<()>,
) -> io::Result<()> {
    let offset = range.start;
    let mut reader = Reader::from_str(&xml[range]);
    loop {
        let start = position(&reader);
        let event = reader.read_event().map_err(invalid)?;
        match event {
            Event::Start(tag) => visit(read_node(&mut reader, tag, false, start, offset)?)?,
            Event::Empty(tag) => visit(read_node(&mut reader, tag, true, start, offset)?)?,
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}

fn read_node<'a>(
    reader: &mut Reader<&'a [u8]>,
    tag: BytesStart<'a>,
    empty: bool,
    start: usize,
    offset: usize,
) -> io::Result<Node<'a>> {
    let body_start = position(reader);
    let body_end = if empty {
        body_start
    } else {
        reader.read_to_end(tag.name()).map_err(invalid)?.end as usize
    };
    Ok(Node {
        tag,
        empty,
        start: start + offset..body_start + offset,
        body: body_start + offset..body_end + offset,
        end: position(reader) + offset,
    })
}

fn position(reader: &Reader<&[u8]>) -> usize {
    reader.buffer_position() as usize
}

fn read_text(xml: &str) -> io::Result<String> {
    let mut text = String::new();
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event().map_err(invalid)? {
            Event::Text(value) => text.push_str(value.as_ref()),
            Event::CData(value) => text.push_str(value.as_ref()),
            Event::GeneralRef(reference) => {
                if let Some(character) = reference.resolve_char_ref().map_err(invalid)? {
                    text.push(character);
                } else if let Some(value) = resolve_predefined_entity(reference.as_ref()) {
                    text.push_str(value);
                } else {
                    return Err(invalid("Unknown entity in keyword text."));
                }
            }
            Event::Comment(_) => {}
            Event::Eof => return Ok(text),
            _ => return Err(invalid("Expected plain text in the keyword group.")),
        }
    }
}

fn keyword_comments(xml: &str) -> io::Result<String> {
    let mut comments = String::new();
    let mut reader = Reader::from_str(xml);
    loop {
        let start = position(&reader);
        match reader.read_event().map_err(invalid)? {
            Event::Comment(_) => comments.push_str(&xml[start..position(&reader)]),
            Event::Eof => return Ok(comments),
            _ => {}
        }
    }
}

fn invalid(message: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}
