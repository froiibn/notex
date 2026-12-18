use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::sync::{Mutex, MutexGuard, OnceLock};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{HWND, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use super::result_groups::Groups;
use super::{DialogControl, send, wide};

pub(super) const GROUP: u16 = 621;
pub(crate) const CLEAR_ALL: u16 = 336;
pub(crate) const TOGGLE_PURGE: u16 = 337;
pub(crate) const TOGGLE_WRAP: u16 = 343;
pub(crate) const TOGGLE_LINE_GROUPING: u16 = 345;
pub(crate) const SELECT_DOCUMENT: WPARAM = 4;
pub(crate) const SELECT_FILES: WPARAM = 5;
pub(crate) const DOCUMENT_COMPLETED: WPARAM = 6;
pub(crate) const FILES_COMPLETED: WPARAM = 7;

pub(super) const GROUP_CONTROL: DialogControl = (
    GROUP,
    w!("COMBOBOX"),
    w!(""),
    // Not owner drawn, so the shared skin draws it like every other combo box.
    WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32 | CBS_HASSTRINGS as u32,
    [7, 7, 145, 110],
);

const REMOVE_GROUP_READY: *const u16 = w!("notex.Finder.RemoveGroupReady");

const FILE: &str = "finder-settings.json";
const MAX_BYTES: u64 = 256;

static SETTINGS: OnceLock<Mutex<CachedSettings>> = OnceLock::new();

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default)]
struct Settings {
    purge_before_search: bool,
    wrap_long_lines: Option<bool>,
    find_saved_only: Option<bool>,
    one_result_per_line: Option<bool>,
    show_file_groups: bool,
}

struct CachedSettings {
    profile: Option<PathBuf>,
    values: Settings,
}

fn settings() -> MutexGuard<'static, CachedSettings> {
    SETTINGS
        .get_or_init(|| {
            let profile = crate::identity::profile_dir();
            let values = profile
                .as_deref()
                .and_then(|path| load(path).ok())
                .unwrap_or_default();
            Mutex::new(CachedSettings { profile, values })
        })
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(crate) fn purge_enabled() -> bool {
    settings().values.purge_before_search
}

pub(super) fn wrap_enabled() -> bool {
    settings().values.wrap_long_lines.unwrap_or_default()
}

pub(crate) fn find_saved_only() -> bool {
    settings().values.find_saved_only.unwrap_or_default()
}

pub(crate) fn set_find_saved_only(enabled: bool) -> io::Result<()> {
    update(|values| values.find_saved_only = Some(enabled))
}

pub(crate) fn preference_values(profile:&Path)->io::Result<serde_json::Value>{Ok(serde_json::to_value(load(profile)?)?)}
pub(crate) fn reload_preferences()->io::Result<()>{let mut cached=settings();if let Some(profile)=&cached.profile{cached.values=load(profile)?;}Ok(())}

pub(crate) fn one_result_per_line() -> bool {
    settings().values.one_result_per_line.unwrap_or(true)
}

pub(crate) fn show_file_groups() -> bool {
    settings().values.show_file_groups
}

pub(crate) fn set_show_file_groups(enabled: bool) -> io::Result<()> {
    update(|values| values.show_file_groups = enabled)
}

pub(crate) fn toggle_line_grouping() -> io::Result<()> {
    update(|values| values.one_result_per_line = Some(!values.one_result_per_line.unwrap_or(true)))
}

pub(crate) fn toggle_purge() -> io::Result<()> {
    update(|values| values.purge_before_search = !values.purge_before_search)
}

pub(crate) fn toggle_wrap() -> io::Result<()> {
    update(|values| values.wrap_long_lines = Some(!values.wrap_long_lines.unwrap_or_default()))
}

fn update(change: impl FnOnce(&mut Settings)) -> io::Result<()> {
    let mut cached = settings();
    let mut updated = cached.values;
    change(&mut updated);
    if let Some(profile) = &cached.profile {
        fs::create_dir_all(profile)?;
        let data = serde_json::to_string(&updated)?;
        crate::document::save(&profile.join(FILE), &data, crate::document::Encoding::Utf8)?;
    }
    cached.values = updated;
    Ok(())
}

