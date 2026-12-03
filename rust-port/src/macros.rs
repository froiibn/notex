#![allow(
    clippy::missing_const_for_thread_local,
    reason = "Clippy 1.98 on Windows GNU also reports the already const initializers below"
)]

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use quick_xml::events::{BytesEnd, BytesStart, Event};
use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::Controls::NMHDR;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::document::{self, Encoding};
use crate::prompt::{Input, InputValue, MAX_NAME_UNITS, prompt};
use crate::search::{MacroCommand, MacroFileOptions, MacroOptions, MacroSearch};
use crate::shortcut_mapper::{Binding, NativeTable};
use crate::shortcuts_xml::{self, Element, LegacyOrigin, LegacySnapshot};

pub const START_RECORDING: u16 = 900;
pub const STOP_RECORDING: u16 = 901;
pub const PLAY: u16 = 902;
pub const PLAY_MULTIPLE: u16 = 903;
pub const SAVE_NAMED: u16 = 904;
pub const PLAY_NAMED: u16 = 905;
pub const EDIT_SHORTCUT: u16 = 907;
const FIRST_NAMED: u16 = 20000;
const LAST_NAMED: u16 = FIRST_NAMED + (MAX_NAMED as u16 * 2) - 1;
pub const TAB_FIRST: u16 = 44086;
pub const TAB_LAST: u16 = 44094;
pub const TAB_NEXT: u16 = 44095;
pub const TAB_PREVIOUS: u16 = 44096;
pub const SCN_MACRORECORD: u32 = 2009;
pub const NPPM_GETCURRENTMACROSTATUS: u32 = WM_USER + 1106;

const SCI_ADDTEXT: u32 = 2001;
const SCI_INSERTTEXT: u32 = 2003;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_SELECTALL: u32 = 2013;
const SCI_BEGINUNDOACTION: u32 = 2078;
const SCI_ENDUNDOACTION: u32 = 2079;
const SCI_GETLINECOUNT: u32 = 2154;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_REPLACESEL: u32 = 2170;
const SCI_APPENDTEXT: u32 = 2282;
const SCI_NEWLINE: u32 = 2329;
const SCI_GETDOCPOINTER: u32 = 2357;
const SCI_SETDOCPOINTER: u32 = 2358;
const SCI_ADDREFDOCUMENT: u32 = 2376;
const SCI_RELEASEDOCUMENT: u32 = 2377;
const SCI_SEARCHNEXT: u32 = 2367;
const SCI_SEARCHPREV: u32 = 2368;
const SCI_STARTRECORD: u32 = 3001;
const SCI_STOPRECORD: u32 = 3002;
const MENU_ACTION: u32 = 0;
const SEARCH_ACTION: u32 = u32::MAX;
const MENU_SAVE: u16 = 41006;
const MENU_SELECT_ALL: u16 = 42007;

const MAX_STEPS: usize = 20_000;
const MAX_STEP_BYTES: usize = 1024 * 1024;
const MAX_RECORD_BYTES: usize = 4 * 1024 * 1024;
const MAX_LIBRARY_BYTES: u64 = 16 * 1024 * 1024;
const MAX_NAMED: usize = 64;
const MAX_REPEATS: usize = 1000;
const MAX_PLAY_STEPS: usize = 100_000;
const VERSION: u32 = 1;

thread_local! {
    static STATE: RefCell<Recorder> = const { RefCell::new(Recorder {
        editors: Vec::new(),
        recording: false,
        recording_saved: false,
        playing: false,
        over_limit: false,
        size: 0,
        previous_cr: None,
        steps: Vec::new(),
        library: Vec::new(),
        imported: Vec::new(),
        imported_origin: None,
        storage: None,
        editor_bindings: Vec::new(),
        occupied_bindings: Vec::new(),
        shortcuts: MacroShortcuts { table: None, active: Vec::new() },
    }) };
    static SUPPRESS: Cell<bool> = const { Cell::new(false) };
}

struct Recorder {
    editors: Vec<HWND>,
    recording: bool,
    recording_saved: bool,
    playing: bool,
    over_limit: bool,
    size: usize,
    previous_cr: Option<HWND>,
    steps: Vec<Step>,
    library: Vec<NamedMacro>,
    imported: Vec<NamedMacro>,
    imported_origin: Option<LegacyOrigin>,
    storage: Option<PathBuf>,
    editor_bindings: Vec<Binding>,
    occupied_bindings: Vec<Binding>,
    shortcuts: MacroShortcuts,
}

#[derive(Clone, Serialize, Deserialize)]
struct Step {
    message: u32,
    wparam: usize,
    bytes: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    search: Option<MacroSearch>,
}

#[derive(Clone, Serialize, Deserialize)]
struct NamedMacro {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    binding: Option<Binding>,
    steps: Vec<Step>,
}

#[derive(Serialize, Deserialize)]
struct Library {
    version: u32,
    macros: Vec<NamedMacro>,
}

#[derive(Clone, Copy)]
enum Argument {
    Scalar,
    LengthDelimited,
    Terminated,
}

fn argument(message: u32) -> Option<Argument> {
    Some(match message {
        SCI_ADDTEXT | SCI_APPENDTEXT => Argument::LengthDelimited,
        SCI_INSERTTEXT | SCI_REPLACESEL | SCI_SEARCHNEXT | SCI_SEARCHPREV => Argument::Terminated,
        // Only scalar commands from the vendored Editor::NotifyMacroRecord.
        // The dense ranges cover movement, selection and basic line editing.
        2004
        | 2013
        | 2024
        | 2025
        | 2177..=2180
        | 2300..=2332
        | 2335..=2349
        | 2354
        | 2366
        | 2390..=2393
        | 2395
        | 2396
        | 2404
        | 2413..=2416
        | 2422
        | 2426..=2442
        | 2450..=2455
        | 2469
        | 2518
        | 2519
        | 2619..=2621
        | 2628
        | 2629
        | 2652
        | 2653
        | 2810
        | 2813
        | 2814 => Argument::Scalar,
        _ => return None,
    })
}

fn menu_action(value: usize) -> Option<u16> {
    let id = u16::try_from(value).ok()?;
    // Original IDs handled as local edits, plus explicit current-file Save.
    matches!(
        id,
        MENU_SAVE
            | MENU_SELECT_ALL
            | 42006
            | 42008..=42017
            | 42024
            | 42042..=42046
            | 42053..=42072
            | 42077..=42081
            | 42083
            | 42100
            | 42101
            | 42104
            | 42105
            | TAB_FIRST..=TAB_PREVIOUS
    )
    .then_some(id)
    .or_else(|| is_local_menu(id).then_some(id))
}

// Menu operations which need the current App context instead of a fixed
// Scintilla message. External actions here have fixed application targets.
pub fn is_local_menu(id: u16) -> bool {
    matches!(
        id,
        10001..=10006
            | 41001 | 41003..=41005 | 41007 | 41009 | 41014 | 41018 | 41024 | 41026 | 42001..=42005
            | 42020 | 42022 | 42023 | 42026..=42031 | 42033 | 42035 | 42036
            | 42084..=42089 | 42092..=42099 | 42102 | 42103 | 42106
            | 43002 | 43005..=43010 | 43014 | 43015 | 43018..=43044
            | 43048..=43051 | 43053 | 43055..=43066
            | 44010 | 44022 | 44029..=44032 | 44034..=44036
            | 44051..=44058 | 44061..=44068 | 44098 | 44099 | 44100..=44103
            | 45001..=45003 | 50003 | 50004
    )
}

