use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    io,
    ops::Range,
};

use quick_xml::{
    Reader, XmlVersion,
    escape::{escape, resolve_predefined_entity},
    events::{BytesStart, Event},
};

use crate::editor::Theme;

type Changes = BTreeMap<&'static str, Option<String>>;
const MAX_THEME_BYTES: usize = 8 * 1024 * 1024;
pub(super) const MAX_USER_WORDS: usize = 64 * 1024;

pub(super) struct Catalog {
    source: String,
    pub(super) groups: Vec<Group>,
    changes: BTreeMap<usize, (Range<usize>, Changes)>,
    words: BTreeMap<usize, WordEdit>,
}

pub(super) struct Group {
    pub(super) name: String,
    pub(super) lexer: Option<Range<usize>>,
    pub(super) styles: Vec<Style>,
}

pub(super) struct Style {
    pub(super) name: String,
    pub(super) node: Range<usize>,
    pub(super) keywords: Option<Range<usize>>,
}

struct WordEdit {
    node: Range<usize>,
    body: Range<usize>,
    text: String,
}

#[derive(Default)]
pub(super) struct Values {
    pub(super) foreground: String,
    pub(super) background: String,
    pub(super) color_flags: u8,
    pub(super) font: String,
    pub(super) size: String,
    pub(super) font_flags: u8,
    pub(super) keywords: String,
}

