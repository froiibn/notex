use std::{
    ffi::{CStr, CString, c_char, c_void},
    path::Path,
};

use super::{
    Editor, SCI_SETMARGINS, SCI_SETMARGINTYPEN, SCI_SETMARGINWIDTHN, SCI_STYLECLEARALL,
    SCI_STYLESETFONT, SCI_STYLESETSIZE, SCI_TEXTWIDTH, STYLE_DEFAULT, STYLE_LINENUMBER,
};

#[path = "detection.rs"]
mod detection;
#[path = "keyword_classes.rs"]
mod keyword_classes;
#[path = "profile_languages.rs"]
mod profile_languages;
#[path = "theme.rs"]
mod theme;
#[path = "udl.rs"]
mod udl;
use profile_languages::Profile;
use theme::ThemeStyle;
pub use theme::{OverrideFlags, Theme};
pub use udl::UserLanguage;

// Message values come from the vendored scintilla/include/Scintilla.h.
const SCI_CLEARDOCUMENTSTYLE: u32 = 2005;
const SCI_STARTSTYLING: u32 = 2032;
const SCI_MARKERDEFINE: u32 = 2040;
const SCI_MARKERSETFORE: u32 = 2041;
const SCI_MARKERSETBACK: u32 = 2042;
const SCI_STYLESETFORE: u32 = 2051;
const SCI_STYLESETBACK: u32 = 2052;
const SCI_STYLESETBOLD: u32 = 2053;
const SCI_STYLESETITALIC: u32 = 2054;
const SCI_STYLERESETDEFAULT: u32 = 2058;
const SCI_STYLESETUNDERLINE: u32 = 2059;
const SCI_SETMARGINMASKN: u32 = 2244;
const SCI_GETMARGINMASKN: u32 = 2245;
const SCI_SETMARGINSENSITIVEN: u32 = 2246;
const SCI_GETMARGINS: u32 = 2253;
const SCI_SETFOLDMARGINCOLOUR: u32 = 2290;
const SCI_SETFOLDMARGINHICOLOUR: u32 = 2291;
const SCI_MARKERSETBACKSELECTED: u32 = 2292;
const SCI_SETAUTOMATICFOLD: u32 = 2663;
const SCI_SETELEMENTCOLOUR: u32 = 2753;
const SCI_SETCARETLINEVISIBLEALWAYS: u32 = 2655;
const SCI_SETCARETLINEFRAME: u32 = 2705;
const SCI_RESETELEMENTCOLOUR: u32 = 2755;
const SCI_SETPROPERTY: u32 = 4004;
const SCI_SETKEYWORDS: u32 = 4005;
const SCI_ALLOCATESUBSTYLES: u32 = 4020;
const SCI_GETSUBSTYLESSTART: u32 = 4021;
const SCI_SETIDENTIFIERS: u32 = 4024;
const SCI_SETILEXER: u32 = 4033;

const SC_MARGIN_SYMBOL: isize = 0;
const SC_MASK_FOLDERS: isize = 0xfe00_0000_u32 as isize;
const SC_AUTOMATICFOLD_SHOW: usize = 1;
const SC_AUTOMATICFOLD_CLICK: usize = 2;
const SC_AUTOMATICFOLD_CHANGE: usize = 4;
const SC_MARK_VLINE: isize = 9;
const SC_MARK_LCORNER: isize = 10;
const SC_MARK_TCORNER: isize = 11;
const SC_MARK_BOXPLUS: isize = 12;
const SC_MARK_BOXPLUSCONNECTED: isize = 13;
const SC_MARK_BOXMINUS: isize = 14;
const SC_MARK_BOXMINUSCONNECTED: isize = 15;
const SC_MARK_EMPTY: isize = 5;
const SC_MARK_ARROW: isize = 2;
const SC_MARK_ARROWDOWN: isize = 6;
const SC_MARK_MINUS: isize = 7;
const SC_MARK_PLUS: isize = 8;
const SC_MARK_LCORNERCURVE: isize = 16;
const SC_MARK_TCORNERCURVE: isize = 17;
const SC_MARK_CIRCLEPLUS: isize = 18;
const SC_MARK_CIRCLEPLUSCONNECTED: isize = 19;
const SC_MARK_CIRCLEMINUS: isize = 20;
const SC_MARK_CIRCLEMINUSCONNECTED: isize = 21;
const SCE_H_TAG: usize = 1;
const SCE_H_ATTRIBUTE: usize = 3;
const SCE_HJ_WORD: usize = 46;
const SCE_HPHP_WORD: usize = 121;
const SCE_HB_WORD: usize = 74;
const SCE_C_IDENTIFIER: usize = 11;
const SCE_P_IDENTIFIER: usize = 11;
const SCE_LUA_IDENTIFIER: usize = 11;
const SCE_GD_IDENTIFIER: usize = 11;