// The prefix of Scintilla's SCNotification through lParam. Sci_Position is
// pointer-sized in the vendored Scintilla headers.
#[repr(C)]
struct MacroNotification {
    header: NMHDR,
    position: isize,
    ch: i32,
    modifiers: i32,
    modification_type: i32,
    text: *const i8,
    length: isize,
    lines_added: isize,
    message: i32,
    wparam: usize,
    lparam: isize,
}

pub fn configure(editors: &[HWND]) -> io::Result<()> {
    STATE.with_borrow_mut(|state| {
        state.editors = editors
            .iter()
            .copied()
            .filter(|hwnd| !hwnd.is_null())
            .collect();
    });
    if let Some(profile) = crate::identity::profile_dir() {
        let storage = profile.join("macros.json");
        let library = load_library(&storage)?;
        STATE.with_borrow_mut(|state| {
            state.library = library;
            state.imported.clear();
            state.imported_origin = None;
            state.storage = Some(storage);
        });
        let Some(snapshot) = LegacySnapshot::open(&profile)? else {
            return Ok(());
        };
        let imported = snapshot.read(parse_legacy)?;
        STATE.with_borrow_mut(|state| {
            state.imported = imported
                .into_iter()
                .filter(|entry| {
                    !state
                        .library
                        .iter()
                        .any(|saved| saved.name.eq_ignore_ascii_case(&entry.name))
                })
                .collect();
            state.imported_origin = Some(snapshot.origin);
        });
    }
    Ok(())
}

pub fn status() -> isize {
    STATE.with_borrow(|state| {
        if state.playing {
            3
        } else if state.recording {
            1
        } else if !state.steps.is_empty() {
            2
        } else {
            0
        }
    })
}

pub fn without_recording<T>(operation: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SUPPRESS.set(self.0);
        }
    }
    let _restore = Restore(SUPPRESS.replace(true));
    operation()
}

/// # Safety
///
/// lparam must be a live native SCN_MACRORECORD from an editor on this thread,
/// including a valid text pointer for messages that have a string parameter.
pub unsafe fn record(lparam: LPARAM) {
    if SUPPRESS.get() {
        return;
    }
    let ptr = lparam as *const MacroNotification;
    if ptr.is_null() || !ptr.is_aligned() {
        return;
    }
    let event = unsafe { &*ptr };
    STATE.with_borrow_mut(|state| {
        let source = event.header.hwndFrom;
        if !state.recording
            || state.over_limit
            || event.header.code != SCN_MACRORECORD
            || !state.editors.contains(&source)
        {
            return;
        }
        let mut message = event.message as u32;
        let Some(kind) = argument(message) else {
            return;
        };
        let mut bytes = match kind {
            Argument::Scalar => None,
            Argument::LengthDelimited
                if event.lparam != 0 && (1..=MAX_STEP_BYTES).contains(&event.wparam) =>
            {
                Some(unsafe { std::slice::from_raw_parts(event.lparam as *const u8, event.wparam) })
            }
            Argument::Terminated if event.lparam != 0 => {
                let ptr = event.lparam as *const u8;
                let Some(end) =
                    (0..MAX_STEP_BYTES).find(|&offset| unsafe { ptr.add(offset).read() == 0 })
                else {
                    state.over_limit = true;
                    return;
                };
                Some(unsafe { std::slice::from_raw_parts(ptr, end + 1) })
            }
            _ => {
                state.over_limit |=
                    event.wparam > MAX_STEP_BYTES && matches!(kind, Argument::LengthDelimited);
                return;
            }
        };
        let previous_cr = state.previous_cr.take();
        if message == SCI_REPLACESEL {
            match bytes {
                Some(b"\n\0") if previous_cr == Some(source) => return,
                Some(b"\r\0" | b"\n\0" | b"\r\n\0") => {
                    if bytes == Some(b"\r\0") {
                        state.previous_cr = Some(source);
                    }
                    message = SCI_NEWLINE;
                    bytes = None;
                }
                _ => {}
            }
        }
        let len = bytes.map_or(0, <[u8]>::len);
        if state.steps.len() >= MAX_STEPS
            || len > MAX_STEP_BYTES
            || state.size + len > MAX_RECORD_BYTES
        {
            state.over_limit = true;
            return;
        }
        state.size += len;
        state.steps.push(Step {
            message,
            wparam: event.wparam,
            bytes: bytes.map(<[u8]>::to_vec),
            search: None,
        });
    });
}

pub fn record_menu(original_id: u16) -> bool {
    if SUPPRESS.get() || menu_action(original_id.into()).is_none() {
        return false;
    }
    STATE.with_borrow_mut(|state| {
        if !state.recording {
            return false;
        }
        state.previous_cr = None;
        if state.steps.len() >= MAX_STEPS {
            state.over_limit = true;
        }
        if !state.over_limit {
            state.steps.push(Step {
                message: MENU_ACTION,
                wparam: original_id.into(),
                bytes: None,
                search: None,
            });
        }
        true
    })
}

pub fn record_search(search: MacroSearch) {
    if SUPPRESS.get() {
        return;
    }
    STATE.with_borrow_mut(|state| {
        if !state.recording || state.over_limit {
            return;
        }
        let len = search_bytes(&search);
        if state.steps.len() >= MAX_STEPS
            || len > MAX_STEP_BYTES
            || state.size + len > MAX_RECORD_BYTES
        {
            state.over_limit = true;
            return;
        }
        state.previous_cr = None;
        state.size += len;
        state.steps.push(search_step(search));
    });
}

pub enum ApplicationStep<'a> {
    Save,
    NavigateTab(u16),
    Menu(u16, &'a mut HWND),
    Search(&'a MacroSearch, &'a mut UndoGroups),
}