fn load(profile: &Path) -> io::Result<Settings> {
    let file = match File::open(profile.join(FILE)) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return legacy(profile),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Finder settings are too large",
        ));
    }
    let mut values: Settings = serde_json::from_slice(&bytes)?;
    if values.wrap_long_lines.is_none()
        || values.find_saved_only.is_none()
        || values.one_result_per_line.is_none()
    {
        let legacy = legacy(profile).unwrap_or_default();
        values.wrap_long_lines = values.wrap_long_lines.or(legacy.wrap_long_lines);
        values.find_saved_only = values.find_saved_only.or(legacy.find_saved_only);
        values.one_result_per_line = values.one_result_per_line.or(legacy.one_result_per_line);
    }
    Ok(values)
}

fn legacy(profile: &Path) -> io::Result<Settings> {
    crate::shortcuts_xml::read_profile(profile, "config.xml", |root| {
        if let Some(configs) = root.children("GUIConfigs").next() {
            for entry in configs.children("GUIConfig") {
                if entry.attribute("name")?.as_deref() == Some("FinderConfig") {
                    return Ok(Settings {
                        purge_before_search: entry.attribute("purgeBeforeEverySearch")?.as_deref()
                            == Some("yes"),
                        wrap_long_lines: entry
                            .attribute("wrappedLines")?
                            .map(|value| value == "yes"),
                        find_saved_only: entry
                            .attribute("FiF_ignoreunsavedChangesInOpenedFiles")?
                            .map(|value| value == "yes"),
                        one_result_per_line: match entry
                            .attribute("showOnlyOneEntryPerFoundLine")?
                            .as_deref()
                        {
                            Some("yes") => Some(true),
                            Some("no") => Some(false),
                            _ => None,
                        },
                        show_file_groups: false,
                    });
                }
            }
        }
        Ok(Settings::default())
    })
}

pub(super) fn sync<T>(panel: HWND, groups: &Groups<T>, busy: bool) -> io::Result<()> {
    let field = unsafe { GetDlgItem(panel, i32::from(GROUP)) };
    unsafe { RemovePropW(panel, REMOVE_GROUP_READY) };
    send(field, CB_RESETCONTENT, 0, 0);
    for title in groups.titles() {
        let title = wide(title);
        if send(field, CB_ADDSTRING, 0, title.as_ptr() as isize) < 0 {
            send(field, CB_RESETCONTENT, 0, 0);
            unsafe { EnableWindow(field, 0) };
            return Err(io::Error::other(
                "Could not display the search history groups.",
            ));
        }
    }
    if let Some(index) = groups.active() {
        send(field, CB_SETCURSEL, index, 0);
        if !busy {
            unsafe { SetPropW(panel, REMOVE_GROUP_READY, panel) };
        }
    }
    unsafe { EnableWindow(field, i32::from(!busy && groups.titles().len() > 1)) };
    Ok(())
}

pub(super) fn append_actions(menu: HMENU, panel: HWND, can_clear: bool) {
    let clear = if can_clear {
        MF_STRING
    } else {
        MF_STRING | MF_GRAYED
    };
    let remove_group = if unsafe { GetPropW(panel, REMOVE_GROUP_READY) }.is_null() {
        MF_STRING | MF_GRAYED
    } else {
        MF_STRING
    };
    let purge = if purge_enabled() {
        MF_STRING | MF_CHECKED
    } else {
        MF_STRING
    };
    unsafe {
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(
            menu,
            remove_group,
            usize::from(super::result_listbox::REMOVE_GROUP),
            w!("Remove Current Search Group"),
        );
        AppendMenuW(menu, clear, usize::from(CLEAR_ALL), w!("Clear All Results"));
        AppendMenuW(
            menu,
            purge,
            usize::from(TOGGLE_PURGE),
            w!("Purge Before Every Search"),
        );
    }
}

pub(super) fn append_display_actions(menu: HMENU) {
    let state = if wrap_enabled() {
        MF_STRING | MF_CHECKED
    } else {
        MF_STRING
    };
    let grouping = if one_result_per_line() {
        MF_STRING | MF_CHECKED
    } else {
        MF_STRING
    };
    unsafe {
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(
            menu,
            state,
            usize::from(TOGGLE_WRAP),
            w!("Word Wrap Long Lines"),
        );
        AppendMenuW(
            menu,
            grouping,
            usize::from(TOGGLE_LINE_GROUPING),
            w!("One Result Row per Line for New Searches"),
        );
    }
}