const SC_ELEMENT_LIST: usize = 0;
const SC_ELEMENT_LIST_BACK: usize = 1;
const SC_ELEMENT_LIST_SELECTED: usize = 2;
const SC_ELEMENT_LIST_SELECTED_BACK: usize = 3;
const SCI_CALLTIPSETBACK: u32 = 2205;
const SCI_CALLTIPSETFORE: u32 = 2206;
const SCI_CALLTIPSETFOREHLT: u32 = 2207;
const SC_ELEMENT_SELECTION_BACK: usize = 11;
const SC_ELEMENT_SELECTION_ADDITIONAL_BACK: usize = 13;
const SC_ELEMENT_SELECTION_INACTIVE_BACK: usize = 17;
const SC_ELEMENT_CARET: usize = 40;
const SC_ELEMENT_CARET_ADDITIONAL: usize = 41;
const SC_ELEMENT_CARET_LINE_BACK: usize = 50;
const SC_ELEMENT_WHITE_SPACE: usize = 60;

const FOLD_MARGIN: usize = 1;
const PLAIN_TEXT: (&str, &str) = ("normal", "Plain Text");

unsafe extern "system" {
    fn CreateLexer(name: *const c_char) -> *mut c_void;
}

pub fn native_lexer(name: &CStr) -> *mut c_void {
    unsafe { CreateLexer(name.as_ptr()) }
}

struct Language {
    name: &'static str,
    label: &'static str,
    legacy_id: isize,
    lexer: &'static CStr,
    extensions: &'static str,
    keywords: &'static [(usize, &'static CStr)],
    styles: &'static [Style],
}

#[derive(Clone, Copy)]
struct Style {
    id: u8,
    foreground: Option<u32>,
    background: Option<u32>,
    font_flags: u8,
}

include!(concat!(env!("OUT_DIR"), "/language_profiles.rs"));

// Upstream ships Markdown as a user language. Use Lexilla's Markdown lexer here.
const MARKDOWN: Language = Language {
    name: "markdown",
    label: "Markdown",
    legacy_id: LEGACY_USER_LANGUAGE,
    lexer: c"markdown",
    extensions: "md markdown mkd mdwn",
    keywords: &[],
    styles: &[
        markdown_style(2, 0x800080, 1),
        markdown_style(3, 0x800080, 1),
        markdown_style(4, 0x800080, 2),
        markdown_style(5, 0x800080, 2),
        markdown_style(6, 0x0000ff, 1),
        markdown_style(7, 0x0000ff, 1),
        markdown_style(8, 0x0000ff, 1),
        markdown_style(9, 0x0000ff, 1),
        markdown_style(10, 0x0000ff, 1),
        markdown_style(11, 0x0000ff, 1),
        markdown_style(13, 0x800040, 1),
        markdown_style(14, 0x800040, 1),
        markdown_style(15, 0x008000, 2),
        markdown_style(18, 0x0000ff, 4),
        markdown_style(19, 0x804000, 0),
        markdown_style(20, 0x804000, 0),
        markdown_style(21, 0x804000, 0),
    ],
};

const fn markdown_style(id: u8, rgb: u32, font_flags: u8) -> Style {
    Style {
        id,
        foreground: Some(((rgb & 0xff) << 16) | (rgb & 0xff00) | (rgb >> 16)),
        background: None,
        font_flags,
    }
}

impl Editor {
    pub fn supported_languages() -> impl Iterator<Item = (&'static str, &'static str)> {
        std::iter::once(PLAIN_TEXT)
            .chain(languages().map(|language| (language.name, language.label)))
    }

    pub fn save_file_types(
        theme: Option<&Theme>,
    ) -> impl Iterator<Item = (&'static str, &'static str, &'static str, &str)> {
        std::iter::once((PLAIN_TEXT.0, PLAIN_TEXT.1, "txt"))
            .chain(languages().map(|language| (language.name, language.label, language.extensions)))
            .map(move |(id, label, defaults)| {
                let overrides = theme
                    .and_then(|theme| {
                        theme
                            .extension_overrides()
                            .find_map(|(name, extensions)| (name == id).then_some(extensions))
                    })
                    .unwrap_or_default();
                let defaults = Profile::current().extensions(id).unwrap_or(defaults);
                (id, label, defaults, overrides)
            })
    }

    pub fn profile_language_tab_settings(name: &str) -> Option<(Option<i32>, bool)> {
        Profile::current().tabs(name)
    }

    pub(crate) fn style_defaults(name: &str, class: Option<&str>) -> (String, String) {
        let Some(language) = language_by_id(name) else { return Default::default(); };
        let profile = Profile::current();
        let family = if name == "json5" { "json" } else { name };
        let extensions = profile.extensions(family).unwrap_or(language.extensions).to_owned();
        let Some(class) = class else { return (extensions, String::new()); };
        let mut words = if profile.language_is_configured(family) {
            profile.words(family, class)
        } else if family == "php" && class.starts_with("substyle") {
            class.strip_prefix("substyle").and_then(|index| index.parse::<usize>().ok())
                .and_then(|index| index.checked_sub(1))
                .and_then(|index| PHP_SUBSTYLE_KEYWORDS.iter().find_map(|&(slot, words)| (slot == index).then_some(words)))
        } else {
            let lexer = language.lexer.to_str().unwrap_or_default();
            let slot = if lexer == "hypertext" {
                keyword_classes::HYPERTEXT_KEYWORDS.iter().find_map(|&(slot, source, keyword)|
                    (source == family && keyword == class).then_some(slot))
            } else { keyword_classes::keyword_index(lexer, class) };
            slot.and_then(|slot| language.keywords.iter().find_map(|&(index, words)| (index == slot).then_some(words)))
        };
        if matches!(language.lexer.to_str().unwrap_or_default(), "cpp" | "objc") && name != "rc"
            && keyword_classes::keyword_index(language.lexer.to_str().unwrap_or_default(), class) == Some(2)
            && (profile.language_is_configured("cpp") || words.is_none())
        {
            words = if profile.language_is_configured("cpp") { profile.words("cpp", "type2") }
                else { language_by_id("cpp").and_then(|cpp| cpp.keywords.iter().find_map(|&(slot, words)| (slot == 2).then_some(words))) };
        }
        (extensions, words.map_or_else(String::new, |words| words.to_string_lossy().into_owned()))
    }

