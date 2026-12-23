use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::windows::fs::MetadataExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::path::PathBuf;

use crate::document::{self, Encoding};
use crate::editor::ViewState;
use crate::plugin_encoding::Mode as PluginEncoding;

const VERSION: u32 = 1;
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;
pub(crate) const MAX_WORKSPACE_EXPANSIONS: usize = 256;

pub fn valid_untitled_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && !matches!(name, "." | "..")
        && name.encode_utf16().count() <= 63
        && !name
            .chars()
            .any(|character| character.is_control() || r#"<>:"/\|?*"#.contains(character))
}

#[derive(serde::Deserialize, serde::Serialize)]
pub struct Entry {
    pub path: Option<Vec<u16>>,
    #[serde(default)]
    pub untitled_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub untitled_number: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab_color: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eol_mode: Option<u8>,
    pub recovery: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_recovery: Option<RawRecovery>,
    pub encoding: Encoding,
    #[serde(default, skip_serializing_if = "EncodingProvenance::is_default")]
    pub encoding_provenance: EncodingProvenance,
    pub view: ViewState,
    #[serde(default)]
    pub stamp: Option<FileStamp>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub pane: Pane,
    #[serde(default)]
    pub other_view: Option<ViewState>,
    #[serde(default)]
    pub user_language: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub read_only: bool,
    #[serde(default)]
    pub rtl: bool,
    /// The Markdown preview of this document is open.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub preview: bool,
    #[serde(default)]
    pub bookmarks: Vec<usize>,
    #[serde(default)]
    pub folded_lines: [Vec<usize>; 2],
    /// A password-protected document. It never has `recovery` or `raw_recovery`: its
    /// unsaved text is an encrypted copy in the profile's `protected-recovery` folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protected: Option<Protected>,
}

#[derive(Clone, Default, serde::Deserialize, serde::Serialize)]
pub struct Protected {
    /// The file name of the encrypted copy of unsaved changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<String>,
}

/// The profile folder of the encrypted copies of protected documents' unsaved changes.
pub(crate) fn protected_recovery_directory() -> Option<std::path::PathBuf> {
    Some(crate::identity::profile_dir()?.join("protected-recovery"))
}

/// The path of a recovery copy named in a session, if the name is one NoteX gives.
pub(crate) fn protected_recovery_path(name: &str) -> Option<std::path::PathBuf> {
    let valid = name.len() == 36
        && name.ends_with(".ntx")
        && name[..32].bytes().all(|byte| byte.is_ascii_hexdigit());
    valid.then(|| protected_recovery_directory().map(|directory| directory.join(name))).flatten()
}

#[derive(Clone, Copy, Default, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct EncodingProvenance {
    pub reopen: Option<Encoding>,
    pub pending_conversion: bool,
}

impl EncodingProvenance {
    fn is_default(&self) -> bool {
        self.reopen.is_none() && !self.pending_conversion
    }

    pub fn commit_conversion(&mut self, encoding: Encoding) {
        if self.pending_conversion {
            self.reopen = (encoding.code_page().is_some()
                || matches!(encoding, Encoding::Utf16LeNoBom | Encoding::Utf16BeNoBom))
            .then_some(encoding);
            self.pending_conversion = false;
        }
    }
}

#[derive(serde::Deserialize, serde::Serialize)]
pub struct RawRecovery {
    pub mode: PluginEncoding,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub enum Pane {
    #[default]
    Primary,
    Secondary,
}

impl Pane {
    pub const ALL: [Self; 2] = [Self::Primary, Self::Secondary];

