use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{
    MACRO_BOOKMARK, MACRO_DOT_NEWLINE, MACRO_FORWARD, MACRO_MATCH_CASE, MACRO_PURGE,
    MACRO_WHOLE_WORD, MACRO_WRAP,
};
use crate::document::{self, Encoding};
use crate::shortcuts_xml::{self, Element};

const FILE: &str = "search-history.json";
const MAX_HISTORY: usize = 30;
pub(super) const MAX_TEXT_UNITS: usize = 4096;
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const SAVED_FLAGS: u16 = MACRO_BOOKMARK
    | MACRO_DOT_NEWLINE
    | MACRO_FORWARD
    | MACRO_MATCH_CASE
    | MACRO_PURGE
    | MACRO_WHOLE_WORD
    | MACRO_WRAP;

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct Preferences {
    pub mode: u8,
    pub flags: u16,
    pub live_highlight: bool,
    #[serde(default)]
    pub replace_stop: Option<bool>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            mode: 0,
            flags: MACRO_FORWARD | MACRO_WRAP,
            live_highlight: false,
            replace_stop: Some(false),
        }
    }
}

#[derive(Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct History {
    pub preferences: Preferences,
    pub find: Vec<String>,
    pub replace: Vec<String>,
    #[serde(default)]
    compact: Option<bool>,
    #[serde(default)]
    pub origin: Option<[i32; 2]>,
    find_limit: usize,
    replace_limit: usize,
}

impl Default for History {
    fn default() -> Self {
        Self {
            preferences: Preferences::default(),
            find: Vec::new(),
            replace: Vec::new(),
            compact: None,
            origin: None,
            find_limit: 10,
            replace_limit: 10,
        }
    }
}

impl History {
    pub fn load() -> io::Result<Self> {
        crate::identity::profile_dir().map_or_else(
            || Ok(Self::default()),
            |directory| Self::load_at(&directory),
        )
    }

