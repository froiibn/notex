use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::*,
    WindowsAndMessaging::{FALT, FCONTROL, FSHIFT, SendMessageW},
};

use crate::shortcut_mapper::Binding;
use crate::shortcuts_xml::{self, Element};

const SCI_ASSIGNCMDKEY: u32 = 2070;
const SCI_CLEARCMDKEY: u32 = 2071;
const SHIFT: u8 = 1;
const CTRL: u8 = 2;
const ALT: u8 = 4;

struct Definition {
    command: u32,
    menu: u16,
    chords: &'static [u32],
}

include!(concat!(env!("OUT_DIR"), "/scintilla_keymap.rs"));

type Command = (u32, u16);
type Overrides = BTreeMap<Command, Vec<u32>>;
type Assignments = BTreeMap<u32, u32>;

#[derive(Default)]
pub struct Keymap(Vec<(u32, Option<u32>)>);

impl Keymap {
    pub fn load() -> io::Result<Self> {
        match crate::identity::profile_dir() {
            Some(profile) => Self::load_profile(&profile),
            None => Ok(Self::default()),
        }
    }

    fn load_profile(profile: &Path) -> io::Result<Self> {
        shortcuts_xml::read(profile, |root| {
            let mut overrides = Overrides::new();
            if let Some(section) = root.children("ScintillaKeys").next() {
                for entry in section.children("ScintKey") {
                    if let Some((command, keys)) = read_entry(entry)? {
                        overrides.insert(command, keys);
                    }
                }
            }
            Ok(Self::changes(&overrides))
        })
    }

    fn changes(overrides: &Overrides) -> Self {
        if overrides.is_empty() {
            return Self::default();
        }
        let mut baseline = Assignments::new();
        let mut effective = Assignments::new();
        // The original program assigns the table backwards, giving the first
        // command in its displayed list priority on a shared chord.
        for item in DEFAULTS.iter().rev() {
            let chords = overrides
                .get(&(item.command, item.menu))
                .map_or(item.chords, Vec::as_slice);
            baseline.extend(item.chords.iter().map(|&chord| (chord, item.command)));
            effective.extend(chords.iter().map(|&chord| (chord, item.command)));
        }
        let clears = baseline
            .keys()
            .filter(|chord| !effective.contains_key(chord))
            .map(|&chord| (chord, None));
        let assigns = effective
            .iter()
            .filter(|(chord, command)| baseline.get(chord) != Some(command))
            .map(|(&chord, &command)| (chord, Some(command)));
        Self(clears.chain(assigns).collect())
    }

    pub(crate) fn macro_reserved_bindings(&self) -> impl Iterator<Item = Binding> + '_ {
        let mut chords: BTreeSet<_> = DEFAULTS
            .iter()
            .flat_map(|definition| definition.chords.iter().copied())
            .collect();
        for &(chord, command) in &self.0 {
            if command.is_some() {
                chords.insert(chord);
            } else {
                chords.remove(&chord);
            }
        }
        Binding::combinations().filter(move |binding| {
            let key = binding.accelerator(0);
            let mut modifiers = 0;
            for (flag, modifier) in [(FCONTROL, CTRL), (FALT, ALT), (FSHIFT, SHIFT)] {
                if key.fVirt & flag != 0 {
                    modifiers |= modifier;
                }
            }
            chords.contains(&key_definition(key.key, modifiers))
        })
    }

    /// Apply once to the freshly created editor views. Their key maps belong
    /// to the controls, so subsequent tab switches and clones retain them.
    pub fn apply(&self, editors: [HWND; 2]) {
        for editor in editors.into_iter().filter(|hwnd| !hwnd.is_null()) {
            for &(chord, command) in &self.0 {
                let (message, command) = match command {
                    Some(command) => (SCI_ASSIGNCMDKEY, command as isize),
                    None => (SCI_CLEARCMDKEY, 0),
                };
                unsafe { SendMessageW(editor, message, chord as usize, command) };
            }
        }
    }
}

fn read_entry(entry: &Element<'_>) -> io::Result<Option<(Command, Vec<u32>)>> {
    let Some(command) = entry.number::<u32>("ScintID")? else {
        return Ok(None);
    };
    let Some(menu) = entry.number::<u16>("menuCmdID")? else {
        return Ok(None);
    };
    if !DEFAULTS
        .iter()
        .any(|item| item.command == command && item.menu == menu)
    {
        return Ok(None);
    }
    let Some(primary) = read_chord(entry, false)? else {
        return Ok(None);
    };
    let mut keys = Vec::new();
    keys.extend((primary != 0).then_some(primary));
    for alias in entry.children("NextKey") {
        if let Some(chord) = read_chord(alias, true)?
            && chord != 0
            && !keys.contains(&chord)
        {
            keys.push(chord);
        }
    }
    Ok(Some(((command, menu), keys)))
}

