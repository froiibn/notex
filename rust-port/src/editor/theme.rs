use std::{collections::BTreeMap, ffi::CString, io, path::Path, sync::OnceLock};

use quick_xml::{
    Reader, XmlVersion,
    escape::resolve_predefined_entity,
    events::{BytesStart, Event},
};
use serde::{Deserialize, Serialize};

const DEFAULT_XML: &str = include_str!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/PowerEditor/src/stylers.model.xml"));
include!(concat!(env!("OUT_DIR"), "/bundled_themes.rs"));

#[derive(Clone, Debug, Default)]
pub struct Theme {
    widgets: BTreeMap<String, ThemeStyle>,
    lexers: BTreeMap<String, Vec<ThemeStyle>>,
    extension_overrides: Vec<(String, String)>,
    keyword_overrides: BTreeMap<String, Vec<(String, CString)>>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct OverrideFlags {
    pub foreground: bool,
    pub background: bool,
    pub font: bool,
    pub font_size: bool,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct ThemeStyle {
    pub(super) id: u8,
    pub(super) foreground: Option<u32>,
    pub(super) background: Option<u32>,
    pub(super) font: Option<CString>,
    pub(super) font_size: Option<u16>,
    pub(super) font_flags: Option<u8>,
}

impl Theme {
    pub fn bundled() -> impl Iterator<Item = (&'static str, &'static str)> {
        std::iter::once(("Default", DEFAULT_XML)).chain(BUNDLED_THEMES.iter().copied())
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let (xml, _) = crate::document::load(path)?;
        Self::from_xml(&xml)
    }

    pub fn from_xml(xml: &str) -> io::Result<Self> {
        let mut reader = Reader::from_str(xml);
        reader.config_mut().expand_empty_elements = true;
        let mut theme = Self::default();
        let mut root = false;
        let mut in_widgets = false;
        let mut in_lexers = false;
        let mut lexer = None;
        loop {
            match reader.read_event().map_err(invalid_theme)? {
                Event::Start(node) | Event::Empty(node) => match node.name().as_ref() {
                    "NotepadPlus" if !root => root = true,
                    "GlobalStyles" if root => in_widgets = true,
                    "LexerStyles" if root => in_lexers = true,
                    "WidgetStyle" if in_widgets => {
                        let name = required_attribute(&node, "name")?.to_ascii_lowercase();
                        theme.widgets.insert(name, ThemeStyle::read(&node, false)?);
                    }
                    "LexerType" if in_lexers => {
                        let name = required_attribute(&node, "name")?.to_ascii_lowercase();
                        if let Some(extensions) = attribute(&node, "ext")? {
                            theme.extension_overrides.push((name.clone(), extensions));
                        }
                        lexer = Some(name);
                    }
                    "WordsStyle" if in_lexers => {
                        let language = lexer
                            .as_ref()
                            .ok_or_else(|| invalid_theme("WordsStyle requires a LexerType"))?;
                        theme
                            .lexers
                            .entry(language.clone())
                            .or_default()
                            .push(ThemeStyle::read(&node, true)?);
                        if let Some(class) = attribute(&node, "keywordClass")?
                            && let Some(words) = read_user_words(&mut reader, &node)?
                        {
                            theme
                                .keyword_overrides
                                .entry(language.clone())
                                .or_default()
                                .push((class, words));
                        }
                    }
                    _ => {}
                },
                Event::End(node) => match node.name().as_ref() {
                    "GlobalStyles" => in_widgets = false,
                    "LexerStyles" => in_lexers = false,
                    "LexerType" => lexer = None,
                    "NotepadPlus" => root = false,
                    _ => {}
                },
                Event::Eof => break,
                _ => {}
            }
        }
        if theme.widgets.is_empty()
            && theme.lexers.is_empty()
            && theme.extension_overrides.is_empty()
        {
            return Err(invalid_theme(
                "expected GlobalStyles or LexerStyles in the theme XML",
            ));
        }
        Ok(theme)
    }

    pub(super) fn original_default() -> &'static Self {
        static THEME: OnceLock<Theme> = OnceLock::new();
        THEME.get_or_init(|| Self::from_xml(DEFAULT_XML).expect("bundled default theme is valid"))
    }

    pub(crate) fn default_dark() -> &'static Self {
        static DARK: OnceLock<Theme> = OnceLock::new();
        DARK.get_or_init(|| {
            let (_, xml) = Self::bundled()
                .find(|(name, _)| *name == "DarkModeDefault")
                .expect("bundled dark theme");
            Self::from_xml(xml).expect("bundled dark theme is valid")
        })
    }