    pub fn other(self) -> Self {
        match self {
            Self::Primary => Self::Secondary,
            Self::Secondary => Self::Primary,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct FileStamp {
    last_write: u64,
    length: u64,
}

impl FileStamp {
    pub fn from_metadata(metadata: &fs::Metadata) -> Self {
        Self {
            last_write: metadata.last_write_time(),
            length: metadata.len(),
        }
    }

    pub fn last_write(self) -> u64 {
        self.last_write
    }

    pub fn length(self) -> u64 {
        self.length
    }
    pub fn read(path: &Path) -> io::Result<Option<Self>> {
        match fs::metadata(path) {
            Ok(metadata) => Ok(Some(Self::from_metadata(&metadata))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

#[derive(serde::Deserialize, serde::Serialize)]
pub struct Snapshot {
    version: u32,
    pub active: usize,
    #[serde(default)]
    pub active_pane: Option<Pane>,
    pub tabs: Vec<Entry>,
    #[serde(default)]
    pub selected: [Option<usize>; 2],
    #[serde(default)]
    pub tab_order: [Vec<usize>; 2],
    #[serde(default = "default_split_ratio")]
    pub split_ratio: u16,
    #[serde(default)]
    pub split_direction: crate::split_layout::Direction,
    #[serde(default)]
    pub theme: ThemeSource,
    #[serde(default)]
    pub user_language_sources: Vec<String>,
    #[serde(default)]
    pub workspace_roots: Vec<Vec<u16>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub workspace_expanded: Vec<Vec<Vec<u16>>>,
    #[serde(default)]
    pub workspace_visible: bool,
    #[serde(default)]
    pub document_list_visible: bool,
    #[serde(default)]
    pub document_map_visible: bool,
    #[serde(default)]
    pub project_panels_visible: [bool; 3],
}

pub const fn default_split_ratio() -> u16 {
    500
}

#[derive(Clone, Default, serde::Deserialize, serde::Serialize)]
pub enum ThemeSource {
    #[default]
    Default,
    Bundled(String),
    File(Vec<u16>),
}

impl Snapshot {
    pub fn new(active: usize, tabs: Vec<Entry>) -> Self {
        Self {
            version: VERSION,
            active,
            active_pane: None,
            tabs,
            selected: [None; 2],
            tab_order: Default::default(),
            split_ratio: default_split_ratio(),
            split_direction: Default::default(),
            theme: ThemeSource::Default,
            user_language_sources: Vec::new(),
            workspace_roots: Vec::new(),
            workspace_expanded: Vec::new(),
            workspace_visible: false,
            document_list_visible: false,
            document_map_visible: false,
            project_panels_visible: [false; 3],
        }
    }

    pub fn read_file(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let stamp = FileStamp::from_metadata(&file.metadata()?);
        Self::read_checked_json(path, BufReader::new(file), stamp)
    }

    fn read_json(reader: impl Read) -> io::Result<Self> {
        let mut bytes = Vec::new();
        reader.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Session exceeds the 64 MiB recovery limit",
            ));
        }
        let snapshot: Self = serde_json::from_slice(&bytes)?;
        if snapshot.version != VERSION {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Unrecognized session format",
            ));
        }
        Ok(snapshot)
    }

    pub fn read_named(path: &Path) -> io::Result<Self> {
        let (source, file) = match crate::session_xml::open_source(path) {
            Ok((source, file)) => (Ok(source), file),
            Err(error) => (Err(error), File::open(path)?),
        };
        let stamp = FileStamp::from_metadata(&file.metadata()?);
        let mut file = BufReader::new(file);
        let prefix = file.fill_buf()?;
        let xml = prefix.starts_with(b"\xff\xfe")
            || prefix.starts_with(b"\xfe\xff")
            || prefix
                .strip_prefix(b"\xef\xbb\xbf")
                .unwrap_or(prefix)
                .iter()
                .find(|byte| !byte.is_ascii_whitespace())
                == Some(&b'<');
        if xml {
            return crate::session_xml::read_open_source(source?, file, stamp, false);
        }
        Self::read_checked_json(path, file, stamp)
    }

    fn read_checked_json(
        path: &Path,
        mut file: BufReader<File>,
        stamp: FileStamp,
    ) -> io::Result<Self> {
        let snapshot = Self::read_json(&mut file)?;
        if !document::read_path_matches(path, file.get_ref(), stamp, false)? {
            return Err(io::Error::other(
                "The session changed while it was being read. Open it again.",
            ));
        }
        Ok(snapshot)
    }

    pub fn write_named(
        &self,
        path: &Path,
        legacy_extension: bool,
        approval: Option<&document::SaveTarget>,
    ) -> io::Result<()> {
        if legacy_extension
            || path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("xml"))
        {
            crate::session_xml::write_approved(path, self, approval)
        } else {
            self.write_file_approved(path, approval)
        }
    }

    fn write_file_approved(
        &self,
        path: &Path,
        approval: Option<&document::SaveTarget>,
    ) -> io::Result<()> {
        document::save_with_writer(path, approval, |file| self.write_json(file, MAX_BYTES))
    }

    fn write_json(&self, file: &mut dyn Write, limit: u64) -> io::Result<()> {
        serde_json::to_writer(
            RecoveryWriter::new(file, limit, || {
                io::Error::other("Session exceeds the 64 MiB recovery limit")
            }),
            self,
        )?;
        Ok(())
    }
}

pub(crate) struct RecoveryWriter<'a> {
    file: &'a mut dyn Write,
    remaining: u64,
    limit_error: fn() -> io::Error,
}

impl<'a> RecoveryWriter<'a> {
    pub(crate) fn new(file: &'a mut dyn Write, limit: u64, limit_error: fn() -> io::Error) -> Self {
        Self {
            file,
            remaining: limit,
            limit_error,
        }
    }
}

impl Write for RecoveryWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() as u64 > self.remaining {
            return Err((self.limit_error)());
        }
        let written = self.file.write(bytes)?;
        self.remaining -= written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

pub struct Session {
    path: PathBuf,
    _lock: File,
}

impl Session {
    #[cfg(test)]
    pub(crate) fn for_test(path:PathBuf,lock:File)->Self {Self{path,_lock:lock}}
    pub fn open() -> io::Result<Option<Self>> {
        let Some(directory) = crate::identity::session_profile_dir() else {
            return Ok(None);
        };
        fs::create_dir_all(&directory)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(directory.join("session.lock"));
        match lock {
            Ok(lock) => Ok(Some(Self {
                path: directory.join("session.json"),
                _lock: lock,
            })),
            Err(error) if error.raw_os_error() == Some(32) => Ok(None), // ERROR_SHARING_VIOLATION
            Err(error) => Err(error),
        }
    }