fn read_chord(entry: &Element<'_>, require_modifiers: bool) -> io::Result<Option<u32>> {
    let key = match entry.number::<i32>("Key")? {
        Some(0) => return Ok(Some(0)),
        Some(key @ 1..=255) => key as u16,
        // Older configurations can contain signed-byte virtual key codes.
        Some(key @ -128..=-2) => (key as i8 as u8).into(),
        _ => return Ok(None),
    };
    if !valid_key(key) {
        return Ok(None);
    }
    let mut modifiers = 0;
    for (name, modifier) in [("Ctrl", CTRL), ("Alt", ALT), ("Shift", SHIFT)] {
        match entry.attribute(name)?.as_deref() {
            Some("yes") => modifiers |= modifier,
            Some("no") => {}
            None if !require_modifiers => {}
            _ => return Ok(None),
        }
    }
    Ok(Some(key_definition(key, modifiers)))
}

fn valid_key(key: u16) -> bool {
    matches!(
        key,
        VK_BACK
            | VK_TAB
            | VK_RETURN
            | VK_PAUSE
            | VK_CAPITAL
            | VK_ESCAPE
            | VK_SPACE
            | VK_PRIOR..=VK_DOWN
            | VK_SNAPSHOT
            | VK_INSERT
            | VK_DELETE
            | VK_0..=VK_9
            | VK_A..=VK_Z
            | VK_NUMPAD0..=VK_DIVIDE
            | VK_F1..=VK_F24
            | VK_NUMLOCK
            | VK_SCROLL
            | VK_OEM_1..=VK_OEM_3
            | VK_OEM_4..=VK_OEM_8
            | VK_OEM_102
    )
}

const fn key_definition(key: u16, modifiers: u8) -> u32 {
    // Windows virtual keys to SCK_* as in the original shortcut adapter.
    let key = match key {
        VK_DOWN => 300,
        VK_UP => 301,
        VK_LEFT => 302,
        VK_RIGHT => 303,
        VK_HOME => 304,
        VK_END => 305,
        VK_PRIOR => 306,
        VK_NEXT => 307,
        VK_DELETE => 308,
        VK_INSERT => 309,
        VK_ESCAPE => 7,
        VK_ADD => 310,
        VK_SUBTRACT => 311,
        VK_DIVIDE => 312,
        VK_OEM_2 => b'/' as u16,
        VK_OEM_3 => b'`' as u16,
        VK_OEM_4 => b'[' as u16,
        VK_OEM_5 => b'\\' as u16,
        VK_OEM_6 => b']' as u16,
        _ => key,
    };
    ((modifiers as u32) << 16) | key as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn imports_replacement_chords_and_leaves_unmodified_defaults() -> io::Result<()> {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let profile =
            std::env::temp_dir().join(format!("notex-scintkeys-{}-{nonce}", std::process::id()));
        fs::create_dir(&profile)?;
        let path = profile.join("shortcuts.xml");
        fs::write(
            &path,
            r#"<NotepadPlus><ScintillaKeys>
                <ScintKey ScintID="2304" menuCmdID="0" Key="119">
                    <NextKey Key="120" Ctrl="no" Alt="no" Shift="yes"/>
                    <NextKey Key="-65" Ctrl="yes" Alt="no" Shift="no"/>
                    <NextKey Key="122"/>
                </ScintKey>
                <ScintKey ScintID="2306" menuCmdID="0" Key="0"/>
                <ScintKey ScintID="2300" menuCmdID="0" Key="0">
                    <NextKey Key="121" Ctrl="no" Alt="no" Shift="no"/>
                </ScintKey>
                <ScintKey ScintID="2302" menuCmdID="0" Key="300"/>
                <ScintKey ScintID="2316" menuCmdID="1" Key="124"/>
                <ScintKey ScintID="2358" menuCmdID="0" Key="125"/>
                <ScintKey ScintID="2013" menuCmdID="42007" Key="0"/>
            </ScintillaKeys></NotepadPlus>"#,
        )?;
        let imported = Keymap::load_profile(&profile);
        fs::remove_file(&path)?;
        let reset = Keymap::load_profile(&profile);
        fs::remove_dir(&profile)?;
        let changed: BTreeMap<_, _> = imported?.0.into_iter().collect();
        assert_eq!(
            changed,
            BTreeMap::from([
                (key_definition(VK_LEFT, 0), None),
                (key_definition(VK_RIGHT, 0), None),
                (key_definition(VK_DOWN, 0), None),
                (key_definition(VK_A, CTRL), None),
                (key_definition(VK_F8, 0), Some(2304)),
                (key_definition(VK_F9, SHIFT), Some(2304)),
                (key_definition(VK_OEM_2, CTRL), Some(2304)),
                (key_definition(VK_F10, 0), Some(2300)),
            ]),
        );
        assert!(reset?.0.is_empty());
        Ok(())
    }
}