    pub fn set_language(&self, id: &str) -> bool {
        if id == PLAIN_TEXT.0 {
            self.apply_language(None);
            return true;
        }
        let Some(language) = language_by_id(id) else {
            return false;
        };
        self.apply_language(Some(language));
        true
    }

    pub fn set_language_for_path(&self, path: Option<&Path>) {
        self.apply_language(path.and_then(language_for_path));
    }

    pub fn content_language_hint(text: &str, encoding: crate::document::Encoding) -> Option<&'static str> {
        detection::content_hint(text, encoding)
    }

    pub fn detect_language(
        path: Option<&Path>,
        hint: Option<&'static str>,
        theme: Option<&Theme>,
    ) -> Option<&'static str> {
        let theme = theme.unwrap_or_else(|| Theme::original_default());
        let mut explicit_plain = false;
        if let Some(path) = path {
            if let Some(extension) = detection::extension(path) {
                let override_id = theme.extension_overrides().find_map(|(name, extensions)| {
                    if detection::matches_extension(extensions, extension) {
                        theme_language_id(name)
                    } else {
                        None
                    }
                });
                if let Some(id) = override_id {
                    if id != PLAIN_TEXT.0 {
                        return Some(id);
                    }
                    explicit_plain = true;
                } else if let Some(id) = extension_language(extension) {
                    if id != PLAIN_TEXT.0 {
                        return Some(id);
                    }
                    explicit_plain = true;
                }
            }
            if let Some(name) = detection::special_name(path) {
                return Some(name);
            }
        }
        hint.or(explicit_plain.then_some(PLAIN_TEXT.0))
    }

    pub fn detect_external_language<'a>(
        path: &Path,
        theme: Option<&Theme>,
        lexers: &'a [crate::plugin_lexer::ExternalLexer],
    ) -> Option<&'a crate::plugin_lexer::ExternalLexer> {
        use crate::plugin_lexer::{ExternalLexer, style_order};

        let extension = detection::extension(path)?;
        let theme = theme.unwrap_or_else(|| Theme::original_default());
        let external_style = ExternalLexer::for_style_extension(extension, lexers);
        let builtin_style = theme
            .extension_overrides()
            .filter(|(_, extensions)| detection::matches_extension(extensions, extension))
            .filter_map(|(name, _)| theme_language_id(name))
            .filter_map(|name| Self::supported_languages().find(|(id, _)| *id == name))
            .map(|(_, label)| label)
            .min_by(|left, right| style_order(left, right));
        if let Some(lexer) = external_style
            && builtin_style.is_none_or(|label| style_order(lexer.description(), label).is_lt())
        {
            return Some(lexer);
        }
        if builtin_style.is_some() {
            return None;
        }
        ExternalLexer::for_default_extension(extension, lexers)
    }

    pub fn apply_theme_with_overrides(
        &self,
        theme: Option<&Theme>,
        path: Option<&Path>,
        explicit: Option<&str>,
        overrides: OverrideFlags,
    ) {
        let theme = match theme {
            Some(theme) => theme,
            None => Theme::original_default(),
        };
        let language = builtin_language(path, explicit, Some(theme));

        self.send(SCI_STYLERESETDEFAULT, 0, 0);
        self.send(
            SCI_STYLESETFONT,
            STYLE_DEFAULT,
            c"Consolas".as_ptr() as isize,
        );
        self.send(SCI_STYLESETSIZE, STYLE_DEFAULT, 11);
        self.check_monospaced();
        let default_style = theme.widget("default style");
        self.apply_syntax_style(
            STYLE_DEFAULT,
            default_style.unwrap_or(&ThemeStyle::default()),
            theme,
            overrides,
        );
        self.send(SCI_STYLECLEARALL, 0, 0);

        for (name, id) in [
            ("line number margin", STYLE_LINENUMBER),
            ("brace highlight style", 34),
            ("bad brace colour", 35),
            ("indent guideline style", 37),
        ] {
            if let Some(style) = theme.widget(name) {
                self.apply_theme_style(id, style);
            }
        }
        self.apply_theme_widgets(theme, default_style);

        if let Some(language) = language {
            self.apply_theme_keywords(language, theme);
            let style_names: &[&str] = match language.name {
                "asp" | "html" | "jsp" | "php" => &["html", "javascript", "php", "asp"],
                "json5" if theme.lexer("json5").is_none() => &["json"],
                name => &[name],
            };
            for name in style_names {
                if let Some(styles) = theme.lexer(name) {
                    for style in styles {
                        let id = usize::from(style.id);
                        if !(32..=39).contains(&id) {
                            self.apply_syntax_style(id, style, theme, overrides);
                        }
                    }
                } else if *name == "markdown" {
                    let dark = default_style
                        .and_then(|style| style.background)
                        .is_some_and(is_dark);
                    for style in language.styles {
                        let mut style = *style;
                        if dark {
                            style.foreground = Some(match style.id {
                                2..=5 => 0xf6_a0_c6,
                                15 => 0x95_da_a6,
                                19..=21 => 0x77_cd_ff,
                                _ => 0xf4_ad_8a,
                            });
                        }
                        let style = ThemeStyle {
                            id: style.id,
                            foreground: style.foreground,
                            background: style.background,
                            font: None,
                            font_size: None,
                            font_flags: Some(style.font_flags),
                        };
                        self.apply_syntax_style(usize::from(style.id), &style, theme, overrides);
                    }
                }
            }
        }
        self.refresh_line_number_margin();
        if self.send(SCI_GETMARGINS, 0, 0) > FOLD_MARGIN as isize {
            self.refresh_fold_margin_width();
        }
    }

    pub fn legacy_language_id(path: Option<&Path>, explicit: Option<&str>) -> isize {
        let language = match explicit {
            Some(id) => language_by_id(id),
            None => path.and_then(language_for_path),
        };
        language.map_or(LEGACY_PLAIN_TEXT, |language| language.legacy_id)
    }

    pub fn language_id_from_legacy(id: isize) -> Option<&'static str> {
        if id == LEGACY_PLAIN_TEXT {
            return Some(PLAIN_TEXT.0);
        }
        LANGUAGES
            .iter()
            .find(|language| language.legacy_id == id)
            .map(|language| language.name)
    }

    pub fn legacy_language_names(id: i32) -> (&'static str, &'static str) {
        usize::try_from(id)
            .ok()
            .and_then(|index| LEGACY_LANGUAGE_NAMES.get(index).copied())
            .unwrap_or(LEGACY_LANGUAGE_NAMES[LEGACY_PLAIN_TEXT as usize])
    }

    pub fn language_id_from_menu(command: u16) -> Option<&'static str> {
        let index = LEGACY_LANGUAGE_MENU
            .binary_search_by_key(&command, |&(id, _)| id)
            .ok()?;
        Self::language_id_from_legacy(LEGACY_LANGUAGE_MENU[index].1)
    }

    pub fn sync_builtin_folding(&self, path: Option<&Path>, explicit: Option<&str>) {
        // A cloned pane shares the document's lexer, but owns its fold gutter.
        if builtin_language(path, explicit, None).is_some_and(|language| language.lexer != c"null")
        {
            self.configure_fold_margin();
        } else {
            self.disable_fold_margin();
        }
    }

    pub fn configure_external_folding(&self, installed: bool) {
        if installed {
            self.configure_folding();
        } else {
            self.configure_fold_margin();
        }
    }

    fn apply_language(&self, language: Option<&Language>) {
        self.send(SCI_STYLECLEARALL, 0, 0);
        // Scintilla takes ownership of this ILexer5 pointer and releases it on replacement.
        let lexer = language
            .filter(|language| language.lexer != c"null")
            .map_or(std::ptr::null_mut(), |language| unsafe {
                CreateLexer(language.lexer.as_ptr())
            });
        self.send(SCI_SETILEXER, 0, lexer as isize);
        let Some(language) = language.filter(|_| !lexer.is_null()) else {
            self.disable_fold_margin();
            self.send(SCI_CLEARDOCUMENTSTYLE, 0, 0);
            return;
        };

        if let Some((base, count)) = regular_substyles(language.lexer.to_bytes()) {
            self.send(SCI_ALLOCATESUBSTYLES, base, count as isize);
        }
        match language.lexer.to_bytes() {
            b"cpp" => {
                self.lexer_property(c"lexer.cpp.track.preprocessor", c"0");
                match language.name {
                    "javascript.js" => self.lexer_property(c"lexer.cpp.backquoted.strings", c"2"),
                    "go" | "typescript" => {
                        self.lexer_property(c"lexer.cpp.backquoted.strings", c"1")
                    }
                    _ => {}
                }
            }
            b"json" => {
                self.lexer_property(c"lexer.json.escape.sequence", c"1");
                if language.name == "json5" {
                    self.lexer_property(c"lexer.json.allow.comments", c"1");
                }
            }
            b"hypertext" => {
                self.lexer_property(c"asp.default.language", c"2");
                self.lexer_property(c"fold.html", c"1");
                self.lexer_property(c"fold.hypertext.comment", c"1");
                self.configure_hypertext_substyles();
            }
            b"xml" => self.lexer_property(c"lexer.xml.allow.scripts", c"0"),
            _ => {}
        }
        self.apply_theme_keywords(language, Theme::original_default());
        for style in language.styles {
            self.apply_word_style(style);
        }
        self.configure_folding();

        // Restyle on demand as the view paints or scrolls, including lexers without keywords.
        self.send(SCI_STARTSTYLING, 0, 0);
    }

    fn configure_hypertext_substyles(&self) {
        // The original palette reserves the first 16 HTML substyles for tags,
        // attributes and JavaScript, then assigns eight to PHP words.
        for (base, count) in [(SCE_H_TAG, 4), (SCE_H_ATTRIBUTE, 4), (SCE_HJ_WORD, 8)] {
            self.send(SCI_ALLOCATESUBSTYLES, base, count);
        }
        self.send(SCI_ALLOCATESUBSTYLES, SCE_HPHP_WORD, 8);
        self.send(SCI_ALLOCATESUBSTYLES, SCE_HB_WORD, 8);
    }

    fn apply_theme_keywords(&self, language: &Language, theme: &Theme) {
        let lexer = language.lexer.to_str().unwrap_or_default();
        let mut additions: [Vec<&CStr>; 31] = std::array::from_fn(|_| Vec::new());
        let mut defaults: [Option<&CStr>; 31] = std::array::from_fn(|slot| {
            language
                .keywords
                .iter()
                .find_map(|&(id, words)| (id == slot).then_some(words))
        });
        let profile = Profile::current();
        if lexer == "hypertext" {
            for &(slot, family, class) in keyword_classes::HYPERTEXT_KEYWORDS {
                if profile.language_is_configured(family) {
                    defaults[slot] = profile.words(family, class);
                }
                additions[slot].extend(
                    theme
                        .keyword_overrides(family)
                        .filter(|(candidate, _)| *candidate == class)
                        .map(|(_, words)| words),
                );
            }
        } else {
            let defaults_family = if language.name == "json5" {
                "json"
            } else {
                language.name
            };
            if profile.language_is_configured(defaults_family) {
                defaults.fill(None);
                for (class, words) in profile.keyword_lists(defaults_family) {
                    if let Some(slot) = keyword_classes::keyword_index(lexer, class) {
                        defaults[slot] = Some(words);
                    }
                }
            }
            if matches!(lexer, "cpp" | "objc")
                && language.name != "rc"
                && (profile.language_is_configured("cpp") || defaults[2].is_none())
            {
                defaults[2] = if profile.language_is_configured("cpp") {
                    profile.words("cpp", "type2")
                } else {
                    language_by_id("cpp").and_then(|cpp| {
                        cpp.keywords
                            .iter()
                            .find_map(|&(slot, words)| (slot == 2).then_some(words))
                    })
                };
            }
            let family = if language.name == "json5" && theme.lexer("json5").is_none() {
                "json"
            } else {
                language.name
            };
            for (class, words) in theme.keyword_overrides(family) {
                if let Some(slot) = keyword_classes::keyword_index(lexer, class) {
                    additions[slot].push(words);
                }
            }
        }
        for (slot, words) in additions.into_iter().enumerate() {
            self.write_words(SCI_SETKEYWORDS, slot, defaults[slot], words.into_iter());
        }
        if lexer == "hypertext" {
            for (family, base, first, count) in [
                ("html", SCE_H_TAG, 0, 4),
                ("html", SCE_H_ATTRIBUTE, 4, 4),
                ("javascript", SCE_HJ_WORD, 0, 8),
                ("php", SCE_HPHP_WORD, 0, 8),
                ("asp", SCE_HB_WORD, 0, 8),
            ] {
                self.apply_substyle_keywords(theme, family, base, first, count);
            }
        } else if let Some((base, count)) = regular_substyles(language.lexer.to_bytes()) {
            self.apply_substyle_keywords(theme, language.name, base, 0, count);
        }
    }

    fn apply_substyle_keywords(
        &self,
        theme: &Theme,
        family: &str,
        base: usize,
        first: usize,
        count: usize,
    ) {
        let Ok(start) = usize::try_from(self.send(SCI_GETSUBSTYLESSTART, base, 0)) else {
            return;
        };
        for offset in 0..count {
            let profile = Profile::current();
            let defaults = if profile.language_is_configured(family) {
                profile.words(family, &format!("substyle{}", first + offset + 1))
            } else if family == "php" {
                PHP_SUBSTYLE_KEYWORDS
                    .iter()
                    .find_map(|&(slot, words)| (slot == offset).then_some(words))
            } else {
                None
            };
            let words = theme
                .keyword_overrides(family)
                .filter_map(|(class, words)| {
                    let index = class.strip_prefix("substyle")?.parse::<usize>().ok()?;
                    (index == first + offset + 1).then_some(words)
                });
            self.write_words(SCI_SETIDENTIFIERS, start + offset, defaults, words);
        }
    }

    fn write_words<'a>(
        &self,
        message: u32,
        slot: usize,
        defaults: Option<&CStr>,
        words: impl Iterator<Item = &'a CStr>,
    ) {
        let defaults = defaults.unwrap_or(c"");
        let mut words = words.peekable();
        if words.peek().is_none() {
            self.send(message, slot, defaults.as_ptr() as isize);
            return;
        }
        let mut combined = defaults.to_bytes().to_vec();
        for word in words {
            if !combined.is_empty() {
                combined.push(b' ');
            }
            combined.extend_from_slice(word.to_bytes());
        }
        let combined = CString::new(combined).expect("validated theme keyword lists");
        self.send(message, slot, combined.as_ptr() as isize);
    }

    fn configure_folding(&self) {
        self.lexer_property(c"fold", c"1");
        self.lexer_property(c"fold.compact", c"0");
        self.lexer_property(c"fold.comment", c"1");
        self.lexer_property(c"fold.preprocessor", c"1");
        self.configure_fold_margin();
    }

    fn configure_fold_margin(&self) {
        self.send(SCI_SETMARGINS, 2, 0);
        self.send(SCI_SETMARGINTYPEN, FOLD_MARGIN, SC_MARGIN_SYMBOL);
        self.send(SCI_SETMARGINMASKN, FOLD_MARGIN, SC_MASK_FOLDERS);
        self.send(SCI_SETMARGINSENSITIVEN, FOLD_MARGIN, 1);
        self.apply_fold_markers(crate::view_settings::FoldMarkers::Box);
        for marker in 25..=31 {
            self.send(SCI_MARKERSETFORE, marker, 0xff_ff_ff);
            self.send(SCI_MARKERSETBACK, marker, 0x70_70_70);
        }
        self.send(
            SCI_SETAUTOMATICFOLD,
            SC_AUTOMATICFOLD_SHOW | SC_AUTOMATICFOLD_CLICK | SC_AUTOMATICFOLD_CHANGE,
            0,
        );
    }

    pub fn apply_fold_markers(&self, style: crate::view_settings::FoldMarkers) {
        use crate::view_settings::FoldMarkers;
        if self.send(SCI_GETMARGINMASKN, FOLD_MARGIN, 0) as u32 != SC_MASK_FOLDERS as u32 {
            return;
        }
        let symbols = match style {
            FoldMarkers::Simple => [
                SC_MARK_EMPTY,
                SC_MARK_EMPTY,
                SC_MARK_EMPTY,
                SC_MARK_EMPTY,
                SC_MARK_EMPTY,
                SC_MARK_PLUS,
                SC_MARK_MINUS,
            ],
            FoldMarkers::Arrow => [
                SC_MARK_EMPTY,
                SC_MARK_EMPTY,
                SC_MARK_EMPTY,
                SC_MARK_EMPTY,
                SC_MARK_EMPTY,
                SC_MARK_ARROW,
                SC_MARK_ARROWDOWN,
            ],
            FoldMarkers::Circle => [
                SC_MARK_CIRCLEPLUSCONNECTED,
                SC_MARK_CIRCLEMINUSCONNECTED,
                SC_MARK_TCORNERCURVE,
                SC_MARK_LCORNERCURVE,
                SC_MARK_VLINE,
                SC_MARK_CIRCLEPLUS,
                SC_MARK_CIRCLEMINUS,
            ],
            FoldMarkers::Box | FoldMarkers::None => [
                SC_MARK_BOXPLUSCONNECTED,
                SC_MARK_BOXMINUSCONNECTED,
                SC_MARK_TCORNER,
                SC_MARK_LCORNER,
                SC_MARK_VLINE,
                SC_MARK_BOXPLUS,
                SC_MARK_BOXMINUS,
            ],
        };
        for (marker, symbol) in (25..=31).zip(symbols) {
            self.send(SCI_MARKERDEFINE, marker, symbol);
        }
        if style == FoldMarkers::None {
            self.send(SCI_SETMARGINWIDTHN, FOLD_MARGIN, 0);
        } else {
            self.refresh_fold_margin_width();
        }
    }

    fn disable_fold_margin(&self) {
        self.send(SCI_SETAUTOMATICFOLD, 0, 0);
        self.send(SCI_SETMARGINS, 1, 0);
    }

    fn refresh_fold_margin_width(&self) {
        let width = self.send(SCI_TEXTWIDTH, STYLE_LINENUMBER, c"99".as_ptr() as isize);
        self.send(SCI_SETMARGINWIDTHN, FOLD_MARGIN, width);
    }

    fn apply_theme_widgets(&self, theme: &Theme, default_style: Option<&ThemeStyle>) {
        let foreground = |name| theme.widget(name).and_then(|style| style.foreground);
        let background = |name| theme.widget(name).and_then(|style| style.background);
        let selection = background("selected text colour");
        let single_foreground=crate::preferences::extra::with_current(|s|s.selection_single_foreground);
        for (element,colour) in [(10usize,foreground("selected text colour")),(14,foreground("selected text colour")),(12,foreground("multi-selected text color").or(foreground("selected text colour")))] {
            if single_foreground && let Some(colour)=colour {self.send(SCI_SETELEMENTCOLOUR,element,(0xff000000|colour)as isize);} else {self.send(SCI_RESETELEMENTCOLOUR,element,0);}
        }
        for (element, color) in [
            (SC_ELEMENT_SELECTION_BACK, selection),
            (SC_ELEMENT_SELECTION_INACTIVE_BACK, selection),
            (
                SC_ELEMENT_SELECTION_ADDITIONAL_BACK,
                background("multi-selected text color").or(selection),
            ),
            (
                SC_ELEMENT_CARET,
                foreground("caret colour").or(default_style.and_then(|style| style.foreground)),
            ),
            (
                SC_ELEMENT_CARET_ADDITIONAL,
                foreground("multi-edit carets color"),
            ),
            (SC_ELEMENT_WHITE_SPACE, foreground("white space symbol")),
        ] {
            if let Some(color) = color {
                self.send(
                    SCI_SETELEMENTCOLOUR,
                    element,
                    (0xff_00_00_00 | color) as isize,
                );
            } else {
                self.send(SCI_RESETELEMENTCOLOUR, element, 0);
            }
        }
        let popups = PopupColours::from_default(
            default_style.and_then(|style| style.foreground).unwrap_or(0),
            default_style.and_then(|style| style.background).unwrap_or(0xff_ff_ff),
        );
        let list = [SC_ELEMENT_LIST, SC_ELEMENT_LIST_BACK, SC_ELEMENT_LIST_SELECTED, SC_ELEMENT_LIST_SELECTED_BACK];
        for (index, element) in list.into_iter().enumerate() {
            match popups.list {
                Some(colours) => self.send(SCI_SETELEMENTCOLOUR, element, (0xff_00_00_00 | colours[index]) as isize),
                None => self.send(SCI_RESETELEMENTCOLOUR, element, 0),
            };
        }
        for (message, colour) in [SCI_CALLTIPSETBACK, SCI_CALLTIPSETFORE, SCI_CALLTIPSETFOREHLT].into_iter().zip(popups.call_tip) {
            self.send(message, colour as usize, 0);
        }
        for (message, color) in [
            (SCI_SETFOLDMARGINCOLOUR, background("fold margin")),
            (SCI_SETFOLDMARGINHICOLOUR, foreground("fold margin")),
        ] {
            self.send(
                message,
                usize::from(color.is_some()),
                color.unwrap_or(0) as isize,
            );
        }
        for marker in 25..=31 {
            self.send(
                SCI_MARKERSETFORE,
                marker,
                background("fold").unwrap_or(0xff_ff_ff) as isize,
            );
            self.send(
                SCI_MARKERSETBACK,
                marker,
                foreground("fold").unwrap_or(0x70_70_70) as isize,
            );
            self.send(
                SCI_MARKERSETBACKSELECTED,
                marker,
                foreground("fold active")
                    .or_else(|| foreground("fold"))
                    .unwrap_or(0x70_70_70) as isize,
            );
        }
    }

    pub fn apply_current_line(
        &self,
        theme: Option<&Theme>,
        options: crate::view_settings::Options,
    ) {
        use crate::view_settings::CurrentLine;

        let theme = theme.unwrap_or_else(|| Theme::original_default());
        let color = theme
            .widget("current line background colour")
            .and_then(|style| style.background)
            .filter(|_| options.current_line != CurrentLine::Off);
        if let Some(color) = color {
            self.send(
                SCI_SETELEMENTCOLOUR,
                SC_ELEMENT_CARET_LINE_BACK,
                (0xff_00_00_00 | color) as isize,
            );
        } else {
            self.send(SCI_RESETELEMENTCOLOUR, SC_ELEMENT_CARET_LINE_BACK, 0);
        }
        let width = if options.current_line == CurrentLine::Frame {
            usize::from(options.current_line_frame_width.clamp(1, 6))
        } else {
            0
        };
        self.send(SCI_SETCARETLINEFRAME, width, 0);
        self.send(SCI_SETCARETLINEVISIBLEALWAYS, 1, 0);
    }

    fn apply_theme_style(&self, id: usize, style: &ThemeStyle) {
        if let Some(foreground) = style.foreground {
            self.send(SCI_STYLESETFORE, id, foreground as isize);
        }
        if let Some(background) = style.background {
            self.send(SCI_STYLESETBACK, id, background as isize);
        }
        if let Some(font) = &style.font {
            self.send(SCI_STYLESETFONT, id, font.as_ptr() as isize);
        }
        if let Some(size) = style.font_size {
            self.send(SCI_STYLESETSIZE, id, size as isize);
        }
        if let Some(font_flags) = style.font_flags {
            self.apply_font_flags(id, font_flags);
        }
    }

    fn apply_syntax_style(
        &self,
        id: usize,
        style: &ThemeStyle,
        theme: &Theme,
        flags: OverrideFlags,
    ) {
        let Some(global) = theme
            .widget("global override")
            .filter(|_| flags != OverrideFlags::default())
        else {
            self.apply_theme_style(id, style);
            return;
        };
        let mut style = style.clone();
        if flags.foreground && (id != STYLE_DEFAULT || global.foreground.is_some()) {
            style.foreground = global.foreground;
        }
        if flags.background && (id != STYLE_DEFAULT || global.background.is_some()) {
            style.background = global.background;
        }
        if flags.font
            && let Some(font) = &global.font
        {
            style.font = Some(font.clone());
        }
        if flags.font_size && global.font_size.is_some() {
            style.font_size = global.font_size;
        }
        self.apply_theme_style(id, &style);
        if let Some(font_flags) = global.font_flags {
            for (enabled, message, mask) in [
                (flags.bold, SCI_STYLESETBOLD, 1),
                (flags.italic, SCI_STYLESETITALIC, 2),
                (flags.underline, SCI_STYLESETUNDERLINE, 4),
            ] {
                if enabled {
                    self.send(message, id, isize::from(font_flags & mask != 0));
                }
            }
        }
    }

    fn lexer_property(&self, property: &CStr, value: &CStr) {
        self.send(
            SCI_SETPROPERTY,
            property.as_ptr() as usize,
            value.as_ptr() as isize,
        );
    }

    fn apply_word_style(&self, style: &Style) {
        let id = usize::from(style.id);
        if (32..=39).contains(&id) {
            return;
        }
        if let Some(foreground) = style.foreground {
            self.send(SCI_STYLESETFORE, id, foreground as isize);
        }
        if let Some(background) = style.background {
            self.send(SCI_STYLESETBACK, id, background as isize);
        }
        self.apply_font_flags(id, style.font_flags);
    }

    fn apply_font_flags(&self, id: usize, font_flags: u8) {
        self.send(SCI_STYLESETBOLD, id, isize::from(font_flags & 1 != 0));
        self.send(SCI_STYLESETITALIC, id, isize::from(font_flags & 2 != 0));
        self.send(SCI_STYLESETUNDERLINE, id, isize::from(font_flags & 4 != 0));
    }
}

