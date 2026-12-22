use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetMenuItemCount, GetMenuItemInfoW, HMENU, MENUITEMINFOW, MFT_BITMAP, MFT_OWNERDRAW,
    MFT_RIGHTORDER, MFT_SEPARATOR, MIIM_FTYPE, MIIM_ID, MIIM_STRING, MIIM_SUBMENU,
    SetMenuItemInfoW,
};

use crate::document::{self, Encoding};
use crate::shortcuts_xml;

const PREFERENCE_FILE: &str = "locale.json";
const MAX_PREFERENCE_BYTES: usize = 256;

pub struct Locale {
    pub id: &'static str,
    pub name: &'static str,
    pub rtl: bool,
    source_filename: &'static str,
    pub untitled_prefix: &'static str,
    main: &'static [(&'static str, &'static str)],
    submenus: &'static [(&'static str, &'static str)],
    commands: &'static [(u16, &'static str)],
    preferences: &'static [(u16, &'static str)],
    dialogs: &'static [(&'static str, u16, &'static str)],
}

include!(concat!(env!("OUT_DIR"), "/menu_localization.rs"));

impl Locale {
    pub const fn source_filename(&self) -> &'static str {
        self.source_filename
    }

    pub fn main_label(&self, key: &str) -> Option<&'static str> {
        lookup(self.main, key)
    }

    pub fn submenu_label(&self, key: &str) -> Option<&'static str> {
        lookup(self.submenus, key)
    }

    pub fn command_label(&self, original_id: u16) -> Option<&'static str> {
        self.commands
            .binary_search_by_key(&original_id, |&(id, _)| id)
            .ok()
            .map(|index| self.commands[index].1)
    }

    pub fn preference_label(&self, id: u16, fallback: &'static str) -> &'static str {
        self.preferences
            .binary_search_by_key(&id, |&(id, _)| id)
            .map_or(fallback, |index| self.preferences[index].1)
    }

    /// Native dialog tag path (for example `StyleConfig/SubDialog`) and the
    /// original resource ID. Keeping the path avoids collisions between pages.
    pub fn dialog_label(&self, dialog: &str, id: u16, fallback: &'static str) -> &'static str {
        self.dialogs
            .binary_search_by(|&(tag, control, _)| (tag, control).cmp(&(dialog, id)))
            .map_or(fallback, |index| self.dialogs[index].2)
    }
}

fn lookup(labels: &[(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    labels
        .binary_search_by(|&(candidate, _)| candidate.cmp(key))
        .ok()
        .map(|index| labels[index].1)
}

pub fn locales() -> &'static [Locale] {
    CATALOG
}

pub fn find(id: &str) -> Option<&'static Locale> {
    let id = id.trim();
    let stem = match id.rsplit_once('.') {
        Some((stem, suffix)) if suffix.eq_ignore_ascii_case("xml") => stem,
        _ => id,
    };
    locales().iter().find(|locale| {
        locale.id.eq_ignore_ascii_case(stem)
            || locale
                .source_filename()
                .strip_suffix(".xml")
                .is_some_and(|alias| alias.eq_ignore_ascii_case(stem))
    })
}

pub fn english() -> &'static Locale {
    find("english").expect("the menu catalog always includes English")
}

/// The language of a profile that has not chosen one: Korean on a Korean Windows,
/// otherwise English. `NOTEX_UI_LANGUAGE` replaces it, for tests that read the interface.
pub fn system() -> &'static Locale {
    if cfg!(test) {
        return english();
    }
    std::env::var("NOTEX_UI_LANGUAGE")
        .ok()
        .and_then(|id| find(&id))
        .unwrap_or_else(|| for_windows(unsafe { GetUserDefaultUILanguage() }))
}

fn for_windows(language: u16) -> &'static Locale {
    const PRIMARY_LANGUAGE: u16 = 0x3ff;
    const LANG_KOREAN: u16 = 0x12;
    if language & PRIMARY_LANGUAGE == LANG_KOREAN {
        find("korean").unwrap_or_else(english)
    } else {
        english()
    }
}

