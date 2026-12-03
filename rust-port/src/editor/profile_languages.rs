use std::{
    collections::BTreeMap,
    ffi::{CStr, CString},
    io,
    path::Path,
    sync::OnceLock,
};

use crate::shortcuts_xml;

use super::detection;

#[derive(Default)]
pub(super) struct Profile {
    languages: Vec<Language>,
}

struct Language {
    name: String,
    extensions: Option<String>,
    keywords: BTreeMap<String, CString>,
    tabs: Option<i32>,
    backspace_unindent: bool,
}

impl Profile {
    pub(super) fn current() -> &'static Self {
        static PROFILE: OnceLock<Profile> = OnceLock::new();
        PROFILE.get_or_init(|| {
            crate::identity::profile_dir()
                .and_then(|directory| Self::load(&directory).ok())
                .unwrap_or_default()
        })
    }

    fn load(directory: &Path) -> io::Result<Self> {
        shortcuts_xml::read_profile(directory, "langs.xml", |root| {
            let mut languages = Vec::new();
            if let Some(container) = root.children("Languages").next() {
                for entry in container.children("Language").take(256) {
                    let Some(name) = entry.attribute("name")? else {
                        continue;
                    };
                    let mut keywords = BTreeMap::new();
                    for list in entry.children("Keywords") {
                        if let Some(class) = list.attribute("name")? {
                            keywords.insert(
                                class,
                                CString::new(list.text.trim()).map_err(io::Error::other)?,
                            );
                        }
                    }
                    languages.push(Language {
                        name,
                        extensions: entry.attribute("ext")?,
                        keywords,
                        tabs: entry.number("tabSettings").unwrap_or(None),
                        backspace_unindent: entry.attribute("backspaceUnindent")?.as_deref()
                            == Some("yes"),
                    });
                }
            }
            Ok(Self { languages })
        })
    }

    pub(super) fn extension_order<'a>(
        &'a self,
        extension: &'a str,
    ) -> impl Iterator<Item = &'a str> {
        self.languages
            .iter()
            .rev()
            .filter(move |language| {
                language
                    .extensions
                    .as_deref()
                    .is_some_and(|list| detection::matches_extension(list, extension))
            })
            .map(|language| language.name.as_str())
    }

    pub(super) fn extensions(&self, name: &str) -> Option<&str> {
        self.language(name)?.extensions.as_deref()
    }

    pub(super) fn language_is_configured(&self, name: &str) -> bool {
        self.language(name).is_some()
    }

    pub(super) fn words(&self, name: &str, class: &str) -> Option<&CStr> {
        self.language(name)?
            .keywords
            .get(class)
            .map(CString::as_c_str)
    }

    pub(super) fn keyword_lists(&self, name: &str) -> impl Iterator<Item = (&str, &CStr)> {
        self.language(name)
            .into_iter()
            .flat_map(|language| &language.keywords)
            .map(|(class, words)| (class.as_str(), words.as_c_str()))
    }

    pub(super) fn tabs(&self, name: &str) -> Option<(Option<i32>, bool)> {
        let language = self.language(name)?;
        Some((language.tabs, language.backspace_unindent))
    }

    fn language(&self, name: &str) -> Option<&Language> {
        self.languages.iter().find(|language| language.name == name)
    }
}