/// Colours of the autocompletion list and call tips, taken from the theme's default
/// style as the original's `drawAutocompleteColoursFromTheme` does, so a dark theme
/// does not show them in white. A white background keeps the system list colours and
/// Scintilla's call tip colours. Any other background gets a list and call tip 20 darker
/// than the text area, whose selected item uses the text area's own colours.
#[derive(Debug, PartialEq)]
struct PopupColours {
    /// Text, background, selected text and selected background; `None` resets them.
    list: Option<[u32; 4]>,
    /// Background, text and highlighted text.
    call_tip: [u32; 3],
}

impl PopupColours {
    fn from_default(foreground: u32, background: u32) -> Self {
        let foreground = foreground & 0xff_ff_ff;
        let background = background & 0xff_ff_ff;
        if background == 0xff_ff_ff {
            return Self { list: None, call_tip: [background, 0x80_80_80, 0x80_00_00] };
        }
        let shift = |colour: u32, up: bool| {
            [0, 8, 16].iter().fold(0, |result, shift| {
                let channel = (colour >> shift & 0xff) as u8;
                let channel = if up { channel.saturating_add(20) } else { channel.saturating_sub(20) };
                result | u32::from(channel) << shift
            })
        };
        // A black text area would get a black list, so it is lifted instead.
        let darker_background = if background == 0 { 0x14_14_14 } else { shift(background, false) };
        let darker_text = shift(foreground, false);
        Self {
            list: Some([darker_text, darker_background, foreground, background]),
            call_tip: [darker_background, darker_text, shift(foreground, true)],
        }
    }
}

