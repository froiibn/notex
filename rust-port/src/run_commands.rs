use std::{
    borrow::Cow,
    cell::RefCell,
    ffi::{OsStr, OsString},
    fs,
    io::{self, Read},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::OpenOptionsExt,
    },
    path::{Component, Path, PathBuf, Prefix},
    process::Command,
    ptr::{null, null_mut},
    rc::Rc,
};

use quick_xml::events::{BytesEnd, BytesStart, Event};
use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{DEFAULT_GUI_FONT, GetStockObject};
use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR,
    OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Controls::EM_SETLIMITTEXT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, SetFocus, VK_F1, VK_F3, VK_F6,
};
use windows_sys::Win32::UI::Shell::{PathFindExtensionW, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use crate::{
    document::{self, Encoding},
    editor::Editor,
    shortcut_mapper::{Binding, NativeTable},
    shortcuts_xml::{self, LegacyOrigin, LegacySnapshot},
};

pub const RUN: u16 = 49000;
pub const VALIDATE_SHORTCUTS: u16 = 49001;
const RESET_DRAFT_ORIGIN: u16 = 325;
const RUN_NOW: u16 = 326;
const SAVE_COMMAND: u16 = 327;
const DELETE_COMMAND: u16 = 328;
const SELECT_COMMAND: u16 = 329;
const FIRST_NAMED: u16 = 21000;
const END_NAMED: u16 = 21499;

const BROWSE: i32 = 1901;
const COMMAND: i32 = 1902;
const SAVE: i32 = 1904;
const VARIABLES_BUTTON: i32 = 1905;
const SAVED: i32 = 1906;
const REMOVE: i32 = 1907;
const FEEDBACK: i32 = 1908;
const NAME_FIELD: i32 = 1910;
const NAME_FEEDBACK: i32 = 1911;
const FIRST_VARIABLE: i32 = 1960;

const MAX_COMMAND_UNITS: usize = 32_766;
const MAX_NAME_UNITS: usize = 128;
const MAX_CONTEXT_BYTES: usize = 8_192;
const MAX_LIBRARY_BYTES: u64 = 8 * 1024 * 1024;
const HISTORY_LIMIT: usize = 20;
const VERSION: u8 = 1;

const OPEN_SELECTED: &str = "$(NPP_FULL_FILE_PATH) $(CURRENT_WORD) -nosession -multiInst";
const SCI_GETCODEPAGE: u32 = 2137;
const SCI_GETSELECTIONSTART: u32 = 2143;
const SCI_GETSELECTIONEND: u32 = 2145;
const SCI_SELECTIONISRECTANGLE: u32 = 2372;
const SCI_GETSELECTIONS: u32 = 2570;
const SCI_GETRANGEPOINTER: u32 = 2643;

const VARIABLES: &[(&str, &str)] = &[
    ("FULL_CURRENT_PATH", "Full path to the active file"),
    ("CURRENT_DIRECTORY", "Active file directory"),
    ("FILE_NAME", "Active file name"),
    ("NAME_PART", "File name without extension"),
    ("EXT_PART", "File extension with the dot"),
    ("CURRENT_WORD", "Selection or word under the caret"),
    ("NOTEX_DIRECTORY", "notex executable directory"),
    ("NOTEX_FULL_FILE_PATH", "Full path to notex"),
    ("CURRENT_LINE", "Zero-based caret line"),
    ("CURRENT_COLUMN", "Zero-based caret column"),
    ("CURRENT_LINESTR", "Current line text"),
];

pub fn is_execution_command(id: u16) -> bool {
    id == RUN_NOW || (FIRST_NAMED..END_NAMED).contains(&id)
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn ExpandEnvironmentStringsW(source: *const u16, destination: *mut u16, size: u32) -> u32;
}

#[derive(Clone, Deserialize, PartialEq, Eq, Serialize)]
struct NamedCommand {
    id: u16,
    name: String,
    command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    binding: Option<Binding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    origin: Option<LegacyOrigin>,
}

#[derive(Deserialize, Serialize)]
struct Library {
    version: u8,
    commands: Vec<NamedCommand>,
}

#[derive(Default)]
pub struct RunCommands {
    dialog: HWND,
    storage: Option<PathBuf>,
    commands: Vec<NamedCommand>,
    accelerators: Option<Rc<NativeTable>>,
    history: Vec<String>,
    draft_origin: Option<LegacyOrigin>,
    menu_changed: bool,
}

impl RunCommands {
    pub fn load(profile: Option<&Path>) -> io::Result<Self> {
        let storage = profile.map(|directory| directory.join("run-commands.json"));
        let commands = match &storage {
            Some(path) => load_library(path)?,
            None => default_commands(),
        };
        let accelerators = command_accelerators(&commands)?;
        Ok(Self {
            storage,
            commands,
            accelerators,
            ..Self::default()
        })
    }

    pub fn dialog(&self) -> HWND {
        if unsafe { IsWindowVisible(self.dialog) } == 0 {
            null_mut()
        } else {
            self.dialog
        }
    }

    pub fn menu_items(&self) -> impl Iterator<Item = (u16, String, Option<&str>)> {
        self.commands.iter().map(|entry| {
            let mut label = entry.name.replace('&', "&&");
            if let Some(binding) = entry.binding {
                label.push('\t');
                label.push_str(&binding.label());
            }
            (entry.id, label, entry.folder.as_deref())
        })
    }

    pub(crate) fn write_legacy(
        &self,
        writer: &mut shortcuts_xml::LegacyWriter<'_>,
    ) -> io::Result<()> {
        writer.write_event(Event::Start(BytesStart::new("UserDefinedCommands")))?;
        for entry in &self.commands {
            let mut node = BytesStart::new("Command");
            shortcuts_xml::put_attribute(&mut node, "name", &entry.name)?;
            if let Some(folder) = &entry.folder {
                shortcuts_xml::put_attribute(&mut node, "FolderName", folder)?;
            }
            Binding::put_xml(&mut node, entry.binding);
            writer.write_event(Event::Start(node))?;
            writer.write_event(Event::Text(shortcuts_xml::text(&entry.command)?))?;
            writer.write_event(Event::End(BytesEnd::new("Command")))?;
        }
        writer.write_event(Event::End(BytesEnd::new("UserDefinedCommands")))
    }

    pub fn accelerators(&self) -> Option<Rc<NativeTable>> {
        self.accelerators.clone()
    }

    pub fn take_menu_changed(&mut self) -> bool {
        std::mem::take(&mut self.menu_changed)
    }

    pub fn command(
        &mut self,
        id: u16,
        owner: HWND,
        editor: &Editor,
        current_file: impl FnOnce() -> OsString,
    ) -> io::Result<bool> {
        match id {
            VALIDATE_SHORTCUTS => review_legacy_shortcuts(owner)?,
            RUN => {
                if self.dialog.is_null() {
                    self.dialog = create_run_dialog(owner)?;
                    self.update_saved(None);
                }
                set_text(self.dialog, FEEDBACK, "");
                unsafe {
                    ShowWindow(self.dialog, SW_SHOW);
                    SetForegroundWindow(self.dialog);
                    SetFocus(control(self.dialog, COMMAND));
                }
            }
            RUN_NOW | SAVE_COMMAND | DELETE_COMMAND | SELECT_COMMAND | RESET_DRAFT_ORIGIN
                if !self.dialog().is_null() =>
            {
                let result = match id {
                    RUN_NOW => self.run_input(owner, editor, Path::new(&current_file())),
                    SAVE_COMMAND => self.save_input(),
                    DELETE_COMMAND => self.delete_input(),
                    SELECT_COMMAND => self.select_input(),
                    RESET_DRAFT_ORIGIN => {
                        self.draft_origin = None;
                        Ok(())
                    }
                    _ => unreachable!(),
                };
                if let Err(error) = result {
                    set_text(self.dialog, FEEDBACK, &error.to_string());
                }
            }
            FIRST_NAMED..END_NAMED => {
                let Some(entry) = self.commands.iter().find(|entry| entry.id == id) else {
                    return Ok(false);
                };
                self.require_origin(entry.origin.as_ref())?;
                launch(owner, &entry.command, editor, Path::new(&current_file()))?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn require_origin(&self, origin: Option<&LegacyOrigin>) -> io::Result<()> {
        if let Some(origin) = origin {
            let profile = self
                .storage
                .as_deref()
                .and_then(Path::parent)
                .ok_or_else(|| io::Error::other("The shortcut profile is unavailable."))?;
            origin.require(profile)?;
        }
        Ok(())
    }

    fn select_input(&mut self) -> io::Result<()> {
        if let Some(entry) = self.selected_entry() {
            self.require_origin(entry.origin.as_ref())?;
            let origin = entry.origin.clone();
            set_text(self.dialog, COMMAND, &entry.command);
            self.draft_origin = origin;
        }
        Ok(())
    }

    fn run_input(&mut self, owner: HWND, editor: &Editor, current_file: &Path) -> io::Result<()> {
        let command = input(self.dialog, COMMAND, MAX_COMMAND_UNITS)?;
        self.require_origin(self.draft_origin.as_ref())?;
        launch(owner, &command, editor, current_file)?;
        if self.draft_origin.is_some() {
            unsafe { ShowWindow(self.dialog, SW_HIDE) };
            return Ok(());
        }
        self.history.retain(|item| item != &command);
        self.history.insert(0, command.clone());
        self.history.truncate(HISTORY_LIMIT);
        let combo = control(self.dialog, COMMAND);
        send(combo, CB_RESETCONTENT, 0, 0);
        for item in &self.history {
            add_combo_item(combo, item);
        }
        set_text(self.dialog, COMMAND, &command);
        unsafe { ShowWindow(self.dialog, SW_HIDE) };
        Ok(())
    }

    fn save_input(&mut self) -> io::Result<()> {
        let command = input(self.dialog, COMMAND, MAX_COMMAND_UNITS)?;
        split_command(&command)?;
        let Some(name) = prompt_name(self.dialog)? else {
            return Ok(());
        };
        self.require_origin(self.draft_origin.as_ref())?;
        let id = self.save_named(name, command, self.draft_origin.clone())?;
        self.update_saved(Some(id));
        set_text(self.dialog, FEEDBACK, "Saved command.");
        Ok(())
    }

    fn delete_input(&mut self) -> io::Result<()> {
        let Some(entry) = self.selected_entry().cloned() else {
            return Ok(());
        };
        self.update_library(|current| {
            let index = current
                .iter()
                .position(|candidate| candidate == &entry)
                .ok_or_else(|| io::Error::other("The saved command changed in another window."))?;
            let mut commands = current.to_vec();
            commands.remove(index);
            Ok(((), commands))
        })?;
        self.update_saved(None);
        set_text(self.dialog, FEEDBACK, "Removed saved command.");
        Ok(())
    }

    fn selected_entry(&self) -> Option<&NamedCommand> {
        let index = usize::try_from(send(control(self.dialog, SAVED), CB_GETCURSEL, 0, 0)).ok()?;
        self.commands.get(index)
    }

    fn update_saved(&self, selected: Option<u16>) {
        let combo = control(self.dialog, SAVED);
        send(combo, CB_RESETCONTENT, 0, 0);
        for (index, entry) in self.commands.iter().enumerate() {
            add_combo_item(combo, &entry.name);
            if Some(entry.id) == selected {
                send(combo, CB_SETCURSEL, index, 0);
            }
        }
        update_remove(self.dialog);
    }

    fn save_named(
        &mut self,
        name: String,
        command: String,
        origin: Option<LegacyOrigin>,
    ) -> io::Result<u16> {
        if !valid_name(&name) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Enter a valid command name.",
            ));
        }
        split_command(&command)?;
        self.update_library(move |current| {
            if current
                .iter()
                .any(|entry| entry.name.eq_ignore_ascii_case(&name))
            {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "A command with that name already exists.",
                ));
            }
            let id = (FIRST_NAMED..END_NAMED)
                .find(|id| !current.iter().any(|entry| entry.id == *id))
                .ok_or_else(|| io::Error::other("The saved command limit has been reached."))?;
            let mut commands = current.to_vec();
            commands.push(NamedCommand {
                id,
                name,
                command,
                folder: None,
                binding: None,
                origin,
            });
            Ok((id, commands))
        })
    }

    fn update_library<T>(
        &mut self,
        edit: impl FnOnce(&[NamedCommand]) -> io::Result<(T, Vec<NamedCommand>)>,
    ) -> io::Result<T> {
        // Separate from the atomically replaced JSON file. All writers hold
        // this handle while reading the latest version and replacing it.
        let _lock = self.storage.as_deref().map(lock_library).transpose()?;
        let latest = match &self.storage {
            Some(path) => load_library(path)?,
            None => self.commands.clone(),
        };
        let (result, commands) = match edit(&latest) {
            Ok(change) => change,
            Err(error) => {
                if latest != self.commands {
                    self.accelerators = command_accelerators(&latest)?;
                    self.commands = latest;
                    self.menu_changed = true;
                    if !self.dialog.is_null() {
                        self.update_saved(None);
                    }
                }
                return Err(error);
            }
        };
        self.store(commands)?;
        Ok(result)
    }

    fn store(&mut self, commands: Vec<NamedCommand>) -> io::Result<()> {
        let accelerators = command_accelerators(&commands)?;
        if let Some(path) = &self.storage {
            let data = serde_json::to_string_pretty(&Library {
                version: VERSION,
                commands: commands.clone(),
            })?;
            if data.len() as u64 > MAX_LIBRARY_BYTES {
                return Err(io::Error::other(
                    "The saved command library exceeds its size limit.",
                ));
            }
            if let Some(directory) = path.parent() {
                fs::create_dir_all(directory)?;
            }
            document::save(path, &data, Encoding::Utf8)?;
        }
        self.accelerators = accelerators;
        self.commands = commands;
        self.menu_changed = true;
        Ok(())
    }
}