    pub(crate) fn workbench(dark: bool) -> &'static Self {
        static LIGHT: OnceLock<Theme> = OnceLock::new();
        static DARK: OnceLock<Theme> = OnceLock::new();
        let slot = if dark { &DARK } else { &LIGHT };
        slot.get_or_init(|| {
            use crate::workbench::rgb;
            let mut theme = if dark {
                Self::default_dark()
            } else {
                Self::original_default()
            }
            .clone();
            let (canvas, text, faint, line, selection, guide, caret) = if dark {
                (
                    0x1e1e1e, 0xd4d4d4, 0x858585, 0x252526, 0x264f78, 0x383838, 0xc4d8ff,
                )
            } else {
                (
                    0xffffff, 0x28303b, 0x69717e, 0xf4f7fc, 0xd6e4fa, 0xd8dde5, 0x2f5fbd,
                )
            };
            let previous_canvas = theme
                .widget("default style")
                .and_then(|style| style.background);
            for style in theme.lexers.values_mut().flatten() {
                if style.background == previous_canvas {
                    style.background = Some(rgb(canvas));
                }
            }
            for (name, foreground, background) in [
                ("default style", text, canvas),
                ("line number margin", faint, canvas),
                ("indent guideline style", guide, canvas),
                ("fold margin", canvas, canvas),
                ("fold", faint, canvas),
                ("fold active", caret, canvas),
                ("current line background colour", text, line),
                ("selected text colour", text, selection),
                ("multi-selected text color", text, selection),
                ("caret colour", caret, canvas),
                ("edge colour", guide, canvas),
                ("white space symbol", faint, canvas),
            ] {
                let widget = theme.widgets.entry(name.to_owned()).or_default();
                widget.foreground = Some(rgb(foreground));
                widget.background = Some(rgb(background));
            }
            // The current result row is the editor's current line.
            if let Some(current) = theme
                .lexers
                .get_mut("searchresult")
                .and_then(|styles| styles.iter_mut().find(|style| style.id == 6))
            {
                current.background = Some(rgb(line));
            }
            let default = theme
                .widgets
                .get_mut("default style")
                .expect("workbench document style");
            default.font = Some(c"Consolas".to_owned());
            default.font_size = Some(11);
            theme
        })
    }

    pub(super) fn widget(&self, name: &str) -> Option<&ThemeStyle> {
        self.widgets.get(name)
    }

    pub fn edge_color(theme: Option<&Self>) -> u32 {
        theme
            .unwrap_or_else(|| Self::original_default())
            .widget("edge colour")
            .and_then(|style| style.foreground)
            .unwrap_or(0xc0_c0_c0)
    }

    pub fn eol_color(theme: Option<&Self>) -> u32 {
        theme
            .unwrap_or_else(|| Self::original_default())
            .widget("eol custom color")
            .and_then(|style| style.foreground)
            .unwrap_or(0xc0_c0_c0)
    }

    pub fn tab_background(theme: Option<&Self>, index: u8, dark: bool) -> Option<u32> {
        let styles = if dark {
            [
                "tab color dark mode 1",
                "tab color dark mode 2",
                "tab color dark mode 3",
                "tab color dark mode 4",
                "tab color dark mode 5",
            ]
        } else {
            [
                "tab color 1",
                "tab color 2",
                "tab color 3",
                "tab color 4",
                "tab color 5",
            ]
        };
        let name = styles.get(usize::from(index))?;
        theme
            .and_then(|theme| theme.widget(name))
            .and_then(|style| style.background)
            .or_else(|| Self::original_default().widget(name)?.background)
    }

    pub fn mark_backgrounds(theme: Option<&Self>) -> [u32; 5] {
        [
            "mark style 1",
            "mark style 2",
            "mark style 3",
            "mark style 4",
            "mark style 5",
        ]
        .map(|name| {
            theme
                .and_then(|theme| theme.widget(name))
                .and_then(|style| style.background)
                .or_else(|| Self::original_default().widget(name)?.background)
                .unwrap_or_default()
        })
    }

    pub(crate) fn finder_colors(
        theme: Option<&Self>,
        overrides: OverrideFlags,
        dark: bool,
        high_contrast: bool,
    ) -> Option<crate::search::result_theme::Colors> {
        use crate::search::result_theme::{Colors, Pair};

        if high_contrast {
            return None;
        }
        let fallback = if dark {
            Self::default_dark()
        } else {
            Self::original_default()
        };
        let theme = theme.unwrap_or(fallback);
        let pair = |style: Option<&ThemeStyle>, base: Option<&ThemeStyle>, default: Pair| {
            Pair::new(
                style
                    .and_then(|style| style.foreground)
                    .or_else(|| base.and_then(|style| style.foreground))
                    .unwrap_or(default.text),
                style
                    .and_then(|style| style.background)
                    .or_else(|| base.and_then(|style| style.background))
                    .unwrap_or(default.background),
            )
        };
        let mut body = pair(
            theme.widget("default style"),
            fallback.widget("default style"),
            Pair::new(0, 0xff_ffff),
        );
        if let Some(global) = theme.widget("global override") {
            if overrides.foreground {
                body.text = global.foreground.unwrap_or(body.text);
            }
            if overrides.background {
                body.background = global.background.unwrap_or(body.background);
            }
        }
        let style = |id| pair(theme.finder_style(id), fallback.finder_style(id), body);
        let selection = pair(
            theme.widget("selected text colour"),
            fallback.widget("selected text colour"),
            body,
        );
        Some(Colors {
            body,
            search: style(1),
            file: style(2),
            line_number: style(3).text,
            hit: style(4),
            selection: Pair::new(body.text, selection.background),
            caret: style(6).background,
        })
    }

    fn finder_style(&self, id: u8) -> Option<&ThemeStyle> {
        self.lexers
            .get("searchresult")?
            .iter()
            .find(|style| style.id == id)
    }

    pub(super) fn lexer(&self, name: &str) -> Option<&[ThemeStyle]> {
        self.lexers
            .get(&name.to_ascii_lowercase())
            .map(Vec::as_slice)
    }

    pub(super) fn extension_overrides(&self) -> impl Iterator<Item = (&str, &str)> {
        self.extension_overrides
            .iter()
            .map(|(language, extensions)| (language.as_str(), extensions.as_str()))
    }

    pub(super) fn keyword_overrides(
        &self,
        language: &str,
    ) -> impl Iterator<Item = (&str, &std::ffi::CStr)> {
        self.keyword_overrides
            .get(language)
            .into_iter()
            .flatten()
            .map(|(class, words)| (class.as_str(), words.as_c_str()))
    }
}

