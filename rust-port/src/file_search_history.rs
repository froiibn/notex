use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::document::{self, Encoding};
use crate::shortcuts_xml::{self, Element};

const FILE: &str = "file-search-history.json";
const MAX_PATHS: usize = 30;
const MAX_FILTERS: usize = 20;
const MAX_UNITS: usize = 4096;
const MAX_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub(super) struct History {
    paths: Vec<Vec<u16>>,
    pub filters: Vec<String>,
    path_limit: usize,
    filter_limit: usize,
    pub recursive: bool,
    pub hidden: bool,
    pub fill_from_document: bool,
    pub projects: [bool; 3],
}

impl Default for History {
    fn default() -> Self {
        Self {
            paths: Vec::new(),
            filters: Vec::new(),
            path_limit: 10,
            filter_limit: 10,
            recursive: true,
            hidden: false,
            fill_from_document: false,
            projects: [false; 3],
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

    pub fn paths(&self) -> impl Iterator<Item = OsString> + '_ {
        self.paths.iter().map(|units| OsString::from_wide(units))
    }

    pub fn initial_folder(&self, document: Option<&Path>) -> io::Result<PathBuf> {
        let recent = self.paths().next().map(PathBuf::from);
        let document = document
            .filter(|path| !path.as_os_str().is_empty())
            .map(Path::to_owned);
        let folder = if crate::preferences::extra::with_current(|s|s.search_fill_directory) {
            document.or(recent)
        } else {
            recent.or(document)
        };
        folder.map_or_else(std::env::current_dir, Ok)
    }

    pub fn remember(
        &mut self,
        folder: &Path,
        filter: &str,
        recursive: bool,
        hidden: bool,
    ) -> io::Result<bool> {
        let path: Vec<_> = folder.as_os_str().encode_wide().collect();
        let path = valid_path(&path).then_some(path);
        let filter = valid_filter(filter).then(|| filter.to_owned());
        if self.recursive == recursive
            && self.hidden == hidden
            && !changes(&self.paths, path.as_ref(), self.path_limit)
            && !changes(&self.filters, filter.as_ref(), self.filter_limit)
        {
            return Ok(false);
        }
        self.persist(|history| history.update(path, filter, recursive, hidden))
    }

    pub fn remember_projects(&mut self, projects: [bool; 3]) -> io::Result<bool> {
        if self.projects == projects {
            return Ok(false);
        }
        self.persist(|history| {
            let changed = history.projects != projects;
            history.projects = projects;
            changed
        })
    }

    fn persist(&mut self, update: impl FnOnce(&mut Self) -> bool) -> io::Result<bool> {
        let Some(directory) = crate::identity::profile_dir() else {
            return Ok(update(self));
        };
        fs::create_dir_all(&directory)?;
        let _lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(directory.join("file-search-history.lock"))?;
        let mut current = Self::load_at(&directory)?;
        if update(&mut current) {
            let data = serde_json::to_string(&current)?;
            document::save(&directory.join(FILE), &data, Encoding::Utf8)?;
        }
        let changed = *self != current;
        *self = current;
        Ok(changed)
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
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "File search history is too large",
            ));
        }
        let mut history: Self = serde_json::from_slice(&bytes)?;
        history.path_limit = history.path_limit.min(MAX_PATHS);
        history.filter_limit = history.filter_limit.min(MAX_FILTERS);
        history.paths.retain(|path| valid_path(path));
        history.filters.retain(|filter| valid_filter(filter));
        history.paths.truncate(history.path_limit);
        history.filters.truncate(history.filter_limit);
        Ok(history)
    }

    fn legacy(directory: &Path) -> io::Result<Self> {
        shortcuts_xml::read_profile(directory, "config.xml", |root| {
            let mut history = Self::default();
            if let Some(find) = root.children("FindHistory").next() {
                history.path_limit = limit(find, "nbMaxFindHistoryPath", MAX_PATHS)?;
                history.filter_limit = limit(find, "nbMaxFindHistoryFilter", MAX_FILTERS)?;
                history.recursive = find.attribute("fifRecuisive")?.as_deref() != Some("no");
                history.hidden = find.attribute("fifInHiddenFolder")?.as_deref() == Some("yes");
                for (index, name) in ["fifProjectPanel1", "fifProjectPanel2", "fifProjectPanel3"]
                    .into_iter()
                    .enumerate()
                {
                    history.projects[index] = find.attribute(name)?.as_deref() == Some("yes");
                }
                for item in find.children("Path") {
                    if history.paths.len() == history.path_limit {
                        break;
                    }
                    if let Some(path) = item.attribute("name")? {
                        let units: Vec<_> = path.encode_utf16().collect();
                        if valid_path(&units) && !history.paths.contains(&units) {
                            history.paths.push(units);
                        }
                    }
                }
                for item in find.children("Filter") {
                    if history.filters.len() == history.filter_limit {
                        break;
                    }
                    if let Some(filter) = item.attribute("name")?
                        && valid_filter(&filter)
                        && !history.filters.contains(&filter)
                    {
                        history.filters.push(filter);
                    }
                }
            }
            if let Some(config) = root.children("GUIConfigs").next() {
                for node in config.children("GUIConfig") {
                    if node.attribute("name")?.as_deref() == Some("Searching") {
                        history.fill_from_document =
                            node.attribute("fillDirFieldFromActiveDoc")?.as_deref() == Some("yes");
                    }
                }
            }
            Ok(history)
        })
    }

    fn update(
        &mut self,
        folder: Option<Vec<u16>>,
        filter: Option<String>,
        recursive: bool,
        hidden: bool,
    ) -> bool {
        let mut changed = self.recursive != recursive || self.hidden != hidden;
        self.recursive = recursive;
        self.hidden = hidden;
        changed |= remember(&mut self.paths, folder, self.path_limit);
        changed |= remember(&mut self.filters, filter, self.filter_limit);
        changed
    }
}

