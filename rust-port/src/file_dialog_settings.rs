use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf, Prefix};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::HWND;

use crate::document::{self, Encoding};
use crate::prompt::{Input, InputValue, prompt};

#[path = "file_dialog_native.rs"]
mod native;

pub const COMMAND: u16 = 9115;
const FILENAME: &str = "file-dialog-settings.json";
const MAX_PATH_UNITS: usize = 32_767;
const MAX_BYTES: u64 = (2 * MAX_PATH_UNITS * 6 + 512) as u64;

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Policy {
    #[default]
    FollowCurrent,
    RememberLast,
    Fixed,
}

#[derive(Clone, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
struct Stored {
    policy: Policy,
    fixed: Option<Vec<u16>>,
    last: Option<Vec<u16>>,
    save_all_types: Option<bool>,
}

#[derive(Default)]
pub struct SaveTypes {
    types: Vec<SaveType>,
    selected: u32,
}

struct SaveType {
    label: String,
    pattern: String,
    suffix: String,
}

impl SaveTypes {
    pub fn add<'a>(
        &mut self,
        label: &str,
        extensions: impl Iterator<Item = &'a str>,
        selected: bool,
    ) {
        if self.types.len() >= 512 || label.is_empty() || label.chars().any(char::is_control) {
            return;
        }
        let extensions: Vec<_> = extensions
            .map(|value| value.strip_prefix('.').unwrap_or(value))
            .filter(|value| {
                !value.is_empty()
                    && value.len() <= 64
                    && !value.starts_with('.')
                    && !value.ends_with('.')
                    && value
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"+_.-".contains(&byte))
            })
            .take(32)
            .collect();
        let Some(first) = extensions.first() else {
            return;
        };
        self.types.push(SaveType {
            label: label.chars().take(128).collect(),
            pattern: extensions
                .iter()
                .map(|extension| format!("*.{extension}"))
                .collect::<Vec<_>>()
                .join(";"),
            suffix: format!(".{first}"),
        });
        if selected {
            self.selected = self.types.len() as u32 + 1;
        }
    }
}

#[derive(Default)]
pub struct Settings {
    stored: Stored,
    current_directory: Option<PathBuf>,
}

pub(crate) fn preference_values(profile: &Path) -> io::Result<serde_json::Value> {
    serde_json::to_value(Stored::read(profile)?).map_err(io::Error::other)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Open,
    Save,
    SaveCopy,
}

pub struct Selection {
    pub paths: Vec<PathBuf>,
    pub open_copy: bool,
    pub approval: Option<SaveApproval>,
}

pub struct SessionSaveSelection {
    pub path: PathBuf,
    pub include_workspace: bool,
    pub legacy_utf16: bool,
    pub approval: SaveApproval,
}

pub fn choose_session_to_load(owner: HWND, extension: Option<&str>) -> io::Result<Option<PathBuf>> {
    let choice = native::show(
        owner,
        native::Mode::SessionOpen { extension },
        None,
        None,
        Some("Load Session"),
        false,
    )?;
    Ok(choice.paths.into_iter().next())
}

pub fn choose_session_to_save(
    owner: HWND,
    extension: Option<&str>,
    workspace: bool,
) -> io::Result<Option<SessionSaveSelection>> {
    let name = extension.map_or_else(
        || OsString::from("session.notex.json"),
        |extension| OsString::from(format!("session.{extension}")),
    );
    let choice = native::show(
        owner,
        native::Mode::SessionSave {
            extension,
            workspace,
        },
        None,
        Some(&name),
        Some("Save Session"),
        false,
    )?;
    let Some(path) = choice.paths.into_iter().next() else {
        return Ok(None);
    };
    let approval = choice
        .approval
        .ok_or_else(|| io::Error::other("Windows did not approve the session destination"))?;
    Ok(Some(SessionSaveSelection {
        path,
        include_workspace: choice.save_workspace,
        legacy_utf16: choice.legacy_session_utf16,
        approval,
    }))
}