fn command_accelerators(commands: &[NamedCommand]) -> io::Result<Option<Rc<NativeTable>>> {
    let bindings: Vec<_> = commands
        .iter()
        .filter_map(|entry| entry.binding.map(|binding| binding.accelerator(entry.id)))
        .collect();
    (!bindings.is_empty())
        .then(|| NativeTable::create(&bindings).map(Rc::new))
        .transpose()
}

fn lock_library(path: &Path) -> io::Result<fs::File> {
    let directory = path
        .parent()
        .expect("command library has a profile directory");
    fs::create_dir_all(directory)?;
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(directory.join(".run-commands.lock"))
        .map_err(|error| {
            if matches!(error.raw_os_error(), Some(32 | 33)) {
                io::Error::other("Another window is updating the saved commands.")
            } else {
                error
            }
        })
}

fn default_commands() -> Vec<NamedCommand> {
    // The original shortcuts.xml generated for a new profile.
    [
        ("Get PHP help", "https://www.php.net/$(CURRENT_WORD)", VK_F1),
        (
            "Wikipedia Search",
            "https://en.wikipedia.org/wiki/Special:Search?search=$(CURRENT_WORD)",
            VK_F3,
        ),
        (
            "Open selected file path in new instance",
            OPEN_SELECTED,
            VK_F6,
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (name, command, key))| {
        let id = FIRST_NAMED + index as u16;
        NamedCommand {
            id,
            name: name.to_owned(),
            command: command.to_owned(),
            folder: None,
            binding: Some(Binding::from_accel(&ACCEL {
                key,
                fVirt: FVIRTKEY | FALT,
                cmd: id,
            })),
            origin: None,
        }
    })
    .collect()
}