fn limit(node: &Element<'_>, name: &str, maximum: usize) -> io::Result<usize> {
    Ok(node
        .number::<i32>(name)?
        .unwrap_or(10)
        .clamp(0, maximum as i32) as usize)
}

fn valid_path(path: &[u16]) -> bool {
    !path.is_empty() && path.len() <= MAX_UNITS && path.iter().all(|&unit| unit >= 32)
}

fn valid_filter(filter: &str) -> bool {
    !filter.is_empty()
        && !filter.contains('\0')
        && filter.encode_utf16().take(MAX_UNITS + 1).count() <= MAX_UNITS
}

fn changes<T: Eq>(entries: &[T], item: Option<&T>, limit: usize) -> bool {
    limit != 0 && item.is_some_and(|item| entries.first() != Some(item))
}

fn remember<T: Eq>(entries: &mut Vec<T>, item: Option<T>, limit: usize) -> bool {
    let Some(item) = item.filter(|item| changes(entries, Some(item), limit)) else {
        return false;
    };
    entries.retain(|entry| *entry != item);
    entries.insert(0, item);
    entries.truncate(limit);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_search_history_keeps_raw_paths_and_limits() {
        let mut history = History {
            path_limit: 2,
            filter_limit: 1,
            ..History::default()
        };
        let path = |name: &str| name.encode_utf16().collect::<Vec<_>>();
        assert!(history.update(Some(path("C:\\old")), Some("*.rs".into()), true, false));
        let unicode = path("C:\\한글");
        assert!(history.update(Some(unicode.clone()), Some("*.txt".into()), false, true));
        let raw = vec![b'C' as u16, b':' as u16, b'\\' as u16, 0xd800];
        assert!(valid_path(&raw));
        assert!(history.update(Some(raw.clone()), None, false, true));
        assert!(!history.update(Some(raw.clone()), None, false, true));
        assert_eq!(history.paths, [raw.clone(), unicode]);
        assert_eq!(
            history
                .paths()
                .next()
                .unwrap()
                .encode_wide()
                .collect::<Vec<_>>(),
            raw
        );
        assert_eq!(history.filters, ["*.txt"]);
        assert!(!valid_path(&[0]));
    }
}