    fn load_at(directory: &Path) -> io::Result<Self> {
        let file = match File::open(directory.join(FILE)) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Self::legacy(directory);
            }
            Err(error) => return Err(error),
        };
        let mut bytes = Vec::new();
        file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Search history is too large",
            ));
        }
        let mut history: Self = serde_json::from_slice(&bytes)?;
        if history.preferences.replace_stop.is_none() {
            history.preferences.replace_stop = Some(
                shortcuts_xml::read_profile(directory, "config.xml", legacy_replace_stop)
                    .unwrap_or_default(),
            );
        }
        if history.compact.is_none() {
            history.compact = Some(
                shortcuts_xml::read_profile(directory, "config.xml", legacy_compact)
                    .unwrap_or_default(),
            );
        }
        if history.origin.is_none() {
            history.origin = shortcuts_xml::read_profile(directory, "config.xml", legacy_origin)
                .unwrap_or_default();
        }
        history.preferences.mode = history.preferences.mode.min(2);
        history.preferences.flags &= SAVED_FLAGS;
        history.find_limit = history.find_limit.min(MAX_HISTORY);
        history.replace_limit = history.replace_limit.min(MAX_HISTORY);
        retain_entries(&mut history.find, history.find_limit);
        retain_entries(&mut history.replace, history.replace_limit);
        Ok(history)
    }

    fn legacy(directory: &Path) -> io::Result<Self> {
        shortcuts_xml::read_profile(directory, "config.xml", |root| {
            let mut history = Self::default();
            history.preferences.replace_stop = Some(legacy_replace_stop(root)?);
            history.compact = Some(legacy_compact(root)?);
            history.origin = legacy_origin(root)?;
            if let Some(node) = root.children("FindHistory").next() {
                history.find_limit = limit(node, "nbMaxFindHistoryFind")?;
                history.replace_limit = limit(node, "nbMaxFindHistoryReplace")?;
                history.find = legacy_entries(node, "Find", history.find_limit)?;
                history.replace = legacy_entries(node, "Replace", history.replace_limit)?;
                history.preferences.mode = node
                    .number::<u8>("searchMode")?
                    .filter(|mode| *mode <= 2)
                    .unwrap_or_default();
                history.preferences.live_highlight =
                    attribute(node, "findDlgHighlightMatches", false)?;
                let mut flags = 0;
                for (name, bit, default) in [
                    ("matchWord", MACRO_WHOLE_WORD, false),
                    ("matchCase", MACRO_MATCH_CASE, false),
                    ("wrap", MACRO_WRAP, true),
                    ("directionDown", MACRO_FORWARD, true),
                    ("dotMatchesNewline", MACRO_DOT_NEWLINE, false),
                    ("bookmarkLine", MACRO_BOOKMARK, false),
                    ("purge", MACRO_PURGE, false),
                ] {
                    if attribute(node, name, default)? {
                        flags |= bit;
                    }
                }
                history.preferences.flags = flags;
            }
            Ok(history)
        })
    }

    pub fn compact(&self) -> bool {
        self.compact.unwrap_or_default()
    }

    pub fn set_compact(enabled: bool) -> io::Result<()> {
        Self::update_dialog(|history| {
            let changed = history.compact() != enabled;
            history.compact = Some(enabled);
            changed
        })
    }

    pub fn set_origin(origin: [i32; 2]) -> io::Result<()> {
        Self::update_dialog(|history| history.origin.replace(origin) != Some(origin))
    }

    fn update_dialog(update: impl FnOnce(&mut Self) -> bool) -> io::Result<()> {
        let Some(directory) = crate::identity::profile_dir() else {
            return Ok(());
        };
        let _lock = lock(&directory)?;
        let mut history = Self::load_at(&directory)?;
        if update(&mut history) {
            save(&directory, &history)?;
        }
        Ok(())
    }

    pub fn forget(&mut self, replace: bool, value: &str) -> io::Result<()> {
        let remove = |history: &mut Self| {
            let entries = if replace {
                &mut history.replace
            } else {
                &mut history.find
            };
            let count = entries.len();
            entries.retain(|entry| entry != value);
            entries.len() != count
        };
        if let Some(directory) = crate::identity::profile_dir() {
            let _lock = lock(&directory)?;
            let mut current = Self::load_at(&directory)?;
            if remove(&mut current) {
                save(&directory, &current)?;
            }
            *self = current;
        } else {
            remove(self);
        }
        Ok(())
    }

    pub fn remember(
        &mut self,
        preferences: Preferences,
        find: Option<&str>,
        replace: Option<&str>,
    ) -> io::Result<bool> {
        let same_options = self.preferences.mode == preferences.mode
            && self.preferences.flags == preferences.flags & SAVED_FLAGS
            && self.preferences.live_highlight == preferences.live_highlight
            && self.preferences.replace_stop == preferences.replace_stop;
        if same_options
            && !entry_changes(&self.find, find, self.find_limit)
            && !entry_changes(&self.replace, replace, self.replace_limit)
        {
            return Ok(false);
        }
        let Some(directory) = crate::identity::profile_dir() else {
            return Ok(self.update(preferences, find, replace));
        };
        let _lock = lock(&directory)?;
        let mut current = Self::load_at(&directory)?;
        if current.update(preferences, find, replace) {
            save(&directory, &current)?;
        }
        let changed = *self != current;
        *self = current;
        Ok(changed)
    }

    fn update(
        &mut self,
        mut preferences: Preferences,
        find: Option<&str>,
        replace: Option<&str>,
    ) -> bool {
        preferences.flags &= SAVED_FLAGS;
        let find_changed = remember_entry(&mut self.find, find, self.find_limit);
        let replace_changed = remember_entry(&mut self.replace, replace, self.replace_limit);
        let previous = std::mem::replace(&mut self.preferences, preferences);
        find_changed || replace_changed || previous != preferences
    }
}

fn lock(directory: &Path) -> io::Result<File> {
    fs::create_dir_all(directory)?;
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(directory.join("search-history.lock"))
}

fn save(directory: &Path, history: &History) -> io::Result<()> {
    let data = serde_json::to_string(history)?;
    document::save(&directory.join(FILE), &data, Encoding::Utf8)
}

fn legacy_replace_stop(root: &Element<'_>) -> io::Result<bool> {
    gui_flag(root, "Searching", "replaceStopsWithoutFindingNext")
}