pub fn command(
    id: u16,
    owner: HWND,
    (active_editor, undo_worker): (HWND, HWND),
    last_edge: Option<usize>,
    mut apply: impl FnMut(ApplicationStep<'_>) -> io::Result<bool>,
) -> io::Result<bool> {
    match id {
        START_RECORDING => start(),
        STOP_RECORDING => stop()?,
        PLAY => play(
            active_editor,
            undo_worker,
            &recorded()?,
            Repetitions::Count(1),
            last_edge,
            &mut apply,
        )?,
        PLAY_MULTIPLE => {
            let Some(selected) = choose_macro(owner, true)? else {
                return Ok(true);
            };
            if let Some(InputValue::Text(value)) = prompt(
                owner,
                "Run Macro Multiple Times",
                "Repetitions (0 = run until end of file):",
                Input::Text {
                    initial: "2",
                    numeric: true,
                },
            )? {
                let count = value
                    .parse()
                    .ok()
                    .filter(|&count| count <= MAX_REPEATS)
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::InvalidInput,
                            "Enter 0 to run until end of file, or a count from 1 to 1000",
                        )
                    })?;
                let repetitions = if count == 0 {
                    Repetitions::UntilEnd
                } else {
                    Repetitions::Count(count)
                };
                selected.require_approval()?;
                play(
                    active_editor,
                    undo_worker,
                    &selected.steps,
                    repetitions,
                    last_edge,
                    &mut apply,
                )?;
            }
        }
        SAVE_NAMED => {
            let steps = recorded()?;
            if let Some(InputValue::Text(name)) = prompt(
                owner,
                "Save Recorded Macro",
                "Macro name:",
                Input::Text {
                    initial: "",
                    numeric: false,
                },
            )? {
                save_named(name.trim(), steps)?;
            }
        }
        EDIT_SHORTCUT => edit_saved_shortcut(owner)?,
        PLAY_NAMED | FIRST_NAMED..=LAST_NAMED => {
            let selected = if id == PLAY_NAMED {
                choose_macro(owner, false)?
            } else {
                choose_shortcut(id)?
            };
            if let Some(selected) = selected {
                selected.require_approval()?;
                play(
                    active_editor,
                    undo_worker,
                    &selected.steps,
                    Repetitions::Count(1),
                    last_edge,
                    &mut apply,
                )?;
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub(crate) fn reserve_editor_bindings(bindings: impl IntoIterator<Item = Binding>) {
    STATE.with_borrow_mut(|state| state.editor_bindings = bindings.into_iter().collect());
}

pub(crate) fn refresh_accelerators(bindings: Vec<Binding>) -> io::Result<()> {
    STATE.with_borrow_mut(|state| {
        let shortcuts = build_accelerators(
            &state.library,
            &state.imported,
            state.editor_bindings.iter().chain(&bindings).copied(),
        )?;
        state.occupied_bindings = bindings;
        state.shortcuts = shortcuts;
        Ok(())
    })
}

pub(crate) fn accelerators() -> Option<Rc<NativeTable>> {
    STATE.with_borrow(|state| state.shortcuts.table.clone())
}

pub(crate) fn is_accelerator_command(id: u16) -> bool {
    (FIRST_NAMED..=LAST_NAMED).contains(&id)
}

#[derive(Default)]
struct MacroShortcuts {
    table: Option<Rc<NativeTable>>,
    active: Vec<u16>,
}

fn build_accelerators(
    library: &[NamedMacro],
    imported: &[NamedMacro],
    reserved: impl IntoIterator<Item = Binding>,
) -> io::Result<MacroShortcuts> {
    let mut occupied: HashSet<_> = reserved.into_iter().collect();
    let items: Vec<_> = library
        .iter()
        .chain(imported)
        .enumerate()
        .filter_map(|(index, entry)| {
            let binding = entry.binding?;
            occupied
                .insert(binding)
                .then(|| binding.accelerator(FIRST_NAMED + index as u16))
        })
        .collect();
    let table = (!items.is_empty())
        .then(|| NativeTable::create(&items).map(Rc::new))
        .transpose()?;
    Ok(MacroShortcuts {
        table,
        active: items.iter().map(|accelerator| accelerator.cmd).collect(),
    })
}

fn choose_shortcut(id: u16) -> io::Result<Option<ChosenMacro>> {
    STATE.with_borrow(|state| {
        if !state.shortcuts.active.contains(&id) {
            return Ok(None);
        }
        if state.recording || state.playing {
            return Err(io::Error::other(
                "Finish recording or playing the current macro first",
            ));
        }
        Ok(chosen_named(state, usize::from(id - FIRST_NAMED)))
    })
}

fn edit_saved_shortcut(owner: HWND) -> io::Result<()> {
    let names = STATE.with_borrow(|state| {
        if state.recording || state.playing {
            return Err(io::Error::other(
                "Finish recording or playing the current macro first",
            ));
        }
        if state.library.is_empty() {
            return Err(io::Error::other(
                "Save a notex macro before assigning a shortcut.",
            ));
        }
        Ok(state
            .library
            .iter()
            .map(|entry| entry.name.clone())
            .collect::<Vec<_>>())
    })?;
    let Some(InputValue::Selection(index)) = prompt(
        owner,
        "Saved Macro Shortcuts",
        "Choose a notex macro:",
        Input::Select {
            names: &names,
            selected: 0,
        },
    )?
    else {
        return Ok(());
    };
    let initial = STATE.with_borrow(|state| {
        state.library[index]
            .binding
            .map_or_else(String::new, Binding::label)
    });
    let Some(InputValue::Text(value)) = prompt(
        owner,
        "Macro Shortcut",
        "Enter a shortcut such as Ctrl+Shift+F8, or leave blank to clear:",
        Input::Text {
            initial: &initial,
            numeric: false,
        },
    )?
    else {
        return Ok(());
    };
    let binding = Binding::from_label(&value)?;
    STATE.with_borrow_mut(|state| {
        if state.library[index].binding == binding {
            return Ok(());
        }
        if let Some(binding) = binding
            && (state.occupied_bindings.contains(&binding)
                || state.editor_bindings.contains(&binding)
                || state
                    .library
                    .iter()
                    .enumerate()
                    .any(|(candidate, entry)| candidate != index && entry.binding == Some(binding))
                || state
                    .imported
                    .iter()
                    .any(|entry| entry.binding == Some(binding)))
        {
            return Err(io::Error::other(format!(
                "{} is already assigned to another command.",
                binding.label()
            )));
        }
        let mut library = state.library.clone();
        library[index].binding = binding;
        commit_library(state, library)
    })
}

pub fn toolbar_commands() -> [(u16, bool); 5] {
    STATE.with_borrow(|state| {
        let recorded = !state.steps.is_empty() && !state.recording && !state.playing;
        [
            (START_RECORDING, !state.recording && !state.playing),
            (STOP_RECORDING, state.recording),
            (PLAY, recorded),
            (SAVE_NAMED, recorded && !state.recording_saved),
            (
                PLAY_MULTIPLE,
                recorded || !state.library.is_empty() || !state.imported.is_empty(),
            ),
        ]
    })
}

fn start() {
    let editors = STATE.with_borrow_mut(|state| {
        if state.recording || state.playing {
            return Vec::new();
        }
        state.steps.clear();
        state.size = 0;
        state.over_limit = false;
        state.previous_cr = None;
        state.recording = true;
        state.recording_saved = false;
        state.editors.clone()
    });
    for editor in editors {
        unsafe { SendMessageW(editor, SCI_STARTRECORD, 0, 0) };
    }
}

fn stop() -> io::Result<()> {
    let (editors, over_limit) = STATE.with_borrow_mut(|state| {
        if !state.recording {
            return (Vec::new(), false);
        }
        state.recording = false;
        if state.over_limit {
            state.steps.clear();
        }
        (state.editors.clone(), state.over_limit)
    });
    for editor in editors {
        unsafe { SendMessageW(editor, SCI_STOPRECORD, 0, 0) };
    }
    if over_limit {
        return Err(io::Error::other(
            "The recording exceeded the macro size limit",
        ));
    }
    Ok(())
}

fn recorded() -> io::Result<Vec<Step>> {
    STATE.with_borrow(|state| {
        if state.recording || state.playing {
            return Err(io::Error::other(
                "Finish recording or playing the current macro first",
            ));
        }
        if state.steps.is_empty() {
            return Err(io::Error::other("Record a macro first"));
        }
        Ok(state.steps.clone())
    })
}

struct ChosenMacro {
    steps: Vec<Step>,
    origin: Option<LegacyOrigin>,
}

impl ChosenMacro {
    fn require_approval(&self) -> io::Result<()> {
        if let Some(origin) = &self.origin {
            let profile = crate::identity::profile_dir()
                .ok_or_else(|| io::Error::other("The shortcut profile is unavailable."))?;
            if self
                .steps
                .iter()
                .any(|step| external_menu_target(step).is_some())
            {
                origin.require_for_launch(&profile)?;
            } else {
                origin.require(&profile)?;
            }
        }
        Ok(())
    }
}

fn choose_macro(owner: HWND, include_recorded: bool) -> io::Result<Option<ChosenMacro>> {
    let (has_recorded, names) = STATE.with_borrow(|state| {
        if state.recording || state.playing {
            return Err(io::Error::other(
                "Finish recording or playing the current macro first",
            ));
        }
        let has_recorded = include_recorded && !state.steps.is_empty();
        let names = has_recorded
            .then(|| String::from("Current recorded macro"))
            .into_iter()
            .chain(
                state
                    .library
                    .iter()
                    .chain(&state.imported)
                    .map(|entry| entry.name.clone()),
            )
            .collect::<Vec<_>>();
        if names.is_empty() {
            return Err(io::Error::other(if include_recorded {
                "Record or save a macro first"
            } else {
                "No saved macros"
            }));
        }
        Ok((has_recorded, names))
    })?;
    let index = if include_recorded && names.len() == 1 {
        0
    } else if let Some(InputValue::Selection(index)) = prompt(
        owner,
        "Run Saved Macro",
        "Choose a macro:",
        Input::Select {
            names: &names,
            selected: 0,
        },
    )? {
        index
    } else {
        return Ok(None);
    };
    Ok(STATE.with_borrow(|state| {
        if has_recorded && index == 0 {
            Some(ChosenMacro {
                steps: state.steps.clone(),
                origin: None,
            })
        } else {
            chosen_named(state, index - usize::from(has_recorded))
        }
    }))
}

fn chosen_named(state: &Recorder, index: usize) -> Option<ChosenMacro> {
    if let Some(entry) = state.library.get(index) {
        Some(ChosenMacro {
            steps: entry.steps.clone(),
            origin: None,
        })
    } else {
        let entry = state.imported.get(index - state.library.len())?;
        Some(ChosenMacro {
            steps: entry.steps.clone(),
            origin: Some(state.imported_origin.clone()?),
        })
    }
}

enum Repetitions {
    Count(usize),
    UntilEnd,
}

struct EndOfFile {
    last_line: isize,
    current_line: isize,
    caret_delta: isize,
    line_count_delta: isize,
    moving_up: bool,
}

impl EndOfFile {
    fn new(editor: HWND) -> Self {
        let (last_line, current_line) = Self::lines(editor);
        Self {
            last_line,
            current_line,
            caret_delta: 0,
            line_count_delta: 0,
            moving_up: false,
        }
    }

    fn lines(editor: HWND) -> (isize, isize) {
        unsafe {
            let last_line = SendMessageW(editor, SCI_GETLINECOUNT, 0, 0) - 1;
            let position = SendMessageW(editor, SCI_GETCURRENTPOS, 0, 0);
            let current_line = SendMessageW(editor, SCI_LINEFROMPOSITION, position as usize, 0);
            (last_line, current_line)
        }
    }

    fn reached(&mut self, editor: HWND, count: usize) -> bool {
        let (last_line, current_line) = Self::lines(editor);
        self.advance(last_line, current_line, count)
    }

    fn advance(&mut self, last_line: isize, current_line: isize, count: usize) -> bool {
        // Keep the upstream original end boundary when a macro inserts lines
        // as fast as it advances. Stop if it stalls or reverses direction.
        if count > 2 && self.moving_up != (self.caret_delta < 0) && self.line_count_delta >= 0 {
            return true;
        }
        self.moving_up = self.caret_delta < 0;
        self.line_count_delta = last_line - self.last_line;
        self.caret_delta = current_line - self.current_line;
        if self.caret_delta == 0 && self.line_count_delta >= 0 {
            return true;
        }
        self.current_line = current_line;
        if self.line_count_delta < self.caret_delta {
            self.last_line = last_line;
        }
        current_line > self.last_line
            || current_line < 0
            || (self.caret_delta == 0 && current_line == 0 && self.moving_up)
    }
}

struct Playback;

impl Drop for Playback {
    fn drop(&mut self) {
        STATE.with_borrow_mut(|state| state.playing = false);
    }
}

pub struct UndoGroups {
    worker: HWND,
    documents: HashSet<LPARAM>,
}

impl UndoGroups {
    fn new(worker: HWND) -> Self {
        Self {
            worker,
            documents: HashSet::new(),
        }
    }

    /// Join the document currently attached to the supplied Scintilla view.
    pub fn join(&mut self, editor: HWND) {
        let document = unsafe { SendMessageW(editor, SCI_GETDOCPOINTER, 0, 0) };
        if document != 0 && self.documents.insert(document) {
            unsafe {
                SendMessageW(editor, SCI_ADDREFDOCUMENT, 0, document);
                SendMessageW(editor, SCI_BEGINUNDOACTION, 0, 0);
            }
        }
    }
}

impl Drop for UndoGroups {
    fn drop(&mut self) {
        if self.documents.is_empty() {
            return;
        }
        // Tab navigation can change the document in the visible view. Close
        // each group with the hidden worker without disturbing either view.
        unsafe {
            let previous = SendMessageW(self.worker, SCI_GETDOCPOINTER, 0, 0);
            if previous != 0 {
                SendMessageW(self.worker, SCI_ADDREFDOCUMENT, 0, previous);
            }
            let mut attached = previous;
            for &document in &self.documents {
                if attached != document {
                    SendMessageW(self.worker, SCI_SETDOCPOINTER, 0, document);
                    attached = document;
                }
                SendMessageW(self.worker, SCI_ENDUNDOACTION, 0, 0);
                SendMessageW(self.worker, SCI_RELEASEDOCUMENT, 0, document);
            }
            if attached != previous {
                SendMessageW(self.worker, SCI_SETDOCPOINTER, 0, previous);
            }
            if previous != 0 {
                SendMessageW(self.worker, SCI_RELEASEDOCUMENT, 0, previous);
            }
        }
    }
}

fn play(
    mut editor: HWND,
    undo_worker: HWND,
    steps: &[Step],
    repetitions: Repetitions,
    last_edge: Option<usize>,
    apply: &mut impl FnMut(ApplicationStep<'_>) -> io::Result<bool>,
) -> io::Result<()> {
    if steps.is_empty() {
        return Ok(());
    }
    let budget = MAX_PLAY_STEPS / steps.len();
    let (count, mut end) = match repetitions {
        Repetitions::Count(count) => (count, None),
        Repetitions::UntilEnd => (budget, Some(EndOfFile::new(editor))),
    };
    if count > budget {
        return Err(io::Error::other(
            "The requested playback exceeds the macro action limit",
        ));
    }
    STATE.with_borrow_mut(|state| state.playing = true);
    let _playback = Playback;
    let mut undo = UndoGroups::new(undo_worker);
    for iteration in 1..=count {
        for step in steps {
            undo.join(editor);
            if let Some(search) = &step.search {
                if !apply(ApplicationStep::Search(search, &mut undo))? {
                    return Ok(());
                }
            } else if step.message == MENU_ACTION {
                match step.wparam as u16 {
                    MENU_SAVE => {
                        if !apply(ApplicationStep::Save)? {
                            return Ok(());
                        }
                    }
                    MENU_SELECT_ALL => {
                        unsafe { SendMessageW(editor, SCI_SELECTALL, 0, 0) };
                    }
                    id @ TAB_FIRST..=TAB_PREVIOUS => {
                        if !apply(ApplicationStep::NavigateTab(id))? {
                            return Ok(());
                        }
                    }
                    id if is_local_menu(id) => {
                        if matches!(id, 41014 | 42003 | 42004) {
                            // These actions need a closed undo group before changing history.
                            undo = UndoGroups::new(undo_worker);
                        }
                        if !apply(ApplicationStep::Menu(id, &mut editor))? {
                            return Ok(());
                        }
                    }
                    id => {
                        crate::edit_ops::command(id, editor, false, last_edge)?;
                    }
                }
            } else {
                let lparam = step
                    .bytes
                    .as_ref()
                    .map_or(0, |bytes| bytes.as_ptr() as isize);
                unsafe { SendMessageW(editor, step.message, step.wparam, lparam) };
            }
        }
        if end
            .as_mut()
            .is_some_and(|end| end.reached(editor, iteration))
        {
            return Ok(());
        }
    }
    if end.is_some() {
        return Err(io::Error::other(
            "Playback stopped at the macro action limit",
        ));
    }
    Ok(())
}

fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && !name.contains('\0') && name.encode_utf16().count() <= MAX_NAME_UNITS
}

fn search_bytes(search: &MacroSearch) -> usize {
    search
        .options
        .find
        .len()
        .saturating_add(search.options.replacement.len())
        .saturating_add(search.file.as_ref().map_or(0, |file| {
            file.directory
                .len()
                .saturating_mul(2)
                .saturating_add(file.filters.len())
        }))
}

fn valid_steps(steps: &[Step]) -> bool {
    if steps.is_empty() || steps.len() > MAX_STEPS {
        return false;
    }
    let mut total = 0;
    steps.iter().all(|step| {
        let len = step
            .search
            .as_ref()
            .map_or_else(|| step.bytes.as_ref().map_or(0, Vec::len), search_bytes);
        total += len.min(MAX_RECORD_BYTES);
        if len > MAX_STEP_BYTES || total > MAX_RECORD_BYTES {
            return false;
        }
        if let Some(search) = &step.search {
            return step.message == SEARCH_ACTION
                && step.wparam == 0
                && step.bytes.is_none()
                && search.options.mode <= 2
                && !search.options.find.contains('\0')
                && !search.options.replacement.contains('\0')
                && match (search.command.file_search_in_projects(), &search.file) {
                    (Some(projects), Some(file)) => {
                        (search.command.replaces_files() || search.options.replacement.is_empty())
                            && (projects || !file.directory.is_empty())
                            && file.directory.len() <= 32_767
                            && !file.directory.contains(&0)
                            && !file.filters.contains('\0')
                    }
                    (None, None) => true,
                    _ => false,
                };
        }
        if step.message == MENU_ACTION {
            return step.bytes.is_none() && menu_action(step.wparam).is_some();
        }
        match (argument(step.message), step.bytes.as_deref()) {
            (Some(Argument::Scalar), None) => true,
            (Some(Argument::LengthDelimited), Some(bytes)) => {
                !bytes.is_empty() && bytes.len() == step.wparam
            }
            (Some(Argument::Terminated), Some(bytes)) => bytes
                .split_last()
                .is_some_and(|(&last, prefix)| last == 0 && !prefix.contains(&0)),
            _ => false,
        }
    })
}

#[cfg(test)]
fn legacy_library(profile: &Path) -> io::Result<Vec<NamedMacro>> {
    crate::shortcuts_xml::read(profile, parse_legacy)
}

pub(crate) fn legacy_review(snapshot: &LegacySnapshot) -> io::Result<Vec<String>> {
    Ok(snapshot
        .read(parse_legacy)?
        .into_iter()
        .map(|entry| {
            let mut review = format!("Macro: {} ({} steps)", entry.name, entry.steps.len());
            let mut targets: Vec<_> = entry
                .steps
                .iter()
                .filter_map(external_menu_target)
                .collect();
            targets.sort_unstable();
            targets.dedup();
            if !targets.is_empty() {
                review.push_str(". ");
                review.push_str(&targets.join(". "));
            }
            review
        })
        .collect())
}

fn external_menu_target(step: &Step) -> Option<&'static str> {
    if step.message != MENU_ACTION {
        return None;
    }
    Some(match step.wparam {
        10003 => "Moves the current view to a new notex instance",
        10004 => "Opens the current file in a new notex instance",
        44100 => "Opens the current file in Firefox",
        44101 => "Opens the current file in Chrome",
        44102 => "Opens the current file in Edge",
        44103 => "Opens the current file in Internet Explorer",
        _ => return None,
    })
}

fn parse_legacy(root: &Element<'_>) -> io::Result<Vec<NamedMacro>> {
    let mut entries = Vec::<NamedMacro>::new();
    if let Some(macros) = root.children("Macros").next() {
        for element in macros.children("Macro") {
            let Some(entry) = legacy_macro(element) else {
                continue;
            };
            if entries
                .iter()
                .any(|saved| saved.name.eq_ignore_ascii_case(&entry.name))
            {
                continue;
            }
            entries.push(entry);
            if entries.len() == MAX_NAMED {
                break;
            }
        }
    }
    Ok(entries)
}

pub(crate) fn write_legacy(writer: &mut shortcuts_xml::LegacyWriter<'_>) -> io::Result<()> {
    writer.write_event(Event::Start(BytesStart::new("Macros")))?;
    STATE.with_borrow(|state| {
        let macros = state.library.iter().chain(&state.imported);
        if macros.clone().count() > MAX_NAMED {
            return Err(io::Error::other(
                "Too many saved macros for one shortcuts XML export",
            ));
        }
        for entry in macros {
            let mut node = BytesStart::new("Macro");
            shortcuts_xml::put_attribute(&mut node, "name", &entry.name)?;
            if let Some(folder) = &entry.folder {
                shortcuts_xml::put_attribute(&mut node, "FolderName", folder)?;
            }
            Binding::put_xml(&mut node, entry.binding);
            writer.write_event(Event::Start(node))?;
            let mut count = 0;
            for step in &entry.steps {
                count += write_legacy_step(writer, step)?;
                if count > MAX_STEPS {
                    return Err(io::Error::other(
                        "A macro exceeds the legacy XML action limit",
                    ));
                }
            }
            writer.write_event(Event::End(BytesEnd::new("Macro")))?;
        }
        Ok(())
    })?;
    writer.write_event(Event::End(BytesEnd::new("Macros")))
}

fn write_legacy_step(
    writer: &mut shortcuts_xml::LegacyWriter<'_>,
    step: &Step,
) -> io::Result<usize> {
    if let Some(search) = &step.search {
        return write_legacy_search(writer, search);
    }
    let kind = if step.message == MENU_ACTION {
        2
    } else {
        i32::from(step.bytes.is_some())
    };
    let parameter = i32::try_from(step.wparam as isize).map_err(|_| {
        io::Error::other("A macro parameter exceeds the original 32-bit action range")
    })?;
    let data = step.bytes.as_deref().unwrap_or_default();
    let data = if matches!(argument(step.message), Some(Argument::Terminated)) {
        data.strip_suffix(&[0]).unwrap_or(data)
    } else {
        data
    };
    let text = std::str::from_utf8(data).map_err(|_| {
        io::Error::other("A macro contains raw bytes that shortcuts XML cannot represent")
    })?;
    write_action(writer, kind, step.message, parameter, 0, text)?;
    Ok(1)
}

fn write_legacy_search(
    writer: &mut shortcuts_xml::LegacyWriter<'_>,
    search: &MacroSearch,
) -> io::Result<usize> {
    let command = match search.command {
        MacroCommand::Find => 1,
        MacroCommand::FindNext => 1723,
        MacroCommand::FindPrevious => 1721,
        MacroCommand::FindAllCurrent => 1641,
        MacroCommand::FindAllOpen => 1636,
        MacroCommand::FindInFiles => 1656,
        MacroCommand::FindInProjects => 1666,
        MacroCommand::ReplaceInFiles => 1660,
        MacroCommand::ReplaceInProjects => 1665,
        MacroCommand::Replace => 1608,
        MacroCommand::ReplaceAll => 1609,
        MacroCommand::ReplaceAllOpen => 1635,
        MacroCommand::Count => 1614,
        MacroCommand::Mark => 1615,
        MacroCommand::ClearMarks => 1633,
    };
    let mut action = |message, value, text| write_action(writer, 3, message, 0, value, text);
    action(1700, 0, "")?;
    action(1601, 0, &search.options.find)?;
    action(1625, i32::from(search.options.mode), "")?;
    action(1602, 0, &search.options.replacement)?;
    let mut count = 6;
    if let Some(file) = &search.file {
        if search.command.file_search_in_projects() == Some(false) {
            let directory = String::from_utf16(&file.directory)
                .map_err(|_| io::Error::other("A macro folder cannot be represented in XML"))?;
            write_action(writer, 3, 1653, 0, 0, &directory)?;
            count += 1;
        }
        write_action(writer, 3, 1652, 0, 0, &file.filters)?;
        count += 1;
    }
    write_action(writer, 3, 1702, 0, i32::from(search.options.flags), "")?;
    write_action(writer, 3, 1701, 0, command, "")?;
    Ok(count)
}

fn write_action(
    writer: &mut shortcuts_xml::LegacyWriter<'_>,
    kind: i32,
    message: u32,
    wparam: i32,
    lparam: i32,
    text: &str,
) -> io::Result<()> {
    let mut node = BytesStart::new("Action");
    for (name, value) in [
        ("type", kind.to_string()),
        ("message", message.to_string()),
        ("wParam", wparam.to_string()),
        ("lParam", lparam.to_string()),
    ] {
        node.push_attribute((name, value.as_str()));
    }
    shortcuts_xml::put_attribute(&mut node, "sParam", text)?;
    writer.write_event(Event::Empty(node))
}

fn legacy_integer(element: &Element<'_>, name: &str, default: i32) -> Option<i32> {
    match element.attribute(name).ok()? {
        Some(value) => value.trim().parse().ok(),
        None => Some(default),
    }
}

fn legacy_macro(element: &Element<'_>) -> Option<NamedMacro> {
    let name = element.attribute("name").ok()??;
    if !valid_name(&name) {
        return None;
    }
    let mut steps = Vec::new();
    let mut pending_cr = false;
    let mut search = None;
    for (index, action) in element.children("Action").enumerate() {
        if index == MAX_STEPS {
            return None;
        }
        let action_type = legacy_integer(action, "type", -1)?;
        let message = u32::try_from(legacy_integer(action, "message", 0)?).ok()?;
        let wparam = legacy_integer(action, "wParam", 0)?;
        let lparam = legacy_integer(action, "lParam", 0)?;
        let text = action.attribute("sParam").ok()?.unwrap_or_default();
        if !matches!(action_type, 0..=3)
            || text.contains('\0')
            || action_type != 3 && search.is_some()
        {
            return None;
        }

        // A CR is pending until the next recorded action. A following LF or
        // CRLF replaces it, while consecutive CRs each produce one newline.
        let eol = action_type < 2
            && message == SCI_REPLACESEL
            && matches!(text.as_str(), "\r" | "\n" | "\r\n");
        if pending_cr && (!eol || text == "\r") {
            steps.push(newline_step());
        }
        pending_cr = eol && text == "\r";
        if eol {
            if !pending_cr {
                steps.push(newline_step());
            }
        } else if action_type == 3 {
            if let Some(step) = legacy_search(&mut search, message, wparam, lparam, text)? {
                steps.push(step);
            }
        } else {
            steps.push(legacy_step(action_type, message, wparam, lparam, text)?);
        }
    }
    if pending_cr {
        steps.push(newline_step());
    }
    (search.is_none() && valid_steps(&steps)).then_some(NamedMacro {
        name,
        folder: element
            .attribute("FolderName")
            .ok()?
            .filter(|name| valid_name(name)),
        binding: Binding::from_xml(element).ok()?.flatten(),
        steps,
    })
}

#[derive(Default)]
struct LegacySearch {
    options: MacroOptions,
    file: Option<MacroFileOptions>,
    flags_present: bool,
}

fn legacy_search(
    pending: &mut Option<LegacySearch>,
    message: u32,
    wparam: i32,
    lparam: i32,
    text: String,
) -> Option<Option<Step>> {
    if wparam != 0 {
        return None;
    }
    match message {
        1700 if pending.is_none() && lparam == 0 && text.is_empty() => {
            *pending = Some(LegacySearch::default())
        }
        1601 if lparam == 0 => pending.as_mut()?.options.find = text,
        1602 if lparam == 0 => pending.as_mut()?.options.replacement = text,
        1625 if (0..=2).contains(&lparam) && text.is_empty() => {
            pending.as_mut()?.options.mode = lparam as u8
        }
        1652 if lparam == 0 => pending.as_mut()?.file.get_or_insert_default().filters = text,
        1653 if lparam == 0 => {
            pending.as_mut()?.file.get_or_insert_default().directory = text.encode_utf16().collect()
        }
        1702 if text.is_empty() => {
            let pending = pending.as_mut()?;
            pending.options.flags = u16::try_from(lparam).ok()?;
            pending.flags_present = true;
        }
        1701 if text.is_empty() => {
            let command = MacroCommand::from_legacy(lparam)?;
            let LegacySearch {
                mut options,
                file,
                flags_present,
            } = pending.take()?;
            if command.file_search_in_projects().is_some() && !flags_present {
                options.flags = 0;
            }
            return Some(Some(search_step(MacroSearch {
                command,
                options,
                file: if command.file_search_in_projects() == Some(true) {
                    Some(file.unwrap_or_default())
                } else {
                    file
                },
            })));
        }
        _ => return None,
    }
    Some(None)
}

fn search_step(search: MacroSearch) -> Step {
    Step {
        message: SEARCH_ACTION,
        wparam: 0,
        bytes: None,
        search: Some(search),
    }
}

fn newline_step() -> Step {
    Step {
        message: SCI_NEWLINE,
        wparam: 0,
        bytes: None,
        search: None,
    }
}

fn legacy_step(
    action_type: i32,
    message: u32,
    wparam: i32,
    lparam: i32,
    text: String,
) -> Option<Step> {
    if action_type == 2 {
        if message != MENU_ACTION || lparam != 0 || !text.is_empty() {
            return None;
        }
        return Some(Step {
            message: MENU_ACTION,
            wparam: menu_action(usize::try_from(wparam).ok()?)?.into(),
            bytes: None,
            search: None,
        });
    }
    let bytes = match (action_type, argument(message)?) {
        (0, Argument::Scalar) if lparam == 0 => None,
        (1, Argument::LengthDelimited) => {
            let length = usize::try_from(wparam).ok()?;
            if !(1..=MAX_STEP_BYTES).contains(&length) || !text.is_char_boundary(length) {
                return None;
            }
            let mut bytes = text.into_bytes();
            bytes.truncate(length);
            Some(bytes)
        }
        (1, Argument::Terminated) if text.len() < MAX_STEP_BYTES => {
            let mut bytes = text.into_bytes();
            bytes.push(0);
            Some(bytes)
        }
        _ => return None,
    };
    Some(Step {
        message,
        wparam: wparam as isize as usize,
        bytes,
        search: None,
    })
}

fn load_library(path: &Path) -> io::Result<Vec<NamedMacro>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(MAX_LIBRARY_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_LIBRARY_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Saved macros exceed the library size limit",
        ));
    }
    let library: Library = serde_json::from_slice(&bytes)?;
    if library.version != VERSION
        || library.macros.len() > MAX_NAMED
        || !library.macros.iter().all(|entry| {
            valid_name(&entry.name)
                && entry
                    .binding
                    .is_none_or(|binding| binding.validate().is_ok())
                && valid_steps(&entry.steps)
        })
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid saved macro library",
        ));
    }
    Ok(library.macros)
}