fn is_dark(color: u32) -> bool {
    let (red, green, blue) = (color & 0xff, color >> 8 & 0xff, color >> 16 & 0xff);
    red * 299 + green * 587 + blue * 114 < 128_000
}

fn regular_substyles(lexer: &[u8]) -> Option<(usize, usize)> {
    Some(match lexer {
        b"cpp" | b"objc" => (SCE_C_IDENTIFIER, 8),
        b"python" => (SCE_P_IDENTIFIER, 8),
        b"lua" => (SCE_LUA_IDENTIFIER, 4),
        b"gdscript" => (SCE_GD_IDENTIFIER, 8),
        b"xml" => (SCE_H_ATTRIBUTE, 8),
        _ => return None,
    })
}

fn languages() -> impl DoubleEndedIterator<Item = &'static Language> {
    LANGUAGES.iter().chain([&MARKDOWN])
}

fn language_by_id(id: &str) -> Option<&'static Language> {
    languages().find(|language| language.name == id)
}

fn extension_language(extension: &str) -> Option<&'static str> {
    let profile = Profile::current();
    profile
        .extension_order(extension)
        .find_map(theme_language_id)
        .or_else(|| {
            LANGUAGE_EXTENSION_ORDER
                .iter()
                .rev()
                .filter(|&&name| !profile.language_is_configured(name))
                .find_map(|name| {
                    let (name, extensions) = if *name == PLAIN_TEXT.0 {
                        (PLAIN_TEXT.0, "txt")
                    } else {
                        let language = language_by_id(name)?;
                        (language.name, language.extensions)
                    };
                    detection::matches_extension(extensions, extension).then_some(name)
                })
        })
        .or_else(|| {
            (!profile.language_is_configured(MARKDOWN.name)
                && detection::matches_extension(MARKDOWN.extensions, extension))
            .then_some(MARKDOWN.name)
        })
}

fn builtin_language(
    path: Option<&Path>,
    explicit: Option<&str>,
    theme: Option<&Theme>,
) -> Option<&'static Language> {
    if explicit == Some(PLAIN_TEXT.0) {
        None
    } else {
        explicit
            .and_then(language_by_id)
            .or_else(|| Editor::detect_language(path, None, theme).and_then(language_by_id))
    }
}

fn language_for_path(path: &Path) -> Option<&'static Language> {
    Editor::detect_language(Some(path), None, None).and_then(language_by_id)
}

fn theme_language_id(name: &str) -> Option<&'static str> {
    match name {
        "normal" | "text" => Some(PLAIN_TEXT.0),
        "javascript" => Some("javascript.js"),
        name => language_by_id(name).map(|language| language.name),
    }
}

#[cfg(test)]
#[path = "../../tests/highlight_popup_colours_tests.rs"]
mod popup_colours_tests;