impl Catalog {
    pub(super) fn parse(source: &str) -> io::Result<Self> {
        if source.len() > MAX_THEME_BYTES {
            return Err(invalid("Theme XML exceeds 8 MiB."));
        }
        Theme::from_xml(source)?;
        let mut reader = Reader::from_str(source);
        let mut groups = vec![Group {
            name: "Global Styles".into(),
            lexer: None,
            styles: Vec::new(),
        }];
        let mut in_globals = false;
        let mut in_lexers = false;
        let mut active = None;
        loop {
            let start = reader.buffer_position() as usize;
            let event = reader.read_event().map_err(invalid)?;
            let end = reader.buffer_position() as usize;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(node) | Event::Empty(node) => match node.name().as_ref() {
                    "GlobalStyles" => in_globals = !empty,
                    "LexerStyles" => in_lexers = !empty,
                    "LexerType" if in_lexers => {
                        let name = attr(&node, "desc")?
                            .or(attr(&node, "name")?)
                            .unwrap_or_default();
                        active = (!empty).then_some(groups.len());
                        groups.push(Group {
                            name,
                            lexer: Some(start..end),
                            styles: Vec::new(),
                        });
                    }
                    "WidgetStyle" if in_globals => {
                        let name = attr(&node, "name")?.unwrap_or_default();
                        groups[0].styles.push(Style {
                            name,
                            node: start..end,
                            keywords: None,
                        });
                    }
                    "WordsStyle" if in_lexers => {
                        if let Some(index) = active {
                            let name = attr(&node, "name")?.unwrap_or_default();
                            let keywords = if attr(&node, "keywordClass")?.is_some() {
                                let stop = if empty {
                                    end
                                } else {
                                    reader.read_to_end(node.name()).map_err(invalid)?.end as usize
                                };
                                Some(end..stop)
                            } else {
                                None
                            };
                            groups[index].styles.push(Style {
                                name,
                                node: start..end,
                                keywords,
                            });
                        }
                    }
                    _ => {}
                },
                Event::End(node) => match node.name().as_ref() {
                    "GlobalStyles" => in_globals = false,
                    "LexerStyles" => in_lexers = false,
                    "LexerType" => active = None,
                    _ => {}
                },
                Event::Eof => break,
                _ => {}
            }
        }
        Ok(Self {
            source: source.into(),
            groups,
            changes: BTreeMap::new(),
            words: BTreeMap::new(),
        })
    }

    pub(super) fn has_changes(&self) -> bool {
        !self.changes.is_empty() || !self.words.is_empty()
    }

    pub(super) fn extensions(&self, group: usize) -> io::Result<String> {
        self.groups[group].lexer.as_ref().map_or_else(
            || Ok(String::new()),
            |node| self.value(node, "ext").map(Option::unwrap_or_default),
        )
    }

    pub(super) fn defaults(&self, group: usize, style: usize) -> io::Result<(String, String)> {
        let Some(node) = self.groups[group].lexer.as_ref() else { return Ok(Default::default()); };
        let name = self.value(node, "name")?.unwrap_or_default();
        let class = self.groups[group].styles.get(style)
            .map(|style| self.value(&style.node, "keywordClass")).transpose()?.flatten();
        Ok(crate::editor::Editor::style_defaults(&name, class.as_deref()))
    }

    pub(super) fn description(&self, group: usize, style: usize) -> io::Result<String> {
        let Some(style) = self.groups[group].styles.get(style) else { return Ok(String::new()); };
        Ok(self.value(&style.node, "desc")?.unwrap_or_else(|| style.name.clone()))
    }

    pub(super) fn values(&self, group: usize, style: usize) -> io::Result<Values> {
        let Some(style) = self.groups[group].styles.get(style) else {
            return Ok(Values::default());
        };
        let value = |key| self.value(&style.node, key);
        Ok(Values {
            foreground: value("fgColor")?.unwrap_or_default(),
            background: value("bgColor")?.unwrap_or_default(),
            color_flags: value("colorStyle")?
                .and_then(|value| value.parse().ok())
                .unwrap_or(3),
            font: value("fontName")?.unwrap_or_default(),
            size: value("fontSize")?.unwrap_or_default(),
            font_flags: value("fontStyle")?
                .and_then(|value| value.parse().ok())
                .unwrap_or(0),
            keywords: if let Some(edit) = self.words.get(&style.node.start) {
                edit.text.clone()
            } else if let Some(body) = &style.keywords {
                keyword_body(&self.source[body.clone()])?.0
            } else {
                String::new()
            },
        })
    }

    pub(super) fn update(
        &mut self,
        group: usize,
        style: usize,
        extensions: String,
        values: Values,
    ) -> io::Result<bool> {
        let previous = self.values(group, style)?;
        let current_ext = self.extensions(group)?;
        let mut updates = Vec::new();
        let mut word_update = None;
        let extensions = normalized(extensions)?;
        if let Some(lexer) = self.groups[group].lexer.clone()
            && extensions.as_deref().unwrap_or_default() != current_ext
        {
            updates.push((lexer, "ext", extensions));
        }
        if let Some(style) = self.groups[group].styles.get(style) {
            if let Some(body) = &style.keywords {
                let text = values.keywords.replace("\r\n", "\n");
                let text = text.trim().to_owned();
                if text != previous.keywords {
                    if text.len() > MAX_USER_WORDS
                        || text.chars().any(|character| {
                            (character.is_control() && !matches!(character, '\r' | '\n' | '\t'))
                                || matches!(character, '\u{fffe}' | '\u{ffff}')
                        })
                    {
                        return Err(invalid(
                            "User keywords contain invalid text or exceed 64 KiB.",
                        ));
                    }
                    word_update = Some(WordEdit {
                        node: style.node.clone(),
                        body: body.clone(),
                        text,
                    });
                }
            }
            for (key, before, after) in [
                ("fgColor", previous.foreground, values.foreground),
                ("bgColor", previous.background, values.background),
                ("fontName", previous.font, values.font),
                ("fontSize", previous.size, values.size),
            ] {
                let mut after = normalized(after)?;
                if after.as_deref().unwrap_or_default() == before {
                    continue;
                }
                if matches!(key, "fgColor" | "bgColor")
                    && let Some(color) = &mut after
                {
                    let rgb = parse_rgb(color)
                        .ok_or_else(|| invalid("Enter a six-digit hexadecimal color."))?;
                    *color = format!("{rgb:06X}");
                }
                if key == "fontSize"
                    && after
                        .as_deref()
                        .is_some_and(|size| size.parse::<u16>().is_err())
                {
                    return Err(invalid("Enter a whole-number font size or leave it blank."));
                }
                updates.push((style.node.clone(), key, after));
            }
            for (key, before, after, mask) in [
                ("colorStyle", previous.color_flags, values.color_flags, 3),
                ("fontStyle", previous.font_flags, values.font_flags, 7),
            ] {
                let after = (before & !mask) | (after & mask);
                if after != before {
                    updates.push((style.node.clone(), key, Some(after.to_string())));
                }
            }
        }
        let changed = !updates.is_empty() || word_update.is_some();
        for (node, key, value) in updates {
            self.set(node, key, value)?;
        }
        if let Some(edit) = word_update {
            if keyword_body(&self.source[edit.body.clone()])?.0 == edit.text {
                self.words.remove(&edit.node.start);
            } else {
                self.words.insert(edit.node.start, edit);
            }
        }
        Ok(changed)
    }

    pub(super) fn render(&self) -> io::Result<String> {
        let mut xml = self.source.clone();
        let offsets: BTreeSet<_> = self
            .changes
            .keys()
            .chain(self.words.keys())
            .copied()
            .collect();
        for offset in offsets.into_iter().rev() {
            let attrs = self.changes.get(&offset);
            let words = self.words.get(&offset);
            let range = attrs
                .map(|(range, _)| range)
                .or_else(|| words.map(|edit| &edit.node))
                .expect("changed node range");
            let (node, empty) = self.read_node(range)?;
            let name = node.name();
            if let Some(edit) = words.filter(|_| !empty) {
                let retained = keyword_body(&self.source[edit.body.clone()])?.1;
                xml.replace_range(
                    edit.body.clone(),
                    &format!("{}{retained}", escape(&edit.text)),
                );
                if attrs.is_none() {
                    continue;
                }
            }
            let edits = attrs.map(|(_, edits)| edits);
            let mut rendered = BytesStart::new(name.as_ref());
            for attr in node.attributes() {
                let mut attr = attr.map_err(invalid)?;
                if !edits.is_some_and(|edits| edits.contains_key(attr.key.as_ref())) {
                    if attr.value.contains('"') {
                        attr.value = Cow::Owned(attr.value.replace('"', "&quot;"));
                    }
                    rendered.push_attribute(attr);
                }
            }
            for (key, value) in edits.into_iter().flatten() {
                if let Some(value) = value {
                    rendered.push_attribute((*key, value.as_str()));
                }
            }
            let replacement = if let Some(edit) = words.filter(|_| empty) {
                format!("<{}>{}</{}>", &*rendered, escape(&edit.text), name.as_ref())
            } else {
                format!("<{}{}>", &*rendered, if empty { " /" } else { "" })
            };
            xml.replace_range(range.clone(), &replacement);
        }
        let mut reader = Reader::from_str(&xml);
        if let Event::Decl(decl) = reader.read_event().map_err(invalid)?
            && decl
                .encoding()
                .transpose()
                .map_err(invalid)?
                .is_some_and(|encoding| !encoding.eq_ignore_ascii_case("UTF-8"))
        {
            let version = decl.version().map_err(invalid)?;
            let standalone = decl.standalone().transpose().map_err(invalid)?;
            let replacement = if let Some(standalone) = standalone {
                format!(
                    "<?xml version=\"{version}\" encoding=\"UTF-8\" standalone=\"{standalone}\"?>"
                )
            } else {
                format!("<?xml version=\"{version}\" encoding=\"UTF-8\"?>")
            };
            let end = reader.buffer_position() as usize;
            xml.replace_range(..end, &replacement);
        }
        Ok(xml)
    }

    fn read_node(&self, range: &Range<usize>) -> io::Result<(BytesStart<'_>, bool)> {
        let mut reader = Reader::from_str(&self.source[range.clone()]);
        match reader.read_event().map_err(invalid)? {
            Event::Start(node) => Ok((node, false)),
            Event::Empty(node) => Ok((node, true)),
            _ => Err(invalid("Could not read the theme style.")),
        }
    }

    fn value(&self, range: &Range<usize>, key: &str) -> io::Result<Option<String>> {
        if let Some(value) = self
            .changes
            .get(&range.start)
            .and_then(|(_, changes)| changes.get(key))
        {
            return Ok(value.clone());
        }
        attr(&self.read_node(range)?.0, key)
    }

    fn set(
        &mut self,
        range: Range<usize>,
        key: &'static str,
        value: Option<String>,
    ) -> io::Result<()> {
        let original = attr(&self.read_node(&range)?.0, key)?;
        if original == value {
            if let Some((_, edits)) = self.changes.get_mut(&range.start) {
                edits.remove(key);
                if edits.is_empty() {
                    self.changes.remove(&range.start);
                }
            }
        } else {
            self.changes
                .entry(range.start)
                .or_insert_with(|| (range, BTreeMap::new()))
                .1
                .insert(key, value);
        }
        Ok(())
    }
}