fn save_named(name: &str, steps: Vec<Step>) -> io::Result<()> {
    if !valid_name(name) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Enter a macro name from 1 to 128 characters",
        ));
    }
    STATE.with_borrow_mut(|state| {
        if state.library.len() >= MAX_NAMED {
            return Err(io::Error::other("The saved macro limit has been reached"));
        }
        if state
            .library
            .iter()
            .chain(&state.imported)
            .any(|entry| entry.name.eq_ignore_ascii_case(name))
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "A macro with that name already exists",
            ));
        }
        let item = NamedMacro {
            name: name.to_owned(),
            folder: None,
            binding: None,
            steps,
        };
        let mut library = state.library.clone();
        library.push(item);
        commit_library(state, library)?;
        state.recording_saved = true;
        Ok(())
    })
}

fn commit_library(state: &mut Recorder, library: Vec<NamedMacro>) -> io::Result<()> {
    let shortcuts = build_accelerators(
        &library,
        &state.imported,
        state
            .editor_bindings
            .iter()
            .chain(&state.occupied_bindings)
            .copied(),
    )?;
    if let Some(path) = &state.storage {
        let parent = path
            .parent()
            .expect("macro library has a profile directory");
        fs::create_dir_all(parent)?;
        let _lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(parent.join("macros.lock"))?;
        let approval = document::SaveTarget::capture(path)?;
        if serde_json::to_vec(&load_library(path)?)? != serde_json::to_vec(&state.library)? {
            return Err(io::Error::other(
                "Saved macros changed in another window. Reopen this window to edit them.",
            ));
        }
        let data = serde_json::to_string(&Library {
            version: VERSION,
            macros: library.clone(),
        })?;
        if data.len() as u64 > MAX_LIBRARY_BYTES {
            return Err(io::Error::other(
                "Saved macros exceed the library size limit",
            ));
        }
        document::save_approved(path, &data, Encoding::Utf8, Some(&approval))?;
    }
    state.library = library;
    state.shortcuts = shortcuts;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_history_steps_close_the_macro_undo_group() {
        use crate::unicode_search::tests::{send, with_native_window};

        with_native_window(|editor| {
            let insert = |byte| Step {
                message: SCI_ADDTEXT,
                wparam: 1,
                bytes: Some(vec![byte]),
                search: None,
            };
            let menu = |id| Step {
                message: MENU_ACTION,
                wparam: id,
                bytes: None,
                search: None,
            };
            play(
                editor,
                editor,
                &[insert(b'A'), menu(42003), menu(42004), insert(b'B')],
                Repetitions::Count(1),
                None,
                &mut |step| {
                    let ApplicationStep::Menu(id, _) = step else {
                        unreachable!()
                    };
                    send(editor, if id == 42003 { 2176 } else { 2011 }, 0, 0);
                    assert_eq!(send(editor, 2183, 0, 0), isize::from(id == 42004));
                    Ok(true)
                },
            )
            .unwrap();
            assert_eq!(send(editor, 2183, 0, 0), 2);
            send(editor, 2176, 0, 0);
            assert_eq!(send(editor, 2183, 0, 0), 1);
            send(editor, 2176, 0, 0);
            assert_eq!(send(editor, 2183, 0, 0), 0);
        });
    }

    #[test]
    fn repeat_until_end_stops_on_stalled_caret_or_original_line_boundary() {
        let start = || EndOfFile {
            last_line: 2,
            current_line: 0,
            caret_delta: 0,
            line_count_delta: 0,
            moving_up: false,
        };

        let mut advances = start();
        assert!(!advances.advance(2, 1, 1));
        assert!(!advances.advance(2, 2, 2));
        assert!(advances.advance(2, 2, 3));

        let mut inserts = start();
        assert!(!inserts.advance(3, 1, 1));
        assert!(!inserts.advance(4, 2, 2));
        assert!(inserts.advance(5, 3, 3));

        let mut deletes = start();
        assert!(!deletes.advance(1, 0, 1));
        assert!(!deletes.advance(0, 0, 2));
        assert!(deletes.advance(0, 0, 3));
    }

    #[test]
    fn imports_whole_macros_and_normalizes_legacy_newlines() -> io::Result<()> {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let profile =
            std::env::temp_dir().join(format!("notex-macro-{}-{nonce}", std::process::id()));
        fs::create_dir(&profile)?;
        let path = profile.join("shortcuts.xml");
        fs::write(
            &path,
            r#"<NotepadPlus><Macros>
                <Macro name="Round trip" Key="0">
                    <Action type="1" message="2170" sParam="A"/>
                    <Action type="1" message="2170" sParam="&#xD;"/>
                    <Action type="1" message="2170" sParam="&#xA;"/>
                    <Action type="1" message="2170" sParam="B"/>
                    <Action type="1" message="2170" sParam="&#xD;"/>
                    <Action type="1" message="2170" sParam="&#xD;"/>
                    <Action type="1" message="2001" wParam="3" sParam="한글"/>
                    <Action type="1" message="2170" sParam="&#xD;&#xA;"/>
                    <Action type="0" message="2318" />
                    <Action type="1" message="2170" sParam="&#xD;"/>
                </Macro>
                <Macro name="round TRIP" Key="0">
                    <Action type="1" message="2170" sParam="duplicate"/>
                </Macro>
                <Macro name="Mixed" Key="0">
                    <Action type="1" message="2170" sParam="partial"/>
                    <Action type="2" message="0" wParam="41002"/>
                </Macro>
                <Macro name="Trim Trailing Space and Save">
                    <Action type="2" message="0" wParam="42024" lParam="0" sParam=""/>
                    <Action type="2" message="0" wParam="41006" lParam="0" sParam=""/>
                </Macro>
                <Macro name="Invalid menu argument">
                    <Action type="2" message="2170" wParam="42024" sParam="&#xA;"/>
                </Macro>
                <Macro name="Split UTF-8" Key="0">
                    <Action type="1" message="2001" wParam="2" sParam="한글"/>
                </Macro>
                <Macro name="Pointer" Key="0">
                    <Action type="0" message="2170" lParam="1"/>
                </Macro>
                <Macro name="Search and edit">
                    <Action type="3" message="1700"/>
                    <Action type="3" message="1601" sParam="한글 &amp; x"/>
                    <Action type="3" message="1602" sParam="🐈"/>
                    <Action type="3" message="1625" lParam="2"/>
                    <Action type="3" message="1702" lParam="1794"/>
                    <Action type="3" message="1701" lParam="1609"/>
                    <Action type="0" message="2318"/>
                    <Action type="3" message="1700"/>
                    <Action type="3" message="1601" sParam="foo"/>
                    <Action type="3" message="1602" sParam="bar"/>
                    <Action type="3" message="1701" lParam="1635"/>
                    <Action type="3" message="1700"/>
                    <Action type="3" message="1601" sParam="file term"/>
                    <Action type="3" message="1653" sParam="C:\recorded"/>
                    <Action type="3" message="1652" sParam="*.txt"/>
                    <Action type="3" message="1702" lParam="96"/>
                    <Action type="3" message="1701" lParam="1656"/>
                    <Action type="3" message="1700"/>
                    <Action type="3" message="1601" sParam="project term"/>
                    <Action type="3" message="1652" sParam="*.rs"/>
                    <Action type="3" message="1702" lParam="256"/>
                    <Action type="3" message="1701" lParam="1666"/>
                    <Action type="3" message="1700"/>
                    <Action type="3" message="1601" sParam="before"/>
                    <Action type="3" message="1602" sParam="after"/>
                    <Action type="3" message="1653" sParam="C:\recorded"/>
                    <Action type="3" message="1652" sParam="*.txt"/>
                    <Action type="3" message="1702" lParam="96"/>
                    <Action type="3" message="1701" lParam="1660"/>
                    <Action type="3" message="1700"/>
                    <Action type="3" message="1601" sParam="remove"/>
                    <Action type="3" message="1602" sParam=""/>
                    <Action type="3" message="1652" sParam="*.rs"/>
                    <Action type="3" message="1702" lParam="512"/>
                    <Action type="3" message="1701" lParam="1665"/>
                </Macro>
                <Macro name="Missing search init">
                    <Action type="3" message="1701" lParam="1609"/>
                </Macro>
                <Macro name="Incomplete search">
                    <Action type="3" message="1700"/>
                    <Action type="3" message="1601" sParam="discard"/>
                </Macro>
            </Macros></NotepadPlus>"#,
        )?;
        let entries = legacy_library(&profile);
        fs::remove_file(&path)?;
        fs::remove_dir(&profile)?;
        let entries = entries?;
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].name, "Round trip");
        let steps = &entries[0].steps;
        assert_eq!(
            steps.iter().map(|step| step.message).collect::<Vec<_>>(),
            [
                2170,
                SCI_NEWLINE,
                2170,
                SCI_NEWLINE,
                SCI_NEWLINE,
                2001,
                SCI_NEWLINE,
                2318,
                SCI_NEWLINE
            ],
        );
        assert_eq!(steps[0].bytes.as_deref(), Some(b"A\0".as_slice()));
        assert_eq!(steps[2].bytes.as_deref(), Some(b"B\0".as_slice()));
        assert_eq!(steps[5].wparam, 3);
        assert_eq!(steps[5].bytes.as_deref(), Some("한".as_bytes()));
        assert_eq!(entries[1].name, "Trim Trailing Space and Save");
        assert_eq!(
            entries[1]
                .steps
                .iter()
                .map(|step| (step.message, step.wparam, step.bytes.is_none()))
                .collect::<Vec<_>>(),
            [(MENU_ACTION, 42024, true), (MENU_ACTION, 41006, true)],
        );
        let steps = &entries[2].steps;
        let search = steps[0].search.as_ref().unwrap();
        assert!(matches!(search.command, MacroCommand::ReplaceAll));
        assert_eq!(search.options.find, "한글 & x");
        assert_eq!(search.options.replacement, "🐈");
        assert_eq!(search.options.mode, 2);
        assert_eq!(search.options.flags, 1794);
        assert_eq!(steps[1].message, 2318);
        let search = steps[2].search.as_ref().unwrap();
        assert!(matches!(search.command, MacroCommand::ReplaceAllOpen));
        assert_eq!(search.options.find, "foo");
        assert_eq!(search.options.replacement, "bar");
        let search = steps[3].search.as_ref().unwrap();
        assert!(matches!(search.command, MacroCommand::FindInFiles));
        assert_eq!(search.options.flags, 96);
        let file = search.file.as_ref().unwrap();
        assert_eq!(String::from_utf16(&file.directory).unwrap(), r"C:\recorded");
        assert_eq!(file.filters, "*.txt");
        let search = steps[4].search.as_ref().unwrap();
        assert!(matches!(search.command, MacroCommand::FindInProjects));
        assert_eq!(search.options.flags, 256);
        assert_eq!(search.file.as_ref().unwrap().filters, "*.rs");
        let search = steps[5].search.as_ref().unwrap();
        assert!(matches!(search.command, MacroCommand::ReplaceInFiles));
        assert_eq!(search.options.replacement, "after");
        assert_eq!(search.file.as_ref().unwrap().filters, "*.txt");
        let search = steps[6].search.as_ref().unwrap();
        assert!(matches!(search.command, MacroCommand::ReplaceInProjects));
        assert_eq!(search.options.flags, 512);
        assert!(search.options.replacement.is_empty());
        let round_trip: Vec<Step> = serde_json::from_slice(&serde_json::to_vec(steps)?)?;
        assert!(valid_steps(&round_trip));
        Ok(())
    }
}
