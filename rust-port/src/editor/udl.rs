use std::{
    borrow::Cow,
    ffi::{CStr, CString},
    io,
    path::Path,
    sync::atomic::{AtomicI32, Ordering},
};

use quick_xml::{
    Reader,
    escape::resolve_predefined_entity,
    events::{BytesStart, Event},
};

use super::{
    CreateLexer, Editor, LEGACY_USER_LANGUAGE, OverrideFlags, PLAIN_TEXT, SCI_SETILEXER,
    SCI_SETKEYWORDS, SCI_STARTSTYLING, Theme, detection,
    theme::{ThemeStyle, attribute, number, required_attribute},
};

const SCI_GETLEXER: u32 = 4002;
const SCI_GETPROPERTYINT: u32 = 4010;
const SCLEX_USER: isize = 152;
const MAX_KEYWORD_BYTES: usize = 30_720;
const LANGUAGE_KEY: &CStr = c"userDefine.udlName";
const BUFFER_KEY: &CStr = c"userDefine.currentBufferID";

// LexUser receives some lists as properties. The others are positional, with
// property-backed lists omitted from the slot count, as in setUserLexer().
const KEYWORD_PROPERTIES: &[(&str, &CStr)] = &[
    ("Comments", c"userDefine.comments"),
    ("Numbers, prefix1", c"userDefine.numberPrefix1"),
    ("Numbers, prefix2", c"userDefine.numberPrefix2"),
    ("Numbers, extras1", c"userDefine.numberExtras1"),
    ("Numbers, extras2", c"userDefine.numberExtras2"),
    ("Numbers, suffix1", c"userDefine.numberSuffix1"),
    ("Numbers, suffix2", c"userDefine.numberSuffix2"),
    ("Numbers, range", c"userDefine.numberRange"),
    ("Numbers, prefixes", c"userDefine.numberPrefix2"),
    ("Numbers, extras with prefixes", c"userDefine.numberExtras2"),
    ("Numbers, suffixes", c"userDefine.numberSuffix2"),
    ("Numbers, additional", c"userDefine.numberRange"),
    ("Operators1", c"userDefine.operators1"),
    ("Folders in code1, open", c"userDefine.foldersInCode1Open"),
    (
        "Folders in code1, middle",
        c"userDefine.foldersInCode1Middle",
    ),
    ("Folders in code1, close", c"userDefine.foldersInCode1Close"),
    ("Delimiters", c"userDefine.delimiters"),
];

const KEYWORD_LISTS: &[&str] = &[
    "Operators2",
    "Folders in code2, open",
    "Folders in code2, middle",
    "Folders in code2, close",
    "Folders in comment, open",
    "Folders in comment, middle",
    "Folders in comment, close",
    "Keywords1",
    "Keywords2",
    "Keywords3",
    "Keywords4",
    "Keywords5",
    "Keywords6",
    "Keywords7",
    "Keywords8",
];

// Position matches the SCE_USER_STYLE_* IDs in the vendored SciLexer.h.
const STYLE_NAMES: &[&str] = &[
    "DEFAULT",
    "COMMENTS",
    "LINE COMMENTS",
    "NUMBERS",
    "KEYWORDS1",
    "KEYWORDS2",
    "KEYWORDS3",
    "KEYWORDS4",
    "KEYWORDS5",
    "KEYWORDS6",
    "KEYWORDS7",
    "KEYWORDS8",
    "OPERATORS",
    "FOLDER IN CODE1",
    "FOLDER IN CODE2",
    "FOLDER IN COMMENT",
    "DELIMITERS1",
    "DELIMITERS2",
    "DELIMITERS3",
    "DELIMITERS4",
    "DELIMITERS5",
    "DELIMITERS6",
    "DELIMITERS7",
    "DELIMITERS8",
];

#[derive(Debug)]
pub struct UserLanguage {
    name: String,
    extensions: Vec<String>,
    dark: bool,
    legacy: bool,
    cache_key: i32,
    properties: Vec<(CString, CString)>,
    keywords: Vec<(usize, CString)>,
    styles: Vec<ThemeStyle>,
}

impl Drop for UserLanguage {
    fn drop(&mut self) {
        crate::user_lexer::forget_language(self.cache_key);
    }
}