fn read_user_words(
    reader: &mut Reader<&[u8]>,
    node: &BytesStart<'_>,
) -> io::Result<Option<CString>> {
    let mut text = String::new();
    loop {
        match reader.read_event().map_err(invalid_theme)? {
            Event::Text(value) => text.push_str(&value.xml_content(XmlVersion::Explicit1_0)),
            Event::CData(value) => text.push_str(&value.xml_content(XmlVersion::Explicit1_0)),
            Event::GeneralRef(reference) => {
                if let Some(character) = reference.resolve_char_ref().map_err(invalid_theme)? {
                    text.push(character);
                } else if let Some(value) = resolve_predefined_entity(reference.as_ref()) {
                    text.push_str(value);
                } else {
                    return Err(invalid_theme("unknown entity in user keywords"));
                }
            }
            Event::Start(child) => {
                reader.read_to_end(child.name()).map_err(invalid_theme)?;
            }
            Event::End(end) if end.name() == node.name() => break,
            Event::Eof => return Err(invalid_theme("unclosed keyword style")),
            _ => {}
        }
    }
    let text = text.trim();
    if text.is_empty() {
        Ok(None)
    } else {
        CString::new(text).map(Some).map_err(invalid_theme)
    }
}

impl ThemeStyle {
    pub(super) fn read(node: &BytesStart<'_>, require_id: bool) -> io::Result<Self> {
        let id = if require_id {
            required_attribute(node, "styleID")?
                .parse()
                .map_err(invalid_theme)?
        } else {
            // Global roles are identified by name. Older themes assign message
            // numbers above 255 to widgets such as the caret.
            0
        };
        let color_flags: u8 = number(node, "colorStyle")?.unwrap_or(3);
        let foreground = color(node, "fgColor", color_flags & 1 != 0)?;
        let background = color(node, "bgColor", color_flags & 2 != 0)?;
        let font = attribute(node, "fontName")?
            .map(CString::new)
            .transpose()
            .map_err(invalid_theme)?;
        let font_size = number(node, "fontSize")?.filter(|size| *size != 0);
        let font_flags = number(node, "fontStyle")?;
        Ok(Self {
            id,
            foreground,
            background,
            font,
            font_size,
            font_flags,
        })
    }
}