fn load_library(path: &Path) -> io::Result<Vec<NamedCommand>> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return import_legacy(
                path.parent()
                    .expect("command library has a profile directory"),
            )
            .map(|commands| commands.unwrap_or_else(default_commands));
        }
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(MAX_LIBRARY_BYTES + 1).read_to_end(&mut bytes)?;
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "Invalid saved command library.");
    if bytes.len() as u64 > MAX_LIBRARY_BYTES {
        return Err(invalid());
    }
    let mut library: Library = serde_json::from_slice(&bytes)?;
    if library.version != VERSION || library.commands.len() > usize::from(END_NAMED - FIRST_NAMED) {
        return Err(invalid());
    }
    for (index, entry) in library.commands.iter().enumerate() {
        if !(FIRST_NAMED..END_NAMED).contains(&entry.id)
            || !valid_name(&entry.name)
            || entry
                .folder
                .as_deref()
                .is_some_and(|folder| !valid_name(folder))
            || entry
                .binding
                .is_some_and(|binding| binding.validate().is_err())
            || split_command(&entry.command).is_err()
            || library.commands[..index].iter().any(|previous| {
                previous.id == entry.id || previous.name.eq_ignore_ascii_case(&entry.name)
            })
        {
            return Err(invalid());
        }
    }
    let profile = path
        .parent()
        .expect("command library has a profile directory");
    if let Ok(Some(imported)) = import_legacy(profile) {
        for entry in &mut library.commands {
            if let Some(source) = imported.iter().find(|candidate| {
                candidate.name.eq_ignore_ascii_case(&entry.name)
                    && candidate.command == entry.command
                    && match (&entry.origin, &candidate.origin) {
                        (Some(old), Some(current)) => old.same_source(current),
                        (None, Some(_)) => true,
                        _ => false,
                    }
            }) {
                entry.origin.clone_from(&source.origin);
            }
        }
    }
    Ok(library.commands)
}

fn import_legacy(profile: &Path) -> io::Result<Option<Vec<NamedCommand>>> {
    LegacySnapshot::open(profile)?
        .map(|snapshot| import_snapshot(&snapshot))
        .transpose()
}