impl UserLanguage {
    pub fn from_xml(xml: &str) -> io::Result<Vec<Self>> {
        let mut reader = Reader::from_str(xml);
        let mut languages = Vec::new();
        loop {
            match reader.read_event().map_err(invalid_udl)? {
                Event::Start(node) if node.name().as_ref() == "UserLang" => {
                    languages.push(Self::read(&mut reader, &node)?);
                }
                Event::Empty(node) if node.name().as_ref() == "UserLang" => {
                    languages.push(Self::empty(&node)?);
                }
                Event::Eof => break,
                _ => {}
            }
        }
        if languages.is_empty() {
            return Err(invalid_udl("expected at least one UserLang definition"));
        }
        Ok(languages)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn extensions(&self) -> impl Iterator<Item = &str> {
        self.extensions.iter().map(String::as_str)
    }

    pub(crate) fn keyword_groups() -> impl Iterator<Item = &'static str> {
        KEYWORD_PROPERTIES
            .iter()
            .map(|(name, _)| *name)
            .chain(KEYWORD_LISTS.iter().copied())
    }

    pub(crate) fn style_names() -> &'static [&'static str] {
        STYLE_NAMES
    }

    pub fn for_path<'a>(languages: &'a [Self], path: &Path, dark: bool) -> Option<&'a Self> {
        let extension = detection::extension(path)?.to_lowercase();
        let filename = path.file_name()?.to_str()?.to_lowercase();
        let mut fallback = None;
        for language in languages {
            if language
                .extensions
                .iter()
                .any(|candidate| candidate == &extension || candidate == &filename)
            {
                if language.dark == dark {
                    return Some(language);
                }
                fallback = Some(language);
            }
        }
        fallback
    }

    pub const fn legacy_id() -> isize {
        LEGACY_USER_LANGUAGE
    }

    fn empty(node: &BytesStart<'_>) -> io::Result<Self> {
        let name = required_attribute(node, "name")?;
        let version = attribute(node, "udlVersion")?.unwrap_or_default();
        let legacy = version.is_empty() || version == "1.0";
        if !legacy && !version.starts_with("2.") {
            return Err(invalid_udl(format!(
                "{name}: unsupported UDL version {version}"
            )));
        }
        let extensions = attribute(node, "ext")?
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();

        // The vendored lexer caches token definitions under an integer key.
        // Allocate a new key for each import, even if it reuses a previous name.
        static NEXT_KEY: AtomicI32 = AtomicI32::new(1);
        let mut cache_key = NEXT_KEY.load(Ordering::Relaxed);
        loop {
            let next = cache_key
                .checked_add(1)
                .ok_or_else(|| invalid_udl("no more user language cache identifiers"))?;
            match NEXT_KEY.compare_exchange_weak(
                cache_key,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(current) => cache_key = current,
            }
        }
        Ok(Self {
            name,
            extensions,
            dark: xml_yes(node, "darkModeTheme")?,
            legacy,
            cache_key,
            properties: Vec::new(),
            keywords: Vec::new(),
            styles: Vec::new(),
        })
    }

    fn read(reader: &mut Reader<&[u8]>, node: &BytesStart<'_>) -> io::Result<Self> {
        let mut language = Self::empty(node)?;
        loop {
            match reader.read_event().map_err(invalid_udl)? {
                Event::Start(node) if node.name().as_ref() == "Keywords" => {
                    let name = required_attribute(&node, "name")?;
                    let text = read_keyword_text(reader)?;
                    language.add_keywords(&name, text.trim())?;
                }
                Event::Start(node) | Event::Empty(node) => match node.name().as_ref() {
                    "Global" => language.read_global(&node)?,
                    "Prefix" => language.read_prefix(&node)?,
                    "WordsStyle" => language.read_style(&node)?,
                    "Keywords" => language.add_keywords(&required_attribute(&node, "name")?, "")?,
                    _ => {}
                },
                Event::End(node) if node.name().as_ref() == "UserLang" => return Ok(language),
                Event::Eof => return Err(invalid_udl("UserLang was not closed")),
                _ => {}
            }
        }
    }

    fn read_global(&mut self, node: &BytesStart<'_>) -> io::Result<()> {
        for (name, key) in [
            ("caseIgnored", c"userDefine.isCaseIgnored"),
            ("allowFoldOfComments", c"userDefine.allowFoldOfComments"),
            ("foldCompact", c"userDefine.foldCompact"),
        ] {
            if xml_yes(node, name)? {
                self.properties.push((key.to_owned(), c"1".to_owned()));
            }
        }
        for (name, key) in [
            ("forcePureLC", c"userDefine.forcePureLC"),
            ("decimalSeparator", c"userDefine.decimalSeparator"),
        ] {
            if let Some(value) = number::<u8>(node, name)? {
                self.properties.push((key.to_owned(), decimal(value)));
            }
        }
        Ok(())
    }

    fn read_prefix(&mut self, node: &BytesStart<'_>) -> io::Result<()> {
        for index in 1..=8 {
            if xml_yes(node, &format!("Keywords{index}"))?
                || self.legacy && index <= 4 && xml_yes(node, &format!("words{index}"))?
            {
                let key = CString::new(format!("userDefine.prefixKeywords{index}"))
                    .expect("generated prefix property");
                self.properties.push((key, c"1".to_owned()));
            }
        }
        Ok(())
    }

    fn read_style(&mut self, node: &BytesStart<'_>) -> io::Result<()> {
        let name = required_attribute(node, "name")?;
        let name = Self::current_style_name(&name);
        if let Some(id) = STYLE_NAMES.iter().position(|style| *style == name) {
            let mut style = ThemeStyle::read(node, false)?;
            style.id = id as u8;
            if let Some(nesting) = number::<i32>(node, "nesting")? {
                let key = CString::new(format!("userDefine.nesting.{id:02}"))
                    .expect("generated nesting property");
                self.properties.push((key, decimal(nesting)));
            }
            self.styles.push(style);
        }
        Ok(())
    }

    fn add_keywords(&mut self, name: &str, text: &str) -> io::Result<()> {
        let (name, text) = Self::current_keywords(name, text, self.legacy);
        if text.len() >= MAX_KEYWORD_BYTES {
            return Err(invalid_udl(format!(
                "{}: {name} exceeds the UDL keyword list limit",
                self.name
            )));
        }
        if let Some((_, key)) = KEYWORD_PROPERTIES
            .iter()
            .find(|(candidate, _)| *candidate == name)
        {
            self.properties.push((
                (*key).to_owned(),
                CString::new(text.into_owned()).map_err(invalid_udl)?,
            ));
        } else if let Some(slot) = KEYWORD_LISTS
            .iter()
            .position(|candidate| *candidate == name)
        {
            self.keywords.push((slot, quoted_keywords(&text)?));
        }
        Ok(())
    }

    pub(crate) fn current_keywords<'a>(
        name: &'a str,
        text: &'a str,
        legacy: bool,
    ) -> (&'a str, Cow<'a, str>) {
        let name = match name {
            "Operators" => "Operators1",
            "Folder+" => "Folders in code1, open",
            "Folder-" => "Folders in code1, close",
            "Words1" => "Keywords1",
            "Words2" => "Keywords2",
            "Words3" => "Keywords3",
            "Words4" => "Keywords4",
            "Numbers, prefixes" => "Numbers, prefix2",
            "Numbers, extras with prefixes" => "Numbers, extras2",
            "Numbers, suffixes" => "Numbers, suffix2",
            "Numbers, additional" => "Numbers, range",
            name => name,
        };
        if name == "Comment" {
            let mut converted = String::new();
            for word in text.split_ascii_whitespace() {
                let (kind, body) = word.split_at(word.floor_char_boundary(1));
                converted.push_str(match kind {
                    "0" => "00",
                    "1" => "03",
                    "2" => "04",
                    _ => kind,
                });
                converted.push_str(body);
                converted.push(' ');
            }
            converted.push_str("01 02");
            return ("Comments", Cow::Owned(converted));
        }
        if legacy && name == "Delimiters" && !text.is_empty() {
            let tokens: Vec<_> = text.chars().take(6).collect();
            let converted = (0..24)
                .map(|index| {
                    let token = match (index / 3, index % 3) {
                        (group @ 0..=2, 0) => tokens.get(group),
                        (group @ 0..=2, 2) => tokens.get(group + 3),
                        _ => None,
                    }
                    .filter(|&&token| token != '0');
                    token.map_or_else(
                        || format!("{index:02}"),
                        |token| format!("{index:02}{token}"),
                    )
                })
                .collect::<Vec<_>>()
                .join(" ");
            return (name, Cow::Owned(converted));
        }
        (name, Cow::Borrowed(text))
    }

    pub(crate) fn current_style_name(name: &str) -> &str {
        match name {
            "FOLDEROPEN" | "FOLDERCLOSE" => "FOLDER IN CODE1",
            "KEYWORD1" => "KEYWORDS1",
            "KEYWORD2" => "KEYWORDS2",
            "KEYWORD3" => "KEYWORDS3",
            "KEYWORD4" => "KEYWORDS4",
            "COMMENT" => "COMMENTS",
            "COMMENT LINE" => "LINE COMMENTS",
            "NUMBER" => "NUMBERS",
            "OPERATOR" => "OPERATORS",
            "DELIMINER1" => "DELIMITERS1",
            "DELIMINER2" => "DELIMITERS2",
            "DELIMINER3" => "DELIMITERS3",
            name => name,
        }
    }
}