pub fn choose_shortcuts_export(owner: HWND) -> io::Result<Option<(PathBuf, SaveApproval)>> {
    let choice = native::show(
        owner,
        native::Mode::ShortcutsExport,
        None,
        Some(OsStr::new("shortcuts.xml")),
        Some("Export Shortcuts XML"),
        false,
    )?;
    let Some(path) = choice.paths.into_iter().next() else {
        return Ok(None);
    };
    let approval = choice
        .approval
        .ok_or_else(|| io::Error::other("Windows did not approve the export destination"))?;
    Ok(Some((path, approval)))
}

pub fn choose_project_workspace_open(owner: HWND, extension: Option<&str>) -> io::Result<Option<PathBuf>> {
    let choice = native::show(owner, native::Mode::ProjectOpen { extension }, None, None,
        Some("Open Project Workspace"), false)?;
    Ok(choice.paths.into_iter().next())
}

pub fn choose_project_workspace_save(
    owner: HWND,
    initial: &Path,
    title: &str,
    extension: Option<&str>,
) -> io::Result<Option<(PathBuf, SaveApproval)>> {
    let choice = native::show(
        owner,
        native::Mode::ProjectSave { extension },
        initial.parent().filter(|directory| directory.is_absolute()),
        initial.file_name(),
        Some(title),
        false,
    )?;
    let Some(path) = choice.paths.into_iter().next() else {
        return Ok(None);
    };
    let approval = choice
        .approval
        .ok_or_else(|| io::Error::other("Windows did not approve the workspace destination"))?;
    Ok(Some((path, approval)))
}

pub struct SaveApproval {
    target: document::SaveTarget,
    lock: Option<File>,
}

impl SaveApproval {
    pub fn target(&self) -> &document::SaveTarget {
        &self.target
    }
}

impl Settings {
    pub fn load() -> io::Result<Self> {
        let stored = match crate::identity::profile_dir() {
            Some(profile) => Stored::read(&profile)?,
            None => Stored::default(),
        };
        Ok(Self {
            stored,
            current_directory: None,
        })
    }

    pub fn note_current_file(&mut self, path: Option<&Path>) {
        if let Some(directory) = path
            .and_then(Path::parent)
            .filter(|path| path.is_absolute())
        {
            self.current_directory = Some(directory.to_owned());
        }
    }

    pub fn choose(
        &mut self,
        owner: HWND,
        purpose: Purpose,
        current_file: Option<&Path>,
        suggested_name: Option<&OsStr>,
        save_types: Option<&SaveTypes>,
    ) -> io::Result<Selection> {
        self.note_current_file(current_file);
        let directory = self.initial_directory();
        let remember = self.stored.policy == Policy::RememberLast;
        let copy = purpose == Purpose::SaveCopy;
        let mode = if purpose == Purpose::Open {
            native::Mode::Open
        } else {
            native::Mode::Save {
                types: save_types,
                append: !self.stored.save_all_types.unwrap_or_default(),
                copy,
            }
        };
        let choice = native::show(
            owner,
            mode,
            directory.as_deref(),
            suggested_name,
            copy.then_some("Save a Copy As"),
            remember,
        )?;
        if remember
            && let Some(directory) = choice.last_directory
            && let Err(error) = self.remember(&directory)
        {
            // Remembering a location should never discard an accepted selection.
            eprintln!("NoteX: could not remember the file dialog directory: {error}");
        }
        if let Some(append) = choice.append_extension
            && let Err(error) = self.remember_save_all_types(!append)
        {
            eprintln!("NoteX: could not remember the save extension preference: {error}");
        }
        Ok(Selection {
            paths: choice.paths,
            open_copy: choice.open_copy,
            approval: choice.approval,
        })
    }