    pub fn read(&self) -> io::Result<Option<Snapshot>> {
        match Snapshot::read_file(&self.path) {
            Ok(snapshot) => Ok(Some(snapshot)),
            Err(error) if matches!(error.kind(),io::ErrorKind::NotFound|io::ErrorKind::InvalidData) => {
                if let Some(profile)=self.path.parent()
                    && let Some(snapshot)=crate::session_xml::read_recovery_mirror(profile)? {
                    return Ok(Some(snapshot));
                }
                if error.kind()==io::ErrorKind::NotFound {self.read_legacy()} else {Err(error)}
            }
            Err(error) => Err(error),
        }
    }

    fn read_legacy(&self) -> io::Result<Option<Snapshot>> {
        const LEGACY_SESSION: &str = "session.xml";
        const LEGACY_BACKUP: &str = "session.xml.inCaseOfCorruption.bak";

        let read = |name: &str| {
            let path = self.path.with_file_name(name);
            fs::symlink_metadata(&path)?;
            crate::session_xml::read_startup(&path)
        };
        let primary = match read(LEGACY_SESSION) {
            Ok(snapshot) => return Ok(Some(snapshot)),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::InvalidData
                ) =>
            {
                error
            }
            Err(error) => return Err(error),
        };
        // The original stores the prior session beside the current XML. Read
        // that copy in place so both original files survive migration to JSON.
        match read(LEGACY_BACKUP) {
            Ok(snapshot) => Ok(Some(snapshot)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if primary.kind() == io::ErrorKind::NotFound {
                    Ok(None)
                } else {
                    Err(primary)
                }
            }
            Err(error) => Err(io::Error::new(
                error.kind(),
                format!(
                    "Could not restore {LEGACY_SESSION} ({primary}) or {LEGACY_BACKUP} ({error})"
                ),
            )),
        }
    }

    pub fn write(&self, snapshot: &Snapshot) -> io::Result<()> {
        let approval = document::SaveTarget::capture(&self.path)?;
        snapshot.write_file_approved(&self.path, Some(&approval))?;
        if let Some(profile) = self.path.parent()
            && let Err(error) = crate::session_xml::write_recovery_mirror(profile, snapshot)
        {
            eprintln!("Could not update the legacy recovery copy: {error}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_write_limit_counts_escaped_json_bytes() -> io::Result<()> {
        let mut snapshot = Snapshot::new(0, Vec::new());
        snapshot
            .user_language_sources
            .push("한글\0\n\"\\".to_owned());
        let expected = serde_json::to_vec(&snapshot)?;
        let limit = expected.len() as u64;
        let mut actual = Vec::new();
        snapshot.write_json(&mut actual, limit)?;
        assert_eq!(actual, expected);

        let path = std::env::temp_dir().join(format!(
            "notex-session-write-limit-{}.json",
            std::process::id()
        ));
        let mut previous = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        previous.write_all(&expected)?;
        drop(previous);
        let result =
            document::save_with_writer(&path, None, |file| snapshot.write_json(file, limit - 1));
        let retained = fs::read(&path);
        fs::remove_file(&path)?;
        let error = result.unwrap_err();
        assert_eq!(
            error.to_string(),
            "Session exceeds the 64 MiB recovery limit"
        );
        assert_eq!(retained?, expected);
        Ok(())
    }
}