impl Editor {
    pub fn set_user_language(
        &self,
        language: &UserLanguage,
        document_key: i32,
        theme: Option<&Theme>,
    ) -> bool {
        self.set_user_language_with_overrides(
            language,
            document_key,
            theme,
            OverrideFlags::default(),
        )
    }

    pub fn set_user_language_with_overrides(
        &self,
        language: &UserLanguage,
        document_key: i32,
        theme: Option<&Theme>,
        overrides: OverrideFlags,
    ) -> bool {
        let key_matches = |key: &CStr, value: i32| {
            self.send(SCI_GETPROPERTYINT, key.as_ptr() as usize, 0) == value as isize
        };
        let already_configured = self.send(SCI_GETLEXER, 0, 0) == SCLEX_USER
            && key_matches(LANGUAGE_KEY, language.cache_key)
            && key_matches(BUFFER_KEY, document_key);
        if !already_configured {
            // The Scintilla document owns the lexer. All views of this document
            // use its lexer properties and the same nested-token cache entry.
            let lexer = unsafe { CreateLexer(c"user".as_ptr()) };
            if lexer.is_null() {
                return false;
            }
            self.send(SCI_SETILEXER, 0, lexer as isize);
            self.lexer_property(LANGUAGE_KEY, &decimal(language.cache_key));
            self.lexer_property(BUFFER_KEY, &decimal(document_key));
            for (key, value) in &language.properties {
                self.lexer_property(key, value);
            }
            for (slot, words) in &language.keywords {
                self.send(SCI_SETKEYWORDS, *slot, words.as_ptr() as isize);
            }
            // Regenerate LexUser's cache from BOF when a definition changes.
            self.send(SCI_STARTSTYLING, 0, 0);
        }
        self.configure_folding();
        self.apply_user_theme_with_overrides(language, theme, overrides);
        true
    }

