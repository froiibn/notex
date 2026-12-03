use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};

use crate::document::{self, Encoding};

const FILENAME: &str = "recovery-settings.json";
const MAX_PATH_UNITS: usize = 32_767;
const MAX_BYTES: usize = MAX_PATH_UNITS * 6 + 512;
const MIN_INTERVAL_SECONDS: u32 = 1;
// SetTimer accepts up to USER_TIMER_MAXIMUM milliseconds.
const MAX_INTERVAL_SECONDS: u32 = 0x7fff_ffff / 1000;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupMode {
    #[default]
    None,
    Simple,
    Verbose,
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub remember_session: bool,
    session_extension: Option<String>,
    pub keep_unavailable: bool,
    pub snapshot: bool,
    pub interval_seconds: u32,
    pub backup_mode: BackupMode,
    backup_directory: Option<Vec<u16>>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            remember_session: true,
            session_extension: None,
            keep_unavailable: false,
            snapshot: true,
            interval_seconds: 7,
            backup_mode: BackupMode::None,
            backup_directory: None,
        }
    }
}

impl Settings {
    pub fn load() -> io::Result<Self> {
        match crate::identity::profile_dir() {
            Some(directory) => Self::read(&directory.join(FILENAME)),
            None => Ok(Self::default()),
        }
    }

    pub fn save(&self, previous: &Self) -> io::Result<()> {
        let Some(directory) = crate::identity::profile_dir() else {
            return Ok(());
        };
        if !(MIN_INTERVAL_SECONDS..=MAX_INTERVAL_SECONDS).contains(&self.interval_seconds) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Recovery interval is outside the supported range",
            ));
        }
        fs::create_dir_all(&directory)?;
        let _lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(directory.join("recovery-settings.lock"))?;
        let path = directory.join(FILENAME);
        if Self::read(&path)? != *previous {
            return Err(io::Error::other(
                "Recovery settings changed in another window. Restart this window to edit them.",
            ));
        }
        document::save(&path, &serde_json::to_string(self)?, Encoding::Utf8)
    }

    pub const fn snapshot_enabled(&self, session_available: bool) -> bool {
        session_available && self.remember_session && self.snapshot
    }

    pub(crate) fn validate_preferences(&self)->io::Result<()> {
        if !(MIN_INTERVAL_SECONDS..=MAX_INTERVAL_SECONDS).contains(&self.interval_seconds)||self.session_extension.as_deref().is_some_and(|v|session_extension(v).as_deref()!=Some(v))||self.backup_directory.as_deref().is_some_and(|v|!valid_directory(v)){return Err(io::Error::new(io::ErrorKind::InvalidInput,"Invalid recovery interval, extension or backup directory."));}
        Ok(())
    }

    pub fn session_extension(&self) -> Option<&str> {
        self.session_extension.as_deref()
    }

    pub fn is_session_path(&self, path: &Path) -> bool {
        let (Some(configured), Some(extension)) = (&self.session_extension, path.extension())
        else {
            return false;
        };
        let extension: Vec<_> = extension.encode_wide().take(256).collect();
        let configured: Vec<_> = configured.encode_utf16().collect();
        extension.len() == configured.len()
            && unsafe {
                CompareStringOrdinal(
                    extension.as_ptr(),
                    extension.len() as i32,
                    configured.as_ptr(),
                    configured.len() as i32,
                    1,
                )
            } == CSTR_EQUAL
    }

    pub fn interval_ms(&self) -> u32 {
        self.interval_seconds
            .clamp(MIN_INTERVAL_SECONDS, MAX_INTERVAL_SECONDS)
            * 1000
    }

    pub fn backup_directory(&self) -> Option<PathBuf> {
        self.backup_directory
            .as_deref()
            .map(|units| PathBuf::from(OsString::from_wide(units)))
    }

    pub fn set_backup_directory(&mut self, directory: Option<&Path>) -> io::Result<()> {
        let units = directory.map(|path| path.as_os_str().encode_wide().collect());
        if units
            .as_deref()
            .is_some_and(|units| !valid_directory(units))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid backup directory",
            ));
        }
        self.backup_directory = units;
        Ok(())
    }

    fn read(path: &Path) -> io::Result<Self> {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let directory = path.parent().expect("recovery path includes its profile");
                let legacy = crate::legacy_settings::load(directory)?;
                let mut settings = Self::default();
                settings.remember_session =
                    legacy.remember_session.unwrap_or(settings.remember_session);
                settings.session_extension = legacy
                    .session_extension
                    .as_deref()
                    .and_then(session_extension);
                settings.keep_unavailable =
                    legacy.keep_unavailable.unwrap_or(settings.keep_unavailable);
                settings.snapshot = legacy.snapshot.unwrap_or(settings.snapshot);
                settings.backup_mode = legacy.backup_mode.unwrap_or(settings.backup_mode);
                if let Some(interval) = legacy.snapshot_interval_ms {
                    settings.interval_seconds = interval.div_ceil(1000).clamp(
                        u64::from(MIN_INTERVAL_SECONDS),
                        u64::from(MAX_INTERVAL_SECONDS),
                    ) as u32;
                }
                settings.set_backup_directory(legacy.backup_directory(directory).as_deref())?;
                return Ok(settings);
            }
            Err(error) => return Err(error),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > MAX_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Recovery settings are too large",
            ));
        }
        let data: serde_json::Value = serde_json::from_slice(&bytes)?;
        let missing_extension = data.get("session_extension").is_none();
        let mut settings: Self = serde_json::from_value(data)?;
        if missing_extension {
            let directory = path.parent().expect("recovery path includes its profile");
            settings.session_extension = crate::legacy_settings::load(directory)
                .ok()
                .and_then(|legacy| legacy.session_extension)
                .as_deref()
                .and_then(session_extension);
        } else {
            settings.session_extension = settings
                .session_extension
                .as_deref()
                .and_then(session_extension);
        }
        if settings
            .backup_directory
            .as_deref()
            .is_some_and(|units| !valid_directory(units))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid backup directory in recovery settings",
            ));
        }
        settings.interval_seconds = settings
            .interval_seconds
            .clamp(MIN_INTERVAL_SECONDS, MAX_INTERVAL_SECONDS);
        Ok(settings)
    }
}

fn session_extension(value: &str) -> Option<String> {
    let value = value.strip_prefix('.').unwrap_or(value);
    (!value.is_empty()
        && value.encode_utf16().take(256).count() < 256
        && !value.chars().any(|character| {
            character.is_control()
                || character.is_whitespace()
                || ".<>:\"/\\|?*".contains(character)
        }))
    .then(|| value.to_owned())
}

fn valid_directory(units: &[u16]) -> bool {
    !units.is_empty() && units.len() <= MAX_PATH_UNITS && !units.contains(&0)
}