fn import_snapshot(snapshot: &LegacySnapshot) -> io::Result<Vec<NamedCommand>> {
    snapshot.read(|root| {
        let mut commands: Vec<NamedCommand> = Vec::new();
        for item in root
            .children("UserDefinedCommands")
            .flat_map(|section| section.children("Command"))
        {
            let id = FIRST_NAMED + commands.len() as u16;
            if id == END_NAMED {
                break;
            }
            let Some(name) = item.attribute("name")?.filter(|name| valid_name(name)) else {
                continue;
            };
            if split_command(&item.text).is_err()
                || commands
                    .iter()
                    .any(|entry| entry.name.eq_ignore_ascii_case(&name))
            {
                continue;
            }
            let binding = Binding::from_xml(item)?.flatten();
            let folder = item
                .attribute("FolderName")?
                .filter(|folder| valid_name(folder));
            commands.push(NamedCommand {
                id,
                name,
                command: item.text.clone(),
                folder,
                binding,
                origin: Some(snapshot.origin.clone()),
            });
        }
        Ok(commands)
    })
}

fn review_legacy_shortcuts(owner: HWND) -> io::Result<()> {
    let profile = crate::identity::profile_dir()
        .ok_or_else(|| io::Error::other("The shortcut profile is unavailable."))?;
    let snapshot = LegacySnapshot::open(&profile)?.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "No shortcuts.xml was found in this profile.",
        )
    })?;
    let mut entries = crate::macros::legacy_review(&snapshot)?;
    entries.extend(
        import_snapshot(&snapshot)?
            .into_iter()
            .map(|entry| format!("Run: {} = {}", entry.name, entry.command)),
    );
    let mut review = format!(
        "{}\n\nReview the source file and the supported entries below. Approve these exact bytes? Restart notex if the source changed.\n",
        snapshot.description()
    );
    'entries: for entry in entries {
        review.push('\n');
        for character in entry.chars() {
            if review.len() > 6144 {
                review.push_str(
                    "\nAdditional content omitted. Inspect the complete source before approving.",
                );
                break 'entries;
            }
            if character.is_control()
                || matches!(character, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
            {
                review.extend(character.escape_default());
            } else {
                review.push(character);
            }
        }
    }
    if unsafe {
        crate::confirmation::message_box(
            owner,
            wide(&review).as_ptr(),
            w!("Validate shortcuts.xml"),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        )
    } == IDYES
    {
        snapshot.approve(&profile)?;
    }
    Ok(())
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name == name.trim()
        && name.encode_utf16().count() <= MAX_NAME_UNITS
        && !name.chars().any(char::is_control)
}

fn split_command(command: &str) -> io::Result<(Cow<'_, str>, &str)> {
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Enter a program or path. Put quotes around a path containing spaces.",
        )
    };
    if command.encode_utf16().count() > MAX_COMMAND_UNITS || command.contains(['\0', '\r', '\n']) {
        return Err(invalid());
    }
    let command = command.trim_matches([' ', '\t']);
    let mut quoted = false;
    let mut boundary = command.len();
    for (index, character) in command.char_indices() {
        match character {
            '"' => quoted = !quoted,
            ' ' | '\t' if !quoted => {
                boundary = index;
                break;
            }
            _ => {}
        }
    }
    if quoted {
        return Err(invalid());
    }
    let (program, arguments) = command.split_at(boundary);
    // Windows treats the executable token separately. Its quoting delimits
    // spaces, and backslashes stay literal, including one before a closing
    // quote. The target program receives the remaining argument tail verbatim.
    let program = if program.contains('"') {
        Cow::Owned(program.replace('"', ""))
    } else {
        Cow::Borrowed(program)
    };
    if program.is_empty() {
        return Err(invalid());
    }
    Ok((program, arguments.trim_start_matches([' ', '\t'])))
}

struct RunContext<'a> {
    editor: &'a Editor,
    current_file: &'a Path,
    executable: PathBuf,
}

impl RunContext<'_> {
    fn value(&self, name: &str) -> Option<OsString> {
        let file = self.current_file;
        let empty = || OsString::new();
        let owned = |value: Option<&OsStr>| value.map_or_else(empty, OsStr::to_os_string);
        Some(match name {
            "FULL_CURRENT_PATH" => file.as_os_str().to_owned(),
            "CURRENT_DIRECTORY" => owned(file.parent().map(Path::as_os_str)),
            "FILE_NAME" => owned(file.file_name()),
            "NAME_PART" => file_part(file, false),
            "EXT_PART" => file_part(file, true),
            "CURRENT_WORD" => self.editor.current_word(MAX_CONTEXT_BYTES).into(),
            "NOTEX_DIRECTORY" | "NPP_DIRECTORY" => {
                owned(self.executable.parent().map(Path::as_os_str))
            }
            "NOTEX_FULL_FILE_PATH" | "NPP_FULL_FILE_PATH" => self.executable.as_os_str().to_owned(),
            "CURRENT_LINE" => self
                .editor
                .caret_line_column()
                .0
                .saturating_sub(1)
                .to_string()
                .into(),
            "CURRENT_COLUMN" => self
                .editor
                .caret_line_column()
                .1
                .saturating_sub(1)
                .to_string()
                .into(),
            "CURRENT_LINESTR" => self
                .editor
                .current_line_text(MAX_CONTEXT_BYTES)
                .trim_end_matches(['\r', '\n'])
                .into(),
            _ => return None,
        })
    }
}

fn file_part(path: &Path, extension: bool) -> OsString {
    let Some(name) = path.file_name() else {
        return OsString::new();
    };
    let name: Vec<_> = name.encode_wide().chain([0]).collect();
    let end = name.len() - 1;
    let extension_pointer = unsafe { PathFindExtensionW(name.as_ptr()) };
    let offset = (extension_pointer as usize)
        .checked_sub(name.as_ptr() as usize)
        .map(|bytes| bytes / size_of::<u16>())
        .filter(|&index| index <= end)
        .unwrap_or(end);
    OsString::from_wide(if extension {
        &name[offset..end]
    } else {
        &name[..offset]
    })
}

pub(crate) fn expand_environment(input: &str) -> io::Result<Vec<u16>> {
    let source = wide(input);
    let mut capacity = unsafe { ExpandEnvironmentStringsW(source.as_ptr(), null_mut(), 0) };
    loop {
        if capacity == 0 {
            return Err(io::Error::last_os_error());
        }
        if capacity as usize > MAX_COMMAND_UNITS + 1 {
            return Err(io::Error::other("The expanded command is too long."));
        }
        let mut output = vec![0; capacity as usize];
        let written =
            unsafe { ExpandEnvironmentStringsW(source.as_ptr(), output.as_mut_ptr(), capacity) };
        if written == 0 {
            return Err(io::Error::last_os_error());
        }
        if written <= capacity {
            output.truncate(written as usize - 1);
            return Ok(output);
        }
        capacity = written;
    }
}