pub(super) fn attribute(node: &BytesStart<'_>, name: &str) -> io::Result<Option<String>> {
    node.try_get_attribute(name)
        .map_err(invalid_theme)?
        .map(|attribute| {
            attribute
                .normalized_value(XmlVersion::Explicit1_0)
                .map_err(invalid_theme)
        })
        .transpose()
        .map(|value| {
            value
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        })
}

pub(super) fn required_attribute(node: &BytesStart<'_>, name: &str) -> io::Result<String> {
    attribute(node, name)?.ok_or_else(|| invalid_theme(format!("missing {name} attribute")))
}

pub(super) fn number<T: std::str::FromStr>(
    node: &BytesStart<'_>,
    name: &str,
) -> io::Result<Option<T>> {
    attribute(node, name)?
        .map(|value| {
            value
                .parse()
                .map_err(|_| invalid_theme(format!("invalid {name} value {value:?}")))
        })
        .transpose()
}

fn color(node: &BytesStart<'_>, name: &str, enabled: bool) -> io::Result<Option<u32>> {
    if !enabled {
        return Ok(None);
    }
    attribute(node, name)?
        .map(|value| {
            let rgb = value.trim_start_matches('#');
            if rgb.len() != 6 {
                return Err(invalid_theme(format!("invalid {name} color {value:?}")));
            }
            let rgb = u32::from_str_radix(rgb, 16).map_err(invalid_theme)?;
            Ok(((rgb & 0xff) << 16) | (rgb & 0xff00) | (rgb >> 16))
        })
        .transpose()
}

fn invalid_theme(reason: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("Invalid theme XML: {reason}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finder_uses_original_default_and_dark_result_roles() {
        let flags = OverrideFlags::default();
        let light = Theme::finder_colors(None, flags, false, false).unwrap();
        let dark = Theme::finder_colors(None, flags, true, false).unwrap();
        assert_eq!(light.body.background, 0xff_ffff);
        assert_eq!(light.search.background, 0xff_bbbb);
        assert_eq!(light.file.background, 0xd5_ffd5);
        assert_eq!(light.hit.background, 0xbf_ffff);
        assert_eq!(dark.body.background, 0x3f_3f3f);
        assert_eq!(dark.hit.text, 0x8c_e0cc);
        assert_eq!(dark.selection.background, 0x58_5858);
        assert_eq!(Theme::finder_colors(None, flags, true, true), None);
    }

    #[test]
    fn finder_uses_theme_roles_and_global_override_when_requested() {
        let custom = Theme::from_xml(
            r#"<NotepadPlus>
                <LexerStyles><LexerType name="searchResult">
                    <WordsStyle name="Hit Word" styleID="4" fgColor="123456" bgColor="ABCDEF"/>
                </LexerType></LexerStyles>
                <GlobalStyles>
                    <WidgetStyle name="Default Style" fgColor="111111" bgColor="222222"/>
                    <WidgetStyle name="Global override" fgColor="D1D2D3" bgColor="D4D5D6"/>
                </GlobalStyles>
            </NotepadPlus>"#,
        )
        .unwrap();
        let flags = OverrideFlags {
            foreground: true,
            ..OverrideFlags::default()
        };
        let finder = Theme::finder_colors(Some(&custom), flags, true, false).unwrap();
        assert_eq!(finder.body.text, 0xd3_d2d1);
        assert_eq!(finder.body.background, 0x22_2222);
        assert_eq!(finder.hit.text, 0x56_3412);
        assert_eq!(finder.hit.background, 0xef_cdab);
        assert_eq!(Theme::finder_colors(Some(&custom), flags, true, true), None);
    }
}
