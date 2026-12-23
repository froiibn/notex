//! Find Command: every command of the menu bar in one list, filtered by its Korean and
//! English name and by the menu it is in.
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    fs, io,
    path::Path,
};

use windows_sys::{
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::*},
    core::w,
};

use crate::{
    document::{self, Encoding},
    quick_open::{self, Row, Texts},
    workbench::Palette,
};

pub const COMMAND: u16 = 44191;
const RECENT_LIMIT: usize = 10;
const FILENAME: &str = "recent-commands.json";

thread_local! {
    /// The English names, read before the menus are translated. They are also what tells
    /// a command from an entry such as a recent file, whose ID means another file tomorrow.
    static ENGLISH: RefCell<HashMap<u16, String>> = RefCell::default();
}

struct Command {
    id: u16,
    name: String,
    path: String,
    shortcut: String,
    enabled: bool,
    checked: bool,
}

/// Call with the menu bar while its labels are still in English.
pub fn remember(bar: HMENU) {
    let names = commands(bar).into_iter().map(|command| (command.id, command.name));
    ENGLISH.with_borrow_mut(|english| english.extend(names));
}

/// The command to run, or none when the list was closed.
pub fn open(owner: HWND, palette: Palette, bar: HMENU) -> io::Result<Option<u16>> {
    let path = crate::identity::profile_dir().map(|profile| profile.join(FILENAME));
    let mut recent = path.as_deref().map_or_else(Vec::new, load);
    let mut commands = commands(bar);
    commands.retain(|command| command.id != COMMAND);
    // Stable: the commands used last come first, the others stay in the order of the menus.
    commands.sort_by_key(|command| {
        recent.iter().position(|&id| id == command.id).unwrap_or(usize::MAX)
    });
    let rows = ENGLISH.with_borrow(|english| {
        commands
            .iter()
            .map(|command| Row {
                name: command.name.clone(),
                parent: command.path.clone(),
                hint: command.shortcut.clone(),
                other: english.get(&command.id).cloned().unwrap_or_default(),
                icon: if command.checked { "lucide-check" } else { "" },
                enabled: command.enabled,
            })
            .collect()
    });
    let texts = Texts {
        title: w!("Find Command"),
        filter: w!("Type the name of a command"),
        list: w!("Matching commands"),
        close: w!("Close the command list"),
        empty: "No matching commands",
    };
    let Some(index) = quick_open::pick(owner, palette, texts, rows)? else {
        return Ok(None);
    };
    let id = commands[index].id;
    if let Some(path) = path
        && ENGLISH.with_borrow(|english| english.contains_key(&id))
    {
        recent.retain(|&other| other != id);
        recent.insert(0, id);
        recent.truncate(RECENT_LIMIT);
        // The order of the list is a convenience: failing to keep it must not stop the command.
        let _ = save(&path, &recent);
    }
    Ok(Some(id))
}

fn load(path: &Path) -> Vec<u16> {
    fs::read(path)
        .ok()
        .and_then(|data| serde_json::from_slice::<Vec<u16>>(&data).ok())
        .map_or_else(Vec::new, |mut recent| {
            recent.truncate(RECENT_LIMIT);
            recent
        })
}

fn save(path: &Path, recent: &[u16]) -> io::Result<()> {
    if let Some(profile) = path.parent() {
        fs::create_dir_all(profile)?;
    }
    document::save(path, &serde_json::to_string(recent)?, Encoding::Utf8)
}

/// The commands under `menu` in menu order, each once.
fn commands(menu: HMENU) -> Vec<Command> {
    let mut found = Vec::new();
    collect(menu, "", &mut HashSet::new(), &mut found);
    found
}

fn collect(menu: HMENU, path: &str, seen: &mut HashSet<u16>, found: &mut Vec<Command>) {
    for position in 0..unsafe { GetMenuItemCount(menu) }.max(0) as u32 {
        let mut text = [0u16; 1024];
        let mut item = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_ID | MIIM_FTYPE | MIIM_STATE | MIIM_SUBMENU | MIIM_STRING,
            dwTypeData: text.as_mut_ptr(),
            cch: text.len() as u32,
            ..Default::default()
        };
        if unsafe { GetMenuItemInfoW(menu, position, 1, &mut item) } == 0
            || item.fType & (MFT_SEPARATOR | MFT_OWNERDRAW | MFT_BITMAP) != 0
        {
            continue;
        }
        let text = String::from_utf16_lossy(&text[..item.cch as usize]);
        let (caption, shortcut) = text.split_once('\t').unwrap_or((&text, ""));
        let name = plain(caption);
        if !item.hSubMenu.is_null() {
            let path = if path.is_empty() { name } else { format!("{path} › {name}") };
            collect(item.hSubMenu, &path, seen, found);
        } else if let Ok(id) = u16::try_from(item.wID)
            && id != 0
            && !name.is_empty()
            && seen.insert(id)
        {
            found.push(Command {
                id,
                name,
                path: path.to_owned(),
                shortcut: shortcut.to_owned(),
                enabled: item.fState & MFS_DISABLED == 0,
                checked: item.fState & MFS_CHECKED != 0,
            });
        }
    }
}

/// A menu caption without its mnemonic, which Korean labels carry as "(&X)".
fn plain(caption: &str) -> String {
    let mut text = caption.to_owned();
    if let Some(at) = text.find("(&")
        && text[at + 2..].chars().nth(1) == Some(')')
    {
        let end = at + text[at..].find(')').unwrap_or(0) + 1;
        text.replace_range(at..end, "");
    }
    let mut result = String::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    while let Some(ch) = rest.next() {
        if ch != '&' || rest.next_if_eq(&'&').is_some() {
            result.push(ch);
        }
    }
    result.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captions_lose_their_mnemonics_only() {
        assert_eq!(plain("&Find..."), "Find...");
        assert_eq!(plain("찾기(&F)..."), "찾기...");
        assert_eq!(plain("제어 문자 && 유니코드"), "제어 문자 & 유니코드");
        assert_eq!(plain("{} [] () 사이(&e)"), "{} [] () 사이");
    }

    #[test]
    fn a_menu_is_listed_once_with_its_path_and_state() {
        unsafe {
            let (bar, edit, lines) = (CreateMenu(), CreatePopupMenu(), CreatePopupMenu());
            AppendMenuW(edit, MF_STRING, 7, w!("&Undo\tCtrl+Z"));
            AppendMenuW(edit, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(lines, MF_STRING | MF_GRAYED, 8, w!("&Join"));
            AppendMenuW(lines, MF_STRING | MF_CHECKED, 9, w!("Wrap"));
            AppendMenuW(edit, MF_POPUP, lines as usize, w!("&Line Operations"));
            AppendMenuW(edit, MF_STRING, 7, w!("Undo again"));
            AppendMenuW(bar, MF_POPUP, edit as usize, w!("&Edit"));
            let found = commands(bar);
            DestroyMenu(bar);
            let row = |at: usize| {
                let c: &Command = &found[at];
                (c.id, c.name.as_str(), c.path.as_str(), c.shortcut.as_str(), c.enabled, c.checked)
            };
            assert_eq!(found.len(), 3);
            assert_eq!(row(0), (7, "Undo", "Edit", "Ctrl+Z", true, false));
            assert_eq!(row(1), (8, "Join", "Edit › Line Operations", "", false, false));
            assert_eq!(row(2), (9, "Wrap", "Edit › Line Operations", "", true, true));
        }
    }
}