    pub fn edit(&mut self, owner: HWND) -> io::Result<()> {
        let policies = [Policy::FollowCurrent, Policy::RememberLast, Policy::Fixed];
        let labels = [
            "Follow the current document",
            "Remember the last dialog folder",
            "Use a fixed folder",
        ]
        .map(|label| crate::ui_text::tr(label).into_owned());
        let selected = policies
            .iter()
            .position(|policy| *policy == self.stored.policy)
            .unwrap_or_default();
        let Some(InputValue::Selection(index)) = prompt(
            owner,
            "Default Open/Save Directory",
            "Starting folder for file dialogs",
            Input::Select {
                names: &labels,
                selected,
            },
        )?
        else {
            return Ok(());
        };
        let mut next = self.stored.clone();
        next.policy = policies[index];
        if next.policy == Policy::Fixed {
            let initial = stored_path(&self.stored.fixed).or_else(|| self.initial_directory());
            let choice = native::show(
                owner,
                native::Mode::Folder,
                initial.as_deref(),
                None,
                Some("Select the Default Open/Save Directory"),
                false,
            )?;
            let Some(directory) = choice.paths.first() else {
                return Ok(());
            };
            next.fixed = Some(path_units(directory)?);
        }
        if let Some(profile) = crate::identity::profile_dir() {
            let _lock = lock(&profile)?;
            let on_disk = Stored::read(&profile)?;
            if (on_disk.policy, &on_disk.fixed) != (self.stored.policy, &self.stored.fixed) {
                return Err(io::Error::other(
                    "File dialog settings changed in another window. Restart this window to edit them.",
                ));
            }
            next.last = on_disk.last.clone();
            next.save_all_types = on_disk.save_all_types;
            if next != on_disk {
                next.write(&profile)?;
            }
        }
        self.stored = next;
        Ok(())
    }

    fn initial_directory(&self) -> Option<PathBuf> {
        match self.stored.policy {
            Policy::FollowCurrent => self
                .current_directory
                .clone()
                .or_else(|| std::env::current_dir().ok()),
            Policy::RememberLast => stored_path(&self.stored.last),
            Policy::Fixed => stored_path(&self.stored.fixed)
                .filter(|path| path.is_dir())
                .or_else(|| std::env::current_exe().ok()?.parent().map(Path::to_owned)),
        }
    }

    fn remember(&mut self, directory: &Path) -> io::Result<()> {
        let last = path_units(directory)?;
        self.stored.last = Some(last.clone());
        if let Some(profile) = crate::identity::profile_dir() {
            let _lock = lock(&profile)?;
            let mut on_disk = Stored::read(&profile)?;
            if on_disk.policy == Policy::RememberLast && on_disk.last.as_ref() != Some(&last) {
                on_disk.last = Some(last);
                on_disk.write(&profile)?;
            }
        }
        Ok(())
    }

    fn remember_save_all_types(&mut self, all_types: bool) -> io::Result<()> {
        if self.stored.save_all_types.unwrap_or_default() == all_types {
            return Ok(());
        }
        self.stored.save_all_types = Some(all_types);
        if let Some(profile) = crate::identity::profile_dir() {
            let _lock = lock(&profile)?;
            let mut on_disk = Stored::read(&profile)?;
            if on_disk.save_all_types != Some(all_types) {
                on_disk.save_all_types = Some(all_types);
                on_disk.write(&profile)?;
            }
        }
        Ok(())
    }
}

impl Stored {
    fn read(profile: &Path) -> io::Result<Self> {
        let file = match File::open(profile.join(FILENAME)) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Self::from_legacy(profile);
            }
            Err(error) => return Err(error),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "File dialog settings are too large",
            ));
        }
        let mut settings: Self = serde_json::from_slice(&bytes)?;
        if [&settings.fixed, &settings.last]
            .into_iter()
            .flatten()
            .any(|path| !valid_path(path))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid file dialog directory",
            ));
        }
        if settings.save_all_types.is_none() {
            settings.save_all_types = crate::legacy_settings::load(profile)
                .ok()
                .and_then(|defaults| defaults.save_all_types);
        }
        Ok(settings)
    }

    fn from_legacy(profile: &Path) -> io::Result<Self> {
        let defaults = crate::legacy_settings::load(profile)?;
        let Some(legacy) = defaults.open_save_directory else {
            return Ok(Self {
                save_all_types: defaults.save_all_types,
                ..Self::default()
            });
        };
        let policy = match legacy.policy {
            Some(1) => Policy::RememberLast,
            Some(2) => Policy::Fixed,
            _ => Policy::FollowCurrent,
        };
        let path = |value: Option<String>, expand| {
            let value = value.filter(|path| !path.is_empty() && !path.contains('\0'))?;
            let units: Vec<_> = if expand {
                crate::run_commands::expand_environment(&value).ok()?
            } else {
                value.encode_utf16().collect()
            };
            let base = std::path::absolute(profile).ok()?;
            let path = PathBuf::from(OsString::from_wide(&units));
            let path = crate::session_xml::local_absolute(&path, Some(&base)).ok()?;
            crate::session_xml::local_metadata(&path)
                .ok()
                .flatten()
                .filter(|info| info.is_dir())?;
            path_units(&path).ok()
        };
        Ok(Self {
            policy,
            fixed: path(legacy.fixed, true),
            last: path(legacy.last, false),
            save_all_types: defaults.save_all_types,
        })
    }

    fn write(&self, profile: &Path) -> io::Result<()> {
        document::save(
            &profile.join(FILENAME),
            &serde_json::to_string(self)?,
            Encoding::Utf8,
        )
    }
}