pub(super) fn parse_rgb(value: &str) -> Option<u32> {
    let value = value.trim();
    let value = value.strip_prefix('#').unwrap_or(value);
    (value.len() == 6)
        .then(|| u32::from_str_radix(value, 16).ok())
        .flatten()
}

fn normalized(value: String) -> io::Result<Option<String>> {
    let value = value.trim();
    if value.chars().any(|character| {
        (character.is_control() && character != '\t')
            || matches!(character, '\u{fffe}' | '\u{ffff}')
    }) {
        return Err(invalid("The theme field contains an invalid character."));
    }
    Ok((!value.is_empty()).then(|| value.to_owned()))
}

fn keyword_body(xml: &str) -> io::Result<(String, String)> {
    let mut reader = Reader::from_str(xml);
    let mut text = String::new();
    let mut other = String::new();
    loop {
        let start = reader.buffer_position() as usize;
        match reader.read_event().map_err(invalid)? {
            Event::Text(value) => text.push_str(&value.xml_content(XmlVersion::Explicit1_0)),
            Event::CData(value) => text.push_str(&value.xml_content(XmlVersion::Explicit1_0)),
            Event::GeneralRef(reference) => {
                if let Some(character) = reference.resolve_char_ref().map_err(invalid)? {
                    text.push(character);
                } else if let Some(value) = resolve_predefined_entity(reference.as_ref()) {
                    text.push_str(value);
                } else {
                    return Err(invalid("Unknown entity in user keywords."));
                }
            }
            Event::Eof => break,
            event => {
                if let Event::Start(child) = event {
                    reader.read_to_end(child.name()).map_err(invalid)?;
                }
                other.push_str(&xml[start..reader.buffer_position() as usize]);
            }
        }
    }
    Ok((text.trim().to_owned(), other))
}