fn legacy_compact(root: &Element<'_>) -> io::Result<bool> {
    gui_flag(root, "FindWindowPosition", "isLessModeOn")
}

fn legacy_origin(root: &Element<'_>) -> io::Result<Option<[i32; 2]>> {
    let Some(node) = gui_config(root, "FindWindowPosition")? else {
        return Ok(None);
    };
    let [Some(left), Some(top), Some(right), Some(bottom)] =
        ["left", "top", "right", "bottom"].map(|name| node.number::<i32>(name).ok().flatten())
    else {
        return Ok(None);
    };
    Ok((right > left && bottom > top).then_some([left, top]))
}

fn gui_flag(root: &Element<'_>, section: &str, name: &str) -> io::Result<bool> {
    gui_config(root, section)?.map_or(Ok(false), |node| attribute(node, name, false))
}

fn gui_config<'b, 'xml>(
    root: &'b Element<'xml>,
    section: &str,
) -> io::Result<Option<&'b Element<'xml>>> {
    if let Some(config) = root.children("GUIConfigs").next() {
        for node in config.children("GUIConfig") {
            if node.attribute("name")?.as_deref() == Some(section) {
                return Ok(Some(node));
            }
        }
    }
    Ok(None)
}

fn limit(node: &Element<'_>, name: &str) -> io::Result<usize> {
    Ok(node
        .number::<i32>(name)?
        .unwrap_or(10)
        .clamp(0, MAX_HISTORY as i32) as usize)
}

fn attribute(node: &Element<'_>, name: &str, default: bool) -> io::Result<bool> {
    Ok(match node.attribute(name)?.as_deref() {
        Some("yes" | "true" | "1") => true,
        Some("no" | "false" | "0") => false,
        _ => default,
    })
}

fn valid(text: &str) -> bool {
    !text.contains('\0') && text.encode_utf16().take(MAX_TEXT_UNITS + 1).count() <= MAX_TEXT_UNITS
}

fn legacy_entries(node: &Element<'_>, tag: &str, limit: usize) -> io::Result<Vec<String>> {
    let mut entries = Vec::new();
    for item in node.children(tag) {
        if entries.len() == limit {
            break;
        }
        if let Some(text) = item.attribute("name")?
            && valid(&text)
            && !entries.contains(&text)
        {
            entries.push(text);
        }
    }
    Ok(entries)
}

fn retain_entries(entries: &mut Vec<String>, limit: usize) {
    entries.retain(|text| valid(text));
    entries.truncate(limit);
}

fn entry_changes(entries: &[String], text: Option<&str>, limit: usize) -> bool {
    text.is_some_and(|text| {
        limit != 0 && valid(text) && entries.first().is_none_or(|first| first != text)
    })
}

fn remember_entry(entries: &mut Vec<String>, text: Option<&str>, limit: usize) -> bool {
    let Some(text) = text.filter(|text| limit != 0 && valid(text)) else {
        return false;
    };
    if entries.first().is_some_and(|first| first == text) {
        return false;
    }
    entries.retain(|entry| entry != text);
    entries.insert(0, text.to_owned());
    entries.truncate(limit);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_history_bounds_deduplicates_and_keeps_empty_replacements() {
        let mut history = History {
            find_limit: 2,
            replace_limit: 1,
            ..History::default()
        };
        let preferences = Preferences {
            mode: 2,
            flags: MACRO_MATCH_CASE | super::super::MACRO_SELECTION,
            live_highlight: true,
            replace_stop: Some(false),
        };
        assert!(history.update(preferences, Some("first"), Some("replace")));
        assert!(history.update(preferences, Some("🐈"), Some("")));
        assert!(!history.update(preferences, Some("🐈"), Some("")));
        assert!(history.update(preferences, Some("first"), None));
        assert_eq!(history.find, ["first", "🐈"]);
        assert_eq!(history.replace, [""]);
        assert_eq!(history.preferences.flags, MACRO_MATCH_CASE);
        assert!(!history.update(preferences, Some(&"x".repeat(MAX_TEXT_UNITS + 1)), None));
    }
}
