use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf, Prefix};

use windows_sys::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};
use windows_sys::Win32::UI::Shell::PathCompactPathExW;

use crate::document::{self, Encoding};
use crate::instance;
use crate::session_xml::{local_absolute, local_metadata};
use crate::shortcuts_xml;

pub const DEFAULT_LIMIT: usize = 10;
pub const MAX_LIMIT: usize = 30;
const VERSION: u32 = 1;
const MAX_PATH_UNITS: usize = 32_767;
const LEGACY_LABEL_LIMIT: usize = 259;
// Each UTF-16 code unit can take five digits and one comma in JSON.
const MAX_BYTES: usize = MAX_LIMIT * (MAX_PATH_UNITS * 6 + 2) + 128;
const FILENAME: &str = "recent.json";

pub(crate) fn preference_values(profile: &Path) -> io::Result<serde_json::Value> {
    let history = History::read(&profile.join(FILENAME))?;
    Ok(serde_json::json!({"version": VERSION, "limit": history.limit,
        "paths": history.paths.iter().map(|path| path.as_os_str().encode_wide().collect::<Vec<_>>()).collect::<Vec<_>>(),
        "display_length": history.display_length.unwrap_or(-1)}))
}

pub struct RecentFiles {
    directory: PathBuf,
    history: History,
    pending: Vec<Change>,
}

struct History {
    limit: usize,
    paths: Vec<PathBuf>,
    display_length: Option<i16>,
}

#[derive(serde::Deserialize, serde::Serialize)]
struct StoredHistory {
    version: u32,
    limit: usize,
    paths: Vec<Vec<u16>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    display_length: Option<i16>,
}

enum Change {
    Close(PathBuf),
    Remove(PathBuf),
    Clear,
    Limit(usize),
}

impl RecentFiles {
    pub fn new(directory: &Path) -> Self {
        Self {
            directory: directory.to_owned(),
            history: History::empty(),
            pending: Vec::new(),
        }
    }

    pub fn load(directory: &Path) -> io::Result<Self> {
        let mut recent = Self::new(directory);
        recent.history = History::read(&directory.join(FILENAME))?;
        if crate::preferences::extra::Settings::read(directory).is_ok_and(|s|s.check_recent_files) {recent.history.paths.retain(|path|path.is_file());}
        Ok(recent)
    }

    pub fn paths(&self) -> &[PathBuf] {
        &self.history.paths
    }

    pub fn limit(&self) -> usize {
        self.history.limit
    }

    pub fn menu_label(&self, index: usize, path: &Path) -> String {
        let ordinal = index + 1;
        let Some(length) = self.history.display_length else {
            let text = path.to_string_lossy();
            let mut suffix: String = text.chars().rev().take(112).collect();
            if text.chars().count() > 112 {
                suffix.push('…');
            }
            let text: String = suffix.chars().rev().collect();
            return format!("{ordinal}  {}", text.replace('&', "&&"));
        };
        let name = match length {
            0 => middle_label(
                &path
                    .file_name()
                    .unwrap_or(path.as_os_str())
                    .to_string_lossy(),
                LEGACY_LABEL_LIMIT,
            ),
            1.. => compact_path(path.as_os_str(), length as usize),
            _ => middle_label(&path.to_string_lossy(), LEGACY_LABEL_LIMIT),
        };
        let prefix = if ordinal < 10 {
            format!("&{ordinal}")
        } else {
            format!("{}&{}", ordinal / 10, ordinal % 10)
        };
        format!("{prefix}: {}", name.replace('&', "&&"))
    }

    pub fn set_limit(&mut self, limit: usize) -> bool {
        let limit = limit.min(MAX_LIMIT);
        if limit == self.limit() {
            return false;
        }
        self.apply(Change::Limit(limit));
        true
    }

    pub fn record_close(&mut self, path: &Path) -> bool {
        if self.limit() == 0 {
            return false;
        }
        let Some(path) = absolute_path(path) else {
            return false;
        };
        self.apply(Change::Close(path));
        true
    }

    pub fn remove(&mut self, path: &Path) -> bool {
        let Some(path) = absolute_path(path) else {
            return false;
        };
        if self.history.find(&path).is_none() {
            return false;
        }
        self.apply(Change::Remove(path));
        true
    }

    pub fn clear(&mut self) -> bool {
        if self.paths().is_empty() {
            return false;
        }
        self.apply(Change::Clear);
        true
    }

    fn apply(&mut self, change: Change) {
        self.history.apply(&change);
        self.pending.push(change);
    }

    pub fn save(&mut self) -> io::Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        fs::create_dir_all(&self.directory)?;
        // Keep a separate lock file so replacing recent.json never releases the lock.
        let _lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(self.directory.join("recent.lock"))?;
        let path = self.directory.join(FILENAME);
        let mut merged = match History::read(&path) {
            Ok(history) => history,
            Err(error) if error.kind() == io::ErrorKind::InvalidData => History::empty(),
            Err(error) => return Err(error),
        };
        for change in &self.pending {
            merged.apply(change);
        }
        merged.write(&path)?;
        self.history = merged;
        self.pending.clear();
        Ok(())
    }
}