/// The language this process shows.
pub fn active() -> &'static Locale {
    if crate::ui_text::korean() { find("korean").unwrap_or_else(english) } else { english() }
}

pub struct Selection {
    pub locale: &'static Locale,
    pub native_filename: Option<String>,
}

impl Selection {
    pub fn explicit(locale: &'static Locale) -> Self {
        Self {
            locale,
            native_filename: Some(locale.source_filename().to_owned()),
        }
    }
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            locale: system(),
            native_filename: None,
        }
    }
}

pub fn load() -> io::Result<&'static Locale> {
    load_selection().map(|selection| selection.locale)
}

pub fn load_selection() -> io::Result<Selection> {
    if let Some(directory) = crate::identity::profile_dir() {
        if let Some(locale) = load_preference(&directory)? {
            return Ok(Selection::explicit(locale));
        }
        if let Some(selection) = legacy_selection(&directory)? {
            return Ok(selection);
        }
    }
    let executable = std::env::current_exe()?;
    let selection = match executable.parent() {
        Some(installation) => legacy_selection(installation)?,
        None => None,
    };
    Ok(selection.unwrap_or_default())
}

fn load_preference(directory: &Path) -> io::Result<Option<&'static Locale>> {
    let file = match File::open(directory.join(PREFERENCE_FILE)) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(MAX_PREFERENCE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_PREFERENCE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Menu language preference is too large",
        ));
    }
    let id: String = serde_json::from_slice(&bytes)?;
    // Up to 0.1.26 other languages could be chosen; such a profile follows Windows now.
    Ok(find(&id))
}

fn legacy_selection(directory: &Path) -> io::Result<Option<Selection>> {
    // The legacy file can select a bundled catalog. Keep its exact filename
    // spelling for the plugin ABI, including explicitly selected English.
    let declared = shortcuts_xml::read_profile(directory, "nativeLang.xml", |root| {
        let filename = root
            .children("Native-Langue")
            .next()
            .map(|native| native.attribute("filename"))
            .transpose()?
            .flatten();
        Ok(Some(filename))
    })?;
    Ok(declared.map(|filename| {
        let Some(filename) = filename else {
            return Selection::default();
        };
        let Some(locale) = locales()
            .iter()
            .find(|locale| locale.source_filename().eq_ignore_ascii_case(&filename))
        else {
            return Selection::default();
        };
        Selection {
            locale,
            native_filename: Some(filename),
        }
    }))
}

pub fn save(locale: &Locale) -> io::Result<()> {
    let Some(directory) = crate::identity::profile_dir() else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "No profile is available for the menu language preference",
        ));
    };
    fs::create_dir_all(&directory)?;
    let data = serde_json::to_string(locale.id)?;
    document::save(&directory.join(PREFERENCE_FILE), &data, Encoding::Utf8)
}

/// Apply translated labels to existing command items without modifying IDs or states.
/// The caller supplies the mapping from original IDs to the application's IDs.
pub fn apply_commands(
    menu: HMENU,
    locale: &Locale,
    mut map_legacy: impl FnMut(u16) -> Option<u16>,
) -> io::Result<()> {
    let labels: BTreeMap<_, _> = locale
        .commands
        .iter()
        .filter_map(|&(id, label)| map_legacy(id).map(|id| (u32::from(id), label)))
        .collect();
    visit_menu(menu, &mut |menu, position, item| {
        if !item.hSubMenu.is_null()
            || item.fType & (MFT_BITMAP | MFT_OWNERDRAW | MFT_SEPARATOR) != 0
        {
            return Ok(());
        }
        if let Some(&label) = labels.get(&item.wID) {
            replace_label(menu, position, item.cch, label)?;
        }
        Ok(())
    })
}