fn expand_variables(
    input: &[u16],
    resolve: impl Fn(&str) -> Option<OsString>,
) -> io::Result<Vec<u16>> {
    let mut output = Vec::with_capacity(input.len() + 1);
    let mut cursor = 0;
    while cursor < input.len() {
        if input[cursor..].starts_with(&[u16::from(b'$'), u16::from(b'(')]) {
            let Some(end) = input[cursor + 2..]
                .iter()
                .position(|&unit| unit == u16::from(b')'))
            else {
                output.extend_from_slice(&input[cursor..]);
                break;
            };
            let end = cursor + 2 + end;
            if let Ok(name) = String::from_utf16(&input[cursor + 2..end])
                && let Some(value) = resolve(&name)
            {
                output.extend(value.encode_wide());
            } else {
                output.extend_from_slice(&input[cursor..=end]);
            }
            cursor = end + 1;
        } else {
            output.push(input[cursor]);
            cursor += 1;
        }
        if output.len() > MAX_COMMAND_UNITS {
            return Err(io::Error::other("The expanded command is too long."));
        }
    }
    if output.len() > MAX_COMMAND_UNITS {
        return Err(io::Error::other("The expanded command is too long."));
    }
    if output.iter().any(|&unit| matches!(unit, 0 | 10 | 13)) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "The expanded command must be a single line.",
        ));
    }
    output.push(0);
    Ok(output)
}

fn selected_file(hwnd: HWND) -> io::Result<PathBuf> {
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Select one existing file path.",
        )
    };
    if send(hwnd, SCI_GETCODEPAGE, 0, 0) != 65001
        || send(hwnd, SCI_GETSELECTIONS, 0, 0) != 1
        || send(hwnd, SCI_SELECTIONISRECTANGLE, 0, 0) != 0
    {
        return Err(invalid());
    }
    let start = usize::try_from(send(hwnd, SCI_GETSELECTIONSTART, 0, 0)).map_err(|_| invalid())?;
    let end = usize::try_from(send(hwnd, SCI_GETSELECTIONEND, 0, 0)).map_err(|_| invalid())?;
    let length = end.saturating_sub(start);
    if !(1..=MAX_COMMAND_UNITS * 4).contains(&length) {
        return Err(invalid());
    }
    let pointer = send(hwnd, SCI_GETRANGEPOINTER, start, length as isize) as *const u8;
    if pointer.is_null() {
        return Err(invalid());
    }
    // The Scintilla range is consumed before sending it any other messages.
    let bytes = unsafe { std::slice::from_raw_parts(pointer, length) };
    let selected = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    let selected = selected
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or(selected);
    if selected.is_empty()
        || selected.chars().any(|ch| ch.is_control() || ch == '"')
        || selected.encode_utf16().count() > MAX_COMMAND_UNITS
    {
        return Err(invalid());
    }
    let selected = Path::new(selected);
    if selected.components().any(|component| match component {
        Component::Prefix(prefix) => {
            matches!(prefix.kind(), Prefix::DeviceNS(_) | Prefix::Verbatim(_))
        }
        Component::Normal(name) => {
            name.to_string_lossy().ends_with([' ', '.'])
                || name.encode_wide().any(|unit| matches!(unit, 42 | 58 | 63))
        }
        _ => false,
    }) {
        return Err(invalid());
    }
    let path = std::path::absolute(selected)?;
    if !fs::metadata(&path)?.is_file() {
        return Err(invalid());
    }
    Ok(path)
}

fn selected_file_command(
    executable: &Path,
    file: &Path,
    profile: Option<PathBuf>,
) -> io::Result<Command> {
    let mut child = Command::new(executable);
    child.args(["--no-session", "--multi-instance"]);
    if let Some(profile) = profile {
        child.arg("--profile").arg(std::path::absolute(profile)?);
    }
    child.arg("--").arg(file);
    Ok(child)
}

fn launch(owner: HWND, command: &str, editor: &Editor, current_file: &Path) -> io::Result<()> {
    if command.trim_matches([' ', '\t']) == OPEN_SELECTED {
        let file = selected_file(editor.hwnd())?;
        selected_file_command(
            &std::env::current_exe()?,
            &file,
            crate::identity::profile_dir(),
        )?
        .spawn()?;
        return Ok(());
    }
    let (program, arguments) = split_command(command)?;
    let context = RunContext {
        editor,
        current_file,
        executable: std::env::current_exe()?,
    };
    let expand = |part| expand_variables(&expand_environment(part)?, |name| context.value(name));
    let program = expand(&program)?;
    let arguments = expand(arguments)?;
    if program.len() + arguments.len() > MAX_COMMAND_UNITS + 1 {
        return Err(io::Error::other("The expanded command is too long."));
    }
    if program.len() == 1 || program.contains(&u16::from(b'"')) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "The expanded program path is empty or contains quotes.",
        ));
    }
    // Pass the program and raw Windows argument tail separately. Launch only
    // from Run or a named command, with the standard Shell open verb.
    let result = unsafe {
        ShellExecuteW(
            owner,
            w!("open"),
            program.as_ptr(),
            if arguments.len() == 1 {
                null()
            } else {
                arguments.as_ptr()
            },
            null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if result > 32 {
        Ok(())
    } else {
        let reason = match result {
            2 => "The program or file was not found.",
            3 => "The program path was not found.",
            5 => "Access to the program was denied.",
            26 => "The program is currently in use.",
            27 | 31 => "Windows has no usable association for this target.",
            32 => "A library needed to launch the program was not found.",
            _ => "Windows could not open the program.",
        };
        Err(io::Error::other(format!("{reason} Shell error {result}.")))
    }
}

fn control(dialog: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(dialog, id) }
}