impl History {
    fn empty() -> Self {
        Self {
            limit: DEFAULT_LIMIT,
            paths: Vec::new(),
            display_length: None,
        }
    }

    fn read(path: &Path) -> io::Result<Self> {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return path
                    .parent()
                    .map_or_else(|| Ok(Self::empty()), Self::from_legacy);
            }
            Err(error) => return Err(error),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > MAX_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Recent file history exceeds its size limit",
            ));
        }
        let stored: StoredHistory = serde_json::from_slice(&bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        if stored.version != VERSION {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Unrecognized recent file history version",
            ));
        }
        let mut history = Self {
            limit: stored.limit.min(MAX_LIMIT),
            paths: Vec::new(),
            display_length: stored
                .display_length
                .map(|length| length.clamp(-1, LEGACY_LABEL_LIMIT as i16)),
        };
        for units in stored.paths {
            if history.paths.len() == history.limit {
                break;
            }
            if units.is_empty() || units.len() > MAX_PATH_UNITS || units.contains(&0) {
                continue;
            }
            let path = PathBuf::from(OsString::from_wide(&units));
            if path.is_absolute() && history.find(&path).is_none() {
                history.paths.push(path);
            }
        }
        Ok(history)
    }

    fn from_legacy(profile: &Path) -> io::Result<Self> {
        shortcuts_xml::read_profile(profile, "config.xml", |root| {
            let Some(history) = root.children("History").next() else {
                return Ok(Self::empty());
            };
            let check_files = root
                .children("GUIConfigs")
                .next()
                .into_iter()
                .flat_map(|configs| configs.children("GUIConfig"))
                .try_fold(false, |previous, entry| {
                    Ok::<_, io::Error>(
                        if entry.attribute("name")?.as_deref() == Some("CheckHistoryFiles") {
                            entry.text.trim() == "yes"
                        } else {
                            previous
                        },
                    )
                })?;
            let mut legacy = Self {
                limit: history
                    .number::<usize>("nbMaxFile")?
                    .unwrap_or(DEFAULT_LIMIT)
                    .min(MAX_LIMIT),
                paths: Vec::new(),
                display_length: Some(
                    history
                        .number::<i32>("customLength")?
                        .unwrap_or(-1)
                        .clamp(-1, LEGACY_LABEL_LIMIT as i32) as i16,
                ),
            };
            if legacy.limit == 0 {
                return Ok(legacy);
            }
            // The original stores oldest first and reads no more than thirty
            // nonempty entries before it applies the file check and user cap.
            let mut raw = Vec::new();
            for file in history.children("File") {
                if let Some(name) = file.attribute("filename")?.filter(|name| !name.is_empty()) {
                    raw.push(name);
                    if raw.len() == MAX_LIMIT {
                        break;
                    }
                }
            }
            for name in raw.into_iter().rev() {
                let Some(path) = legacy_file(&name, check_files) else {
                    continue;
                };
                if legacy.find(&path).is_none() {
                    legacy.paths.push(path);
                    if legacy.paths.len() == legacy.limit {
                        break;
                    }
                }
            }
            Ok(legacy)
        })
    }

    fn write(&self, path: &Path) -> io::Result<()> {
        let stored = StoredHistory {
            version: VERSION,
            limit: self.limit,
            paths: self
                .paths
                .iter()
                .map(|path| path.as_os_str().encode_wide().collect())
                .collect(),
            display_length: self.display_length,
        };
        document::save(path, &serde_json::to_string(&stored)?, Encoding::Utf8)
    }

    fn find(&self, path: &Path) -> Option<usize> {
        let key = path_key(path);
        self.paths
            .iter()
            .position(|item| equal_keys(&key, &path_key(item)))
    }

    fn apply(&mut self, change: &Change) {
        match change {
            Change::Close(path) if self.limit != 0 => {
                if let Some(index) = self.find(path) {
                    self.paths.remove(index);
                }
                self.paths.insert(0, path.clone());
                self.paths.truncate(self.limit);
            }
            Change::Close(_) => {}
            Change::Remove(path) => {
                if let Some(index) = self.find(path) {
                    self.paths.remove(index);
                }
            }
            Change::Clear => self.paths.clear(),
            Change::Limit(limit) => {
                self.limit = *limit;
                self.paths.truncate(*limit);
            }
        }
    }
}

impl Default for History {
    fn default() -> Self {
        Self::empty()
    }
}

fn legacy_file(name: &str, check_files: bool) -> Option<PathBuf> {
    if name.encode_utf16().count() > MAX_PATH_UNITS {
        return None;
    }
    let path = local_absolute(Path::new(name), None).ok()?;
    path.file_name()?;
    match local_metadata(&path).ok()? {
        Some(metadata) if metadata.is_file() => Some(path),
        None if !check_files => Some(path),
        _ => None,
    }
}