    pub fn apply_user_theme_with_overrides(
        &self,
        language: &UserLanguage,
        theme: Option<&Theme>,
        overrides: OverrideFlags,
    ) {
        self.apply_theme_with_overrides(theme, None, Some(PLAIN_TEXT.0), overrides);
        let theme = theme.unwrap_or_else(|| Theme::original_default());
        for style in &language.styles {
            self.apply_syntax_style(usize::from(style.id), style, theme, overrides);
        }
    }
}

fn xml_yes(node: &BytesStart<'_>, name: &str) -> io::Result<bool> {
    Ok(attribute(node, name)?.is_some_and(|value| value.eq_ignore_ascii_case("yes")))
}

fn decimal(value: impl std::fmt::Display) -> CString {
    CString::new(value.to_string()).expect("numeric UDL property")
}

fn read_keyword_text(reader: &mut Reader<&[u8]>) -> io::Result<String> {
    let mut text = String::new();
    loop {
        match reader.read_event().map_err(invalid_udl)? {
            Event::Text(value) => text.push_str(value.as_ref()),
            Event::CData(value) => text.push_str(value.as_ref()),
            Event::GeneralRef(reference) => {
                if let Some(character) = reference.resolve_char_ref().map_err(invalid_udl)? {
                    text.push(character);
                } else if let Some(value) = resolve_predefined_entity(reference.as_ref()) {
                    text.push_str(value);
                } else {
                    return Err(invalid_udl("unknown entity in keyword list"));
                }
            }
            Event::Comment(_) => {}
            Event::End(node) if node.name().as_ref() == "Keywords" => return Ok(text),
            _ => return Err(invalid_udl("expected text in keyword list")),
        }
    }
}

fn quoted_keywords(text: &str) -> io::Result<CString> {
    // LexUser uses different sentinels for spaces inside single and double
    // quotes. The ordinary WordList splitter only sees spaces outside them.
    let bytes = text.as_bytes();
    let mut result = Vec::with_capacity(bytes.len());
    let mut quote = None;
    let mut token_started = false;
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        let next = bytes.get(index + 1).copied();
        if byte == b'\\' && next.is_some_and(|next| matches!(next, b'\\' | b'\'' | b'"')) {
            result.push(bytes[index + 1]);
            token_started = true;
            index += 2;
            continue;
        }
        if matches!(byte, b'\'' | b'"') && (quote.is_none() || quote == Some(byte)) {
            quote = if quote.is_some() { None } else { Some(byte) };
            token_started = false;
        } else if let Some(quote) = quote {
            if byte > b' ' {
                result.push(byte);
                token_started = true;
            } else if token_started && next.is_some_and(|next| next > b' ' && next != quote) {
                result.push(if quote == b'"' { b'\x0b' } else { b'\x08' });
            }
        } else {
            result.push(byte);
        }
        index += 1;
    }
    if quote.is_some() {
        return Err(invalid_udl("unterminated quote in keyword list"));
    }
    CString::new(result).map_err(invalid_udl)
}

fn invalid_udl(reason: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("Invalid UDL XML: {reason}"),
    )
}