fn send(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn set_text(dialog: HWND, id: i32, text: &str) {
    let text = wide(text);
    unsafe { SetDlgItemTextW(dialog, id, text.as_ptr()) };
}

fn input(dialog: HWND, id: i32, limit: usize) -> io::Result<String> {
    let mut text = vec![0; limit + 2];
    let copied =
        unsafe { GetDlgItemTextW(dialog, id, text.as_mut_ptr(), text.len() as i32) } as usize;
    if copied > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "The text is too long.",
        ));
    }
    String::from_utf16(&text[..copied]).map_err(io::Error::other)
}

fn add_combo_item(combo: HWND, value: &str) {
    let text = wide(value);
    send(combo, CB_ADDSTRING, 0, text.as_ptr() as isize);
}

fn update_remove(dialog: HWND) {
    let selected = send(control(dialog, SAVED), CB_GETCURSEL, 0, 0) >= 0;
    unsafe { EnableWindow(control(dialog, REMOVE), i32::from(selected)) };
}

#[repr(C, align(4))]
struct DialogTemplate {
    header: DLGTEMPLATE,
    menu: u16,
    class: u16,
    title: u16,
}

impl DialogTemplate {
    fn new(width: i16, height: i16, modal: bool) -> Self {
        let modal_style = if modal { DS_MODALFRAME as u32 } else { 0 };
        Self {
            header: DLGTEMPLATE {
                style: WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_CENTER as u32 | modal_style,
                cx: width,
                cy: height,
                ..Default::default()
            },
            menu: 0,
            class: 0,
            title: 0,
        }
    }
}

type DialogControl = (i32, *const u16, *const u16, u32, [i32; 4]);

fn add_controls(dialog: HWND, instance: HINSTANCE, controls: &[DialogControl]) -> io::Result<()> {
    let font = unsafe { GetStockObject(DEFAULT_GUI_FONT) };
    for &(id, class, title, style, [x, y, width, height]) in controls {
        let mut rectangle = RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };
        if unsafe { MapDialogRect(dialog, &mut rectangle) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let child = unsafe {
            CreateWindowExW(
                0,
                class,
                title,
                WS_CHILD | WS_VISIBLE | style,
                rectangle.left,
                rectangle.top,
                rectangle.right - rectangle.left,
                rectangle.bottom - rectangle.top,
                dialog,
                id as HMENU,
                instance,
                null(),
            )
        };
        if child.is_null() {
            return Err(io::Error::last_os_error());
        }
        send(child, WM_SETFONT, font as usize, 0);
    }
    Ok(())
}

fn create_run_dialog(owner: HWND) -> io::Result<HWND> {
    let instance = unsafe { GetWindowLongPtrW(owner, GWLP_HINSTANCE) } as HINSTANCE;
    let template = DialogTemplate::new(402, 128, false);
    let dialog =
        unsafe { CreateDialogIndirectParamW(instance, &template.header, owner, Some(run_proc), 0) };
    if dialog.is_null() {
        return Err(io::Error::last_os_error());
    }
    let button = w!("BUTTON");
    let combo = w!("COMBOBOX");
    let push = WS_TABSTOP | BS_PUSHBUTTON as u32;
    let controls = [
        (
            0,
            button,
            w!("The &Program to Run"),
            BS_GROUPBOX as u32,
            [7, 6, 388, 48],
        ),
        (
            COMMAND,
            combo,
            w!(""),
            WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWN as u32 | CBS_AUTOHSCROLL as u32,
            [14, 26, 338, 120],
        ),
        (BROWSE, button, w!("..."), push, [356, 25, 16, 14]),
        (VARIABLES_BUTTON, button, w!("&+"), push, [372, 25, 16, 14]),
        (
            IDOK,
            button,
            w!("&Run"),
            WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
            [124, 60, 50, 14],
        ),
        (SAVE, button, w!("&Save..."), push, [177, 60, 50, 14]),
        (IDCANCEL, button, w!("&Cancel"), push, [230, 60, 50, 14]),
        (0, w!("STATIC"), w!("Saved commands:"), 0, [14, 86, 70, 12]),
        (
            SAVED,
            combo,
            w!(""),
            WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
            [86, 83, 236, 120],
        ),
        (REMOVE, button, w!("Re&move"), push, [328, 83, 60, 14]),
        (FEEDBACK, w!("STATIC"), w!(""), 0, [14, 105, 374, 20]),
    ];
    if let Err(error) = add_controls(dialog, instance, &controls) {
        unsafe { DestroyWindow(dialog) };
        return Err(error);
    }
    unsafe { SetWindowTextW(dialog, w!("Run...")) };
    send(dialog, DM_SETDEFID, IDOK as usize, 0);
    send(control(dialog, COMMAND), CB_LIMITTEXT, MAX_COMMAND_UNITS, 0);
    update_remove(dialog);
    crate::dark_mode::style_dialog(dialog);
    Ok(dialog)
}

unsafe extern "system" fn run_proc(dialog: HWND, message: u32, wparam: usize, _: isize) -> isize {
    let id = i32::from(wparam as u16);
    if message == WM_CLOSE || message == WM_COMMAND && id == IDCANCEL {
        unsafe { ShowWindow(dialog, SW_HIDE) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    let notification = (wparam >> 16) as u32;
    let action = match id {
        IDOK => RUN_NOW,
        SAVE => SAVE_COMMAND,
        REMOVE => DELETE_COMMAND,
        SAVED if notification == CBN_SELCHANGE => {
            update_remove(dialog);
            SELECT_COMMAND
        }
        COMMAND if notification == CBN_SELCHANGE => RESET_DRAFT_ORIGIN,
        BROWSE => match browse_program(dialog) {
            Ok(true) => RESET_DRAFT_ORIGIN,
            Ok(false) => return 1,
            Err(error) => {
                set_text(dialog, FEEDBACK, &error.to_string());
                return 1;
            }
        },
        VARIABLES_BUTTON => {
            if let Err(error) = show_variables(dialog) {
                set_text(dialog, FEEDBACK, &error.to_string());
            }
            return 1;
        }
        _ => return 0,
    };
    unsafe {
        PostMessageW(
            GetWindow(dialog, GW_OWNER),
            WM_COMMAND,
            usize::from(action),
            0,
        )
    };
    1
}

fn browse_program(dialog: HWND) -> io::Result<bool> {
    let mut path = vec![0; MAX_COMMAND_UNITS + 1];
    let mut settings = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: dialog,
        lpstrFilter: w!(
            "Programs (*.exe;*.com;*.cmd;*.bat)\0*.exe;*.com;*.cmd;*.bat\0All files (*.*)\0*.*\0"
        ),
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as u32,
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut settings) } == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 {
            Ok(false)
        } else {
            Err(io::Error::other(format!(
                "Could not browse for a program. Error {error}."
            )))
        };
    }
    let end = path
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(path.len());
    if end + 2 > MAX_COMMAND_UNITS {
        return Err(io::Error::other("The selected program path is too long."));
    }
    let mut quoted = Vec::with_capacity(end + 3);
    quoted.push(u16::from(b'"'));
    quoted.extend_from_slice(&path[..end]);
    quoted.extend([u16::from(b'"'), 0]);
    unsafe {
        if SetDlgItemTextW(dialog, COMMAND, quoted.as_ptr()) == 0 {
            return Err(io::Error::last_os_error());
        }
        SetFocus(control(dialog, COMMAND));
    }
    Ok(true)
}