fn compact_path(path: &OsStr, length: usize) -> String {
    let source: Vec<_> = path.encode_wide().take(LEGACY_LABEL_LIMIT + 1).collect();
    if source.len() <= LEGACY_LABEL_LIMIT {
        let source: Vec<_> = source.into_iter().chain([0]).collect();
        let mut output = [0; LEGACY_LABEL_LIMIT + 1];
        if unsafe {
            PathCompactPathExW(output.as_mut_ptr(), source.as_ptr(), (length + 1) as u32, 0)
        } != 0
        {
            let end = output.iter().position(|&unit| unit == 0).unwrap_or(length);
            return String::from_utf16_lossy(&output[..end]);
        }
    }
    middle_label(&path.to_string_lossy(), length)
}

fn middle_label(text: &str, length: usize) -> String {
    if text.chars().count() <= length {
        return text.to_owned();
    }
    if length <= 3 {
        return ".".repeat(length);
    }
    let front = (length - 3) / 2;
    let back = length - 3 - front;
    let mut result: String = text.chars().take(front).collect();
    result.push_str("...");
    let suffix: Vec<_> = text.chars().rev().take(back).collect();
    result.extend(suffix.into_iter().rev());
    result
}

fn absolute_path(path: &Path) -> Option<PathBuf> {
    if path.as_os_str().is_empty() {
        return None;
    }
    let absolute = std::path::absolute(path).ok()?;
    let units: Vec<u16> = absolute.as_os_str().encode_wide().collect();
    (units.len() <= MAX_PATH_UNITS && !units.contains(&0)).then_some(absolute)
}

fn path_key(path: &Path) -> Vec<u16> {
    if matches!(
        path.components().next(),
        Some(std::path::Component::Prefix(prefix))
            if matches!(prefix.kind(), Prefix::Verbatim(_) | Prefix::DeviceNS(_))
    ) {
        return path.as_os_str().encode_wide().collect();
    }
    instance::path_units(path.as_os_str())
}

fn equal_keys(first: &[u16], second: &[u16]) -> bool {
    first.len() == second.len()
        && unsafe {
            CompareStringOrdinal(
                first.as_ptr(),
                first.len() as i32,
                second.as_ptr(),
                second.len() as i32,
                1,
            )
        } == CSTR_EQUAL
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn legacy_history_is_recent_first_and_native_mutations_take_precedence() -> io::Result<()> {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let profile = std::env::temp_dir().join(format!(
            "notex-legacy-recent-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir(&profile)?;
        let old = profile.join("old.txt");
        let missing = profile.join("missing.txt");
        let newest = profile.join("recent & newest.txt");
        let added = profile.join("added.txt");
        for path in [&old, &newest, &added] {
            fs::write(path, b"fixture")?;
        }
        let config = profile.join("config.xml");
        let xml = |check: &str, limit: usize| {
            let oldest_first = [
                old.to_string_lossy().into_owned(),
                newest.to_string_lossy().to_ascii_uppercase(),
                missing.to_string_lossy().into_owned(),
                newest.to_string_lossy().into_owned(),
                r"\\server\share\not-local.txt".to_owned(),
                r"\\.\C:\device.txt".to_owned(),
                "relative.txt".to_owned(),
            ];
            let files: String = oldest_first
                .iter()
                .map(|path| {
                    format!(
                        "<File filename=\"{}\"/>",
                        quick_xml::escape::escape(path.as_str())
                    )
                })
                .collect();
            format!(
                concat!(
                    "<NotepadPlus><GUIConfigs><GUIConfig name=\"CheckHistoryFiles\">{}</GUIConfig>",
                    "</GUIConfigs><History nbMaxFile=\"{}\" customLength=\"0\">{}</History></NotepadPlus>"
                ),
                check, limit, files
            )
        };
        fs::write(&config, xml("yes", 99))?;
        let checked = RecentFiles::load(&profile)?;
        assert_eq!(checked.limit(), MAX_LIMIT);
        assert_eq!(checked.paths(), [newest.clone(), old.clone()]);

        fs::write(&config, xml("no", 0))?;
        let disabled = RecentFiles::load(&profile)?;
        assert_eq!(disabled.limit(), 0);
        assert!(disabled.paths().is_empty());
        let source = xml("no", 3);
        fs::write(&config, &source)?;
        let mut recent = RecentFiles::load(&profile)?;
        assert_eq!(recent.limit(), 3);
        assert_eq!(
            recent.paths(),
            [newest.clone(), missing.clone(), old.clone()]
        );
        assert_eq!(recent.menu_label(0, &newest), "&1: recent && newest.txt");
        assert!(!profile.join(FILENAME).exists());
        assert!(recent.record_close(&added));
        recent.save()?;
        assert_eq!(recent.paths(), [added, newest.clone(), missing]);
        assert!(recent.clear());
        recent.save()?;
        let reopened = RecentFiles::load(&profile)?;
        assert!(reopened.paths().is_empty());
        assert_eq!(reopened.limit(), 3);
        assert_eq!(reopened.menu_label(9, &newest), "1&0: recent && newest.txt");
        assert_eq!(fs::read_to_string(&config)?, source);
        for path in [
            config,
            old,
            newest,
            profile.join("added.txt"),
            profile.join(FILENAME),
            profile.join("recent.lock"),
        ] {
            fs::remove_file(path)?;
        }
        fs::remove_dir(profile)?;
        Ok(())
    }
}