fn lock(profile: &Path) -> io::Result<File> {
    fs::create_dir_all(profile)?;
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(profile.join("file-dialog-settings.lock"))
}

fn stored_path(path: &Option<Vec<u16>>) -> Option<PathBuf> {
    path.as_deref()
        .map(|units| OsString::from_wide(units).into())
}

fn path_units(path: &Path) -> io::Result<Vec<u16>> {
    let units: Vec<_> = path.as_os_str().encode_wide().collect();
    if valid_path(&units) {
        Ok(units)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid file dialog directory",
        ))
    }
}

fn valid_path(units: &[u16]) -> bool {
    if units.is_empty() || units.len() > MAX_PATH_UNITS || units.iter().any(|&unit| unit < 32) {
        return false;
    }
    let path = PathBuf::from(OsString::from_wide(units));
    let mut components = path.components();
    matches!(
        components.next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(),
            Prefix::Disk(_) | Prefix::VerbatimDisk(_) | Prefix::UNC(..) | Prefix::VerbatimUNC(..))
    ) && components.next() == Some(Component::RootDir)
        && components.all(|component| match component {
            Component::Normal(name) => !name
                .encode_wide()
                .any(|unit| matches!(unit, 34 | 42 | 58 | 60 | 62 | 63 | 124)),
            _ => false,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn loads_legacy_directories_until_native_settings_exist() -> io::Result<()> {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let profile =
            std::env::temp_dir().join(format!("notex-file-dialog-{}-{nonce}", std::process::id(),));
        fs::create_dir(&profile)?;
        let legacy_xml = profile.join("config.xml");
        let fixed = profile.join("fixed folder");
        fs::create_dir(&fixed)?;
        fs::write(
            &legacy_xml,
            r#"<NotepadPlus><GUIConfigs><GUIConfig name="openSaveDir" value="2"
                defaultDirPath="fixed folder" lastUsedDirPath="..\outside"/>
                </GUIConfigs></NotepadPlus>"#,
        )?;
        let imported = Stored::read(&profile);
        let native = Stored {
            policy: Policy::RememberLast,
            fixed: None,
            last: Some(path_units(&fixed)?),
            save_all_types: None,
        };
        native.write(&profile)?;
        let preferred = Stored::read(&profile);
        fs::remove_file(profile.join(FILENAME))?;
        fs::remove_file(legacy_xml)?;
        fs::remove_dir(&fixed)?;
        fs::remove_dir(&profile)?;
        let imported = imported?;
        assert!(imported.policy == Policy::Fixed);
        assert_eq!(stored_path(&imported.fixed), Some(fixed));
        assert_eq!(imported.last, None);
        assert!(preferred? == native);
        Ok(())
    }

    #[test]
    fn validates_absolute_paths_and_retains_last_named_folder() {
        for rejected in [
            r"C:relative",
            r"C:\folder\..\another",
            r"C:\folder:stream",
            r"\\.\C:\device",
            "C:\\nul\0part",
        ] {
            assert!(path_units(Path::new(rejected)).is_err(), "{rejected}");
        }
        assert!(path_units(Path::new(r"\\server\share\folder")).is_ok());
        let mut settings = Settings::default();
        settings.note_current_file(Some(Path::new(r"C:\named\example.txt")));
        settings.note_current_file(None);
        assert_eq!(
            settings.initial_directory(),
            Some(PathBuf::from(r"C:\named"))
        );
    }
}