fn show_variables(dialog: HWND) -> io::Result<()> {
    let menu = crate::dark_mode::create_popup_menu();
    if menu.is_null() {
        return Err(io::Error::last_os_error());
    }
    let result = show_variable_menu(dialog, menu);
    unsafe { DestroyMenu(menu) };
    result
}

fn show_variable_menu(dialog: HWND, menu: HMENU) -> io::Result<()> {
    for (index, (name, description)) in VARIABLES.iter().enumerate() {
        let text = wide(&format!("{name}\t{description}"));
        if unsafe {
            AppendMenuW(
                menu,
                MF_STRING,
                FIRST_VARIABLE as usize + index,
                text.as_ptr(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    let mut rectangle = RECT::default();
    if unsafe { GetWindowRect(control(dialog, VARIABLES_BUTTON), &mut rectangle) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let selected = unsafe {
        TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            rectangle.left,
            rectangle.bottom,
            0,
            dialog,
            null(),
        )
    };
    let Some(index) = selected
        .checked_sub(FIRST_VARIABLE)
        .and_then(|index| usize::try_from(index).ok())
    else {
        return Ok(());
    };
    if let Some((name, _)) = VARIABLES.get(index) {
        let command = input(dialog, COMMAND, MAX_COMMAND_UNITS)?;
        let command = format!("{command}$({name})");
        if command.encode_utf16().count() > MAX_COMMAND_UNITS {
            return Err(io::Error::other("The command is too long."));
        }
        set_text(dialog, COMMAND, &command);
        unsafe { SetFocus(control(dialog, COMMAND)) };
    }
    Ok(())
}

#[derive(Default)]
struct NameDialog {
    value: RefCell<Option<String>>,
    error: RefCell<Option<io::Error>>,
}

fn prompt_name(owner: HWND) -> io::Result<Option<String>> {
    let instance = unsafe { GetWindowLongPtrW(owner, GWLP_HINSTANCE) } as HINSTANCE;
    let template = DialogTemplate::new(230, 72, true);
    let state = NameDialog::default();
    let result = unsafe {
        DialogBoxIndirectParamW(
            instance,
            &template.header,
            owner,
            Some(name_proc),
            &raw const state as isize,
        )
    };
    if let Some(error) = state.error.into_inner() {
        return Err(error);
    }
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(state.value.into_inner())
}

unsafe extern "system" fn name_proc(
    dialog: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(dialog, GWLP_USERDATA, lparam as _) };
        let state = unsafe { &*(lparam as *const NameDialog) };
        let instance = unsafe { GetWindowLongPtrW(dialog, GWLP_HINSTANCE) } as HINSTANCE;
        let controls = [
            (0, w!("STATIC"), w!("&Name:"), 0, [7, 10, 40, 10]),
            (
                NAME_FIELD,
                w!("EDIT"),
                w!(""),
                WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
                [48, 7, 175, 14],
            ),
            (NAME_FEEDBACK, w!("STATIC"), w!(""), 0, [7, 28, 216, 15]),
            (
                IDOK,
                w!("BUTTON"),
                w!("Save"),
                WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
                [115, 49, 50, 14],
            ),
            (
                IDCANCEL,
                w!("BUTTON"),
                w!("Cancel"),
                WS_TABSTOP,
                [173, 49, 50, 14],
            ),
        ];
        if let Err(error) = add_controls(dialog, instance, &controls) {
            state.error.replace(Some(error));
            unsafe { EndDialog(dialog, -2) };
            return 1;
        }
        unsafe { SetWindowTextW(dialog, w!("Save Run Command")) };
        crate::dark_mode::style_dialog(dialog);
        send(dialog, DM_SETDEFID, IDOK as usize, 0);
        send(
            control(dialog, NAME_FIELD),
            EM_SETLIMITTEXT,
            MAX_NAME_UNITS,
            0,
        );
        unsafe { SetFocus(control(dialog, NAME_FIELD)) };
        return 0;
    }
    let id = i32::from(wparam as u16);
    if message == WM_CLOSE || message == WM_COMMAND && id == IDCANCEL {
        unsafe { EndDialog(dialog, IDCANCEL as isize) };
        return 1;
    }
    if message == WM_COMMAND && id == IDOK {
        let state = unsafe { GetWindowLongPtrW(dialog, GWLP_USERDATA) } as *const NameDialog;
        let Some(state) = (unsafe { state.as_ref() }) else {
            return 0;
        };
        let name = input(dialog, NAME_FIELD, MAX_NAME_UNITS).unwrap_or_default();
        let name = name.trim();
        if valid_name(name) {
            state.value.replace(Some(name.to_owned()));
            unsafe { EndDialog(dialog, IDOK as isize) };
        } else {
            set_text(dialog, NAME_FEEDBACK, "Enter a name for the command.");
        }
        return 1;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unicode_search::tests::{set_text as set_editor_text, with_native_window};

    struct Profile(PathBuf);

    impl Profile {
        fn create(test: &str) -> io::Result<Self> {
            let path =
                std::env::temp_dir().join(format!("notex-run-{test}-{}", std::process::id()));
            fs::create_dir(&path)?;
            Ok(Self(path))
        }

        fn library(&self) -> PathBuf {
            self.0.join("run-commands.json")
        }

        fn legacy(&self) -> PathBuf {
            self.0.join("shortcuts.xml")
        }
    }

    impl Drop for Profile {
        fn drop(&mut self) {
            for name in [
                "run-commands.json",
                "shortcuts.xml",
                "--profile 한글 & file.txt",
                "argv.bin",
            ] {
                let _ = fs::remove_file(self.0.join(name));
            }
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn fresh_profile_keeps_the_three_original_bindings_and_templates() -> io::Result<()> {
        let profile = Profile::create("defaults")?;
        let entries = load_library(&profile.library())?;
        let expected = [
            (
                "Get PHP help",
                "https://www.php.net/$(CURRENT_WORD)",
                "Alt+F1",
            ),
            (
                "Wikipedia Search",
                "https://en.wikipedia.org/wiki/Special:Search?search=$(CURRENT_WORD)",
                "Alt+F3",
            ),
            (
                "Open selected file path in new instance",
                OPEN_SELECTED,
                "Alt+F6",
            ),
        ];
        assert_eq!(entries.len(), expected.len());
        for (index, (entry, (name, command, shortcut))) in entries.iter().zip(expected).enumerate()
        {
            assert_eq!(entry.id, FIRST_NAMED + index as u16);
            assert_eq!(entry.name, name);
            assert_eq!(entry.command, command);
            assert_eq!(entry.binding.unwrap().label(), shortcut);
            assert!(entry.folder.is_none());
        }
        assert!(command_accelerators(&entries)?.is_some());
        assert!(!profile.library().exists());
        assert!(!profile.legacy().exists());
        Ok(())
    }

    #[test]
    fn persisted_and_legacy_choices_take_precedence_even_when_empty() -> io::Result<()> {
        let profile = Profile::create("precedence")?;
        fs::write(
            profile.legacy(),
            "<NotepadPlus><UserDefinedCommands/></NotepadPlus>",
        )?;
        assert!(load_library(&profile.library())?.is_empty());
        fs::write(
            profile.legacy(),
            r#"<NotepadPlus><UserDefinedCommands><Command name="User fixture" Key="0">fixture.exe "user words"</Command></UserDefinedCommands></NotepadPlus>"#,
        )?;
        let entries = load_library(&profile.library())?;
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "User fixture");
        assert_eq!(entries[0].command, "fixture.exe \"user words\"");
        fs::write(profile.library(), r#"{"version":1,"commands":[]}"#)?;
        assert!(load_library(&profile.library())?.is_empty());
        let entries = default_commands();
        fs::write(
            profile.library(),
            serde_json::to_vec(&Library {
                version: VERSION,
                commands: entries.clone(),
            })?,
        )?;
        assert!(load_library(&profile.library())? == entries);
        Ok(())
    }

    #[test]
    fn selected_path_is_a_single_literal_argument_and_never_creates_a_file() -> io::Result<()> {
        let profile = Profile::create("selection")?;
        let file = profile.0.join("--profile 한글 & file.txt");
        fs::write(&file, b"untouched")?;
        let selected = format!("\"{}\"", file.display());
        with_native_window(|editor| {
            set_editor_text(editor, selected.as_bytes());
            send(editor, 2160, 0, selected.len() as isize); // SCI_SETSEL
            assert_eq!(selected_file(editor).unwrap(), file);

            send(editor, 2160, 0, 0);
            assert!(selected_file(editor).is_err());
            let invalid = format!("{}\n--profile", file.display());
            set_editor_text(editor, invalid.as_bytes());
            send(editor, 2160, 0, invalid.len() as isize);
            assert!(selected_file(editor).is_err());

            let invalid = format!("{}\0extra", file.display());
            set_editor_text(editor, invalid.as_bytes());
            send(editor, 2160, 0, invalid.len() as isize);
            assert!(selected_file(editor).is_err());

            let missing = profile.0.join("missing.txt");
            let text = missing.to_str().unwrap();
            set_editor_text(editor, text.as_bytes());
            send(editor, 2160, 0, text.len() as isize);
            assert!(selected_file(editor).is_err());
            assert!(!missing.exists());
        });

        let executable = std::env::var_os("NOTEX_RUN_ARGV_RECORDER");
        let program = executable
            .as_deref()
            .map_or_else(|| Path::new("notex.exe"), Path::new);
        let mut command = selected_file_command(program, &file, Some(profile.0.clone()))?;
        let expected = [
            OsStr::new("--no-session"),
            OsStr::new("--multi-instance"),
            OsStr::new("--profile"),
            profile.0.as_os_str(),
            OsStr::new("--"),
            file.as_os_str(),
        ];
        assert_eq!(command.get_args().collect::<Vec<_>>(), expected);

        if executable.is_some() {
            let output = profile.0.join("argv.bin");
            assert!(
                command
                    .env("NOTEX_RUN_ARGV_OUTPUT", &output)
                    .status()?
                    .success()
            );
            let bytes = fs::read(output)?;
            let mut bytes = bytes.as_slice();
            let take_u32 = |bytes: &mut &[u8]| -> io::Result<u32> {
                let mut value = [0; 4];
                bytes.read_exact(&mut value)?;
                Ok(u32::from_le_bytes(value))
            };
            assert_eq!(take_u32(&mut bytes)? as usize, expected.len());
            for argument in expected {
                let length = take_u32(&mut bytes)? as usize;
                let (encoded, rest) = bytes.split_at(length * 2);
                let actual: Vec<_> = encoded
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .copied()
                    .map(u16::from_le_bytes)
                    .collect();
                assert!(argument.encode_wide().eq(actual));
                bytes = rest;
            }
            assert!(bytes.is_empty());
        }
        assert_eq!(fs::read(file)?, b"untouched");
        Ok(())
    }
}