/// Control cascading submenu direction while leaving the editor layout independent.
pub fn set_direction(menu: HMENU, rtl: bool) -> io::Result<()> {
    visit_menu(menu, &mut |menu, position, item| {
        if item.hSubMenu.is_null() {
            return Ok(());
        }
        let mut update = menu_item_info(MIIM_FTYPE);
        update.fType = if rtl {
            item.fType | MFT_RIGHTORDER
        } else {
            item.fType & !MFT_RIGHTORDER
        };
        if update.fType != item.fType {
            set_item(menu, position, &update)?;
        }
        Ok(())
    })
}

fn visit_menu(
    menu: HMENU,
    visit: &mut impl FnMut(HMENU, u32, &MENUITEMINFOW) -> io::Result<()>,
) -> io::Result<()> {
    let count = unsafe { GetMenuItemCount(menu) };
    if count < 0 {
        return Err(io::Error::last_os_error());
    }
    for position in 0..count as u32 {
        let mut item = menu_item_info(MIIM_FTYPE | MIIM_ID | MIIM_SUBMENU | MIIM_STRING);
        get_item(menu, position, &mut item)?;
        visit(menu, position, &item)?;
        if !item.hSubMenu.is_null() {
            visit_menu(item.hSubMenu, visit)?;
        }
    }
    Ok(())
}

fn replace_label(menu: HMENU, position: u32, previous_len: u32, label: &str) -> io::Result<()> {
    let mut previous = vec![0; previous_len as usize + 1];
    let mut item = menu_item_info(MIIM_STRING);
    item.dwTypeData = previous.as_mut_ptr();
    item.cch = previous_len + 1;
    get_item(menu, position, &mut item)?;
    previous.truncate(item.cch as usize);
    let shortcut = previous
        .iter()
        .position(|&unit| unit == u16::from(b'\t'))
        .map_or(&[][..], |tab| &previous[tab..]);
    // The catalog strings already carry Win32 mnemonic and literal ampersand escapes.
    let mut label: Vec<_> = label
        .encode_utf16()
        .chain(shortcut.iter().copied())
        .chain([0])
        .collect();
    item.dwTypeData = label.as_mut_ptr();
    item.cch = (label.len() - 1) as u32;
    set_item(menu, position, &item)
}

fn menu_item_info(mask: u32) -> MENUITEMINFOW {
    MENUITEMINFOW {
        cbSize: size_of::<MENUITEMINFOW>() as u32,
        fMask: mask,
        ..Default::default()
    }
}

fn get_item(menu: HMENU, position: u32, item: &mut MENUITEMINFOW) -> io::Result<()> {
    if unsafe { GetMenuItemInfoW(menu, position, 1, item) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn set_item(menu: HMENU, position: u32, item: &MENUITEMINFOW) -> io::Result<()> {
    if unsafe { SetMenuItemInfoW(menu, position, 1, item) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod dialog_tests {
    use super::*;
    #[test]
    fn a_new_profile_follows_windows_in_korean_and_english() {
        assert_eq!(locales().iter().map(|locale| locale.id).collect::<Vec<_>>(), ["english", "korean"]);
        assert_eq!(for_windows(0x0412).id, "korean");
        for other in [0x0409, 0x0411, 0x040c, 0x0401] {
            assert_eq!(for_windows(other).id, "english");
        }
    }
    #[test]
    fn dialog_paths_keep_same_resource_ids_independent() {
        let korean = find("korean").unwrap();
        assert_eq!(korean.dialog_label("StyleConfig", 2301, "fallback"), "저장 후 닫기");
        assert_eq!(korean.dialog_label("StyleConfig/SubDialog", 2214, "fallback"), "기본 확장자:");
        assert_eq!(korean.dialog_label("StyleConfig", 2, "fallback"), "취소");
        assert_eq!(korean.dialog_label("PluginsAdminDlg", 2, "fallback"), "닫기");
        assert_eq!(korean.dialog_label("UnknownDialog", 2, "fallback"), "fallback");
        for locale in locales() {
            assert!(locale.dialogs.windows(2).all(|pair| (pair[0].0,pair[0].1) < (pair[1].0,pair[1].1)));
        }
    }
}