fn attr(node: &BytesStart<'_>, key: &str) -> io::Result<Option<String>> {
    node.try_get_attribute(key)
        .map_err(invalid)?
        .map(|attribute| {
            attribute
                .normalized_value(XmlVersion::Explicit1_0)
                .map(|value| value.trim().to_owned())
                .map_err(invalid)
        })
        .transpose()
        .map(|value| value.filter(|value| !value.is_empty()))
}

fn invalid(message: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?><NotepadPlus><LexerStyles><LexerType name="python" desc="Python" ext="pyx" unknown="retain"><WordsStyle name="KEYWORD" desc="A descriptive role" styleID="5" keywordClass="instre1" fgColor="123456" bgColor="FFFFFF" colorStyle="131" fontStyle="128" fontName="" fontSize="12">original<!-- keep this --></WordsStyle></LexerType></LexerStyles><GlobalStyles><WidgetStyle name="Default Style" fgColor="000000" bgColor="FFFFFF"/></GlobalStyles></NotepadPlus>"#;
    #[test]
    fn style_edits_preserve_unknown_fields_flags_comments_and_utf8_keywords() -> io::Result<()> {
        let mut catalog = Catalog::parse(XML)?;
        let mut values = catalog.values(1,0)?;
        values.foreground = "#aAbBcC".into(); values.font_flags = 1; values.color_flags = 1;
        values.keywords = "alpha 한글 & beta".into();
        assert!(catalog.update(1,0,"pyw".into(),values)?);
        let result = catalog.render()?;
        assert!(result.contains("unknown=\"retain\""));
        assert!(result.contains("<!-- keep this -->"));
        let round = Catalog::parse(&result)?;
        let values = round.values(1,0)?;
        assert_eq!(values.foreground,"AABBCC"); assert_eq!(values.font_flags,129); assert_eq!(values.color_flags,129);
        assert_eq!(values.keywords,"alpha 한글 & beta");
        assert_eq!(round.extensions(1)?,"pyw");
        assert_eq!(round.description(1,0)?,"A descriptive role");
        Ok(())
    }
    #[test]
    fn invalid_edit_does_not_commit_extensions_or_keywords() -> io::Result<()> {
        let mut catalog = Catalog::parse(XML)?;
        let mut values = catalog.values(1,0)?;
        values.foreground="ZZZZZZ".into(); values.keywords="replacement".into();
        assert!(catalog.update(1,0,"different".into(),values).is_err());
        assert!(!catalog.has_changes()); assert_eq!(catalog.render()?,XML);
        Ok(())
    }
}
