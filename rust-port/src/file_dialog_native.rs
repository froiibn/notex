use std::cell::{Cell, RefCell};
use std::ffi::{OsStr, OsString, c_void};
use std::io;
use std::marker::PhantomData;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::{NonNull, null, null_mut};

use windows_sys::Win32::Foundation::{E_NOINTERFACE, E_NOTIMPL, E_POINTER, HWND, S_FALSE, S_OK};
use windows_sys::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT};
use windows_sys::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR,
    FOS_NOTESTFILECREATE, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS,
    SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetDlgItem, IDOK, PostMessageW, WM_COMMAND};
use windows_sys::core::{GUID, HRESULT, IID_IUnknown, PCWSTR, w};

use crate::document::SaveTarget;

use super::SaveApproval;

const CLSID_OPEN: GUID = GUID::from_u128(0xdc1c5a9c_e88a_4dde_a5a1_60f82a20aef7);
const CLSID_SAVE: GUID = GUID::from_u128(0xc0b4e2f3_ba21_4773_8dba_335ec946eb8b);
const IID_DIALOG: GUID = GUID::from_u128(0x42f85136_db7e_439c_85f1_e4075d135fc8);
const IID_OPEN: GUID = GUID::from_u128(0xd57c7288_d4ad_4768_be02_9d969532d960);
const IID_SHELL_ITEM: GUID = GUID::from_u128(0x43826d1e_e718_42ee_bc55_a1e261c37bfe);
const IID_EVENTS: GUID = GUID::from_u128(0x973510db_7d7f_452b_8975_74a85828d354);
const IID_CONTROL_EVENTS: GUID = GUID::from_u128(0x36116642_d713_4b97_9b83_7484a9d00433);
const IID_CUSTOMIZE: GUID = GUID::from_u128(0xe6fdd21a_163f_4975_9c8c_a69f1ba37034);
const IID_OLE_WINDOW: GUID = GUID::from_u128(0x00000114_0000_0000_c000_000000000046);
const APPEND_EXTENSION: u32 = 1_001;
const SAVE_WORKSPACE: u32 = 1_002;
const LEGACY_SESSION_UTF16: u32 = 1_003;
const OVERWRITE_DEFAULT: i32 = 0;
const OVERWRITE_ACCEPT: i32 = 1;
const OVERWRITE_REFUSE: i32 = 2;
const CANCELLED: HRESULT = 0x8007_04c7u32 as i32;
const MAX_SELECTIONS: u32 = 32_767;
type Interface = *mut c_void;
type Out = *mut Interface;

// Vtable prefixes from the Windows SDK shobjidl_core.h. Unused slots are
// kept in their ABI positions, and every invoked slot uses the system ABI.
#[repr(C)]
struct Unknown {
    query: unsafe extern "system" fn(Interface, *const GUID, Out) -> HRESULT,
    add_ref: unsafe extern "system" fn(Interface) -> u32,
    release: unsafe extern "system" fn(Interface) -> u32,
}

#[repr(C)]
struct Filter {
    name: PCWSTR,
    pattern: PCWSTR,
}

#[repr(C)]
struct FileDialog {
    unknown: Unknown,
    show: unsafe extern "system" fn(Interface, HWND) -> HRESULT,
    set_file_types: unsafe extern "system" fn(Interface, u32, *const Filter) -> HRESULT,
    set_file_type_index: unsafe extern "system" fn(Interface, u32) -> HRESULT,
    get_file_type_index: unsafe extern "system" fn(Interface, *mut u32) -> HRESULT,
    advise: unsafe extern "system" fn(Interface, Interface, *mut u32) -> HRESULT,
    unadvise: unsafe extern "system" fn(Interface, u32) -> HRESULT,
    set_options: unsafe extern "system" fn(Interface, u32) -> HRESULT,
    get_options: unsafe extern "system" fn(Interface, *mut u32) -> HRESULT,
    _set_default_folder: usize,
    set_folder: unsafe extern "system" fn(Interface, Interface) -> HRESULT,
    get_folder: unsafe extern "system" fn(Interface, Out) -> HRESULT,
    _get_current_selection: usize,
    set_file_name: unsafe extern "system" fn(Interface, PCWSTR) -> HRESULT,
    get_file_name: unsafe extern "system" fn(Interface, *mut *mut u16) -> HRESULT,
    set_title: unsafe extern "system" fn(Interface, PCWSTR) -> HRESULT,
    _labels: [usize; 2],
    get_result: unsafe extern "system" fn(Interface, Out) -> HRESULT,
    _add_place: usize,
    set_default_extension: unsafe extern "system" fn(Interface, PCWSTR) -> HRESULT,
    _through_set_filter: [usize; 4],
}

#[repr(C)]
struct Customize {
    unknown: Unknown,
    _through_add_radio_buttons: [usize; 5],
    add_check: unsafe extern "system" fn(Interface, u32, PCWSTR, i32) -> HRESULT,
    _through_set_edit_box_text: [usize; 8],
    get_check: unsafe extern "system" fn(Interface, u32, *mut i32) -> HRESULT,
    set_check: unsafe extern "system" fn(Interface, u32, i32) -> HRESULT,
}

#[repr(C)]
struct OleWindow {
    unknown: Unknown,
    get_window: unsafe extern "system" fn(Interface, *mut HWND) -> HRESULT,
}

#[repr(C)]
struct OpenDialog {
    dialog: FileDialog,
    get_results: unsafe extern "system" fn(Interface, Out) -> HRESULT,
}

#[repr(C)]
struct ShellItem {
    unknown: Unknown,
    _bind_to_handler: usize,
    _get_parent: usize,
    get_display_name: unsafe extern "system" fn(Interface, i32, *mut *mut u16) -> HRESULT,
}

#[repr(C)]
struct ShellItems {
    unknown: Unknown,
    _through_get_attributes: [usize; 4],
    get_count: unsafe extern "system" fn(Interface, *mut u32) -> HRESULT,
    get_item_at: unsafe extern "system" fn(Interface, u32, Out) -> HRESULT,
}

struct Com<T> {
    pointer: NonNull<c_void>,
    table: PhantomData<T>,
}

impl<T> Com<T> {
    // The caller supplies a COM method returning one owned reference to T.
    fn create(request: impl FnOnce(Out) -> HRESULT) -> io::Result<Self> {
        let mut raw = null_mut();
        check(request(&mut raw))?;
        let pointer = NonNull::new(raw)
            .ok_or_else(|| io::Error::other("Windows returned an empty dialog object"))?;
        Ok(Self {
            pointer,
            table: PhantomData,
        })
    }

    fn ptr(&self) -> Interface {
        self.pointer.as_ptr()
    }

    fn table(&self) -> &T {
        unsafe { vtable(self.ptr()) }
    }
}

impl<T> Drop for Com<T> {
    fn drop(&mut self) {
        unsafe { (vtable::<Unknown>(self.ptr()).release)(self.ptr()) };
    }
}

// Safety: the caller knows this is a non-null COM interface whose vtable has
// the requested SDK layout. Borrowed tables are only used while it is live.
unsafe fn vtable<'a, T>(interface: Interface) -> &'a T {
    unsafe { &**interface.cast::<*const T>() }
}

struct Apartment;

impl Apartment {
    fn enter() -> io::Result<Self> {
        check(unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) })?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

#[derive(Clone, Copy)]
pub(super) enum Mode<'a> {
    Open,
    Save {
        types: Option<&'a super::SaveTypes>,
        append: bool,
        copy: bool,
    },
    SessionOpen {
        extension: Option<&'a str>,
    },
    SessionSave {
        extension: Option<&'a str>,
        workspace: bool,
    },
    ShortcutsExport,
    ProjectOpen {
        extension: Option<&'a str>,
    },
    ProjectSave {
        extension: Option<&'a str>,
    },
    Folder,
}

pub(super) struct Choice {
    pub(super) paths: Vec<PathBuf>,
    pub(super) last_directory: Option<PathBuf>,
    pub(super) append_extension: Option<bool>,
    pub(super) open_copy: bool,
    pub(super) save_workspace: bool,
    pub(super) legacy_session_utf16: bool,
    pub(super) approval: Option<SaveApproval>,
}

pub(super) fn show(
    owner: HWND,
    mode: Mode<'_>,
    directory: Option<&Path>,
    name: Option<&OsStr>,
    title: Option<&str>,
    remember: bool,
) -> io::Result<Choice> {
    let _apartment = Apartment::enter()?;
    let saving = matches!(
        mode,
        Mode::Save { .. }
            | Mode::SessionSave { .. }
            | Mode::ShortcutsExport
            | Mode::ProjectSave { .. }
    );
    let (class, iid, flags) = match mode {
        Mode::Open => (
            &CLSID_OPEN,
            &IID_OPEN,
            FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST,
        ),
        Mode::Save { .. }
        | Mode::SessionSave { .. }
        | Mode::ShortcutsExport
        | Mode::ProjectSave { .. } => (
            &CLSID_SAVE,
            &IID_DIALOG,
            FOS_OVERWRITEPROMPT | FOS_NOTESTFILECREATE,
        ),
        Mode::SessionOpen { .. } | Mode::ProjectOpen { .. } => (&CLSID_OPEN, &IID_DIALOG, FOS_FILEMUSTEXIST),
        Mode::Folder => (&CLSID_OPEN, &IID_DIALOG, FOS_PICKFOLDERS),
    };
    let dialog = Com::<FileDialog>::create(|out| unsafe {
        CoCreateInstance(class, null_mut(), CLSCTX_INPROC_SERVER, iid, out)
    })?;
    let pointer = dialog.ptr();
    let table = dialog.table();
    let mut options = 0;
    check(unsafe { (table.get_options)(pointer, &mut options) })?;
    check(unsafe {
        (table.set_options)(
            pointer,
            options | flags | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR,
        )
    })?;
    let mut save = None;
    let mut suggested = name.map(OsStr::to_owned);
    if !matches!(mode, Mode::Folder) {
        let all = Filter {
            name: crate::ui_text::tr_w(w!("All files (*.*)")),
            pattern: w!("*.*"),
        };
        let fixed_filter = match mode {
            Mode::SessionOpen { extension } | Mode::SessionSave { extension, .. } => {
                extension.map(|extension| (crate::ui_text::tr_w(w!("Session files")), extension))
            }
            Mode::ShortcutsExport => Some((crate::ui_text::tr_w(w!("XML files")), "xml")),
            Mode::ProjectSave { extension } | Mode::ProjectOpen { extension } => {
                extension.map(|extension| (crate::ui_text::tr_w(w!("Workspace files")), extension))
            }
            _ => None,
        };
        if let Mode::Save {
            types: Some(types),
            append,
            ..
        } = mode
        {
            let names: Vec<_> = types.types.iter().map(|item| wide(&item.label)).collect();
            let patterns: Vec<_> = types.types.iter().map(|item| wide(&item.pattern)).collect();
            let filters: Vec<_> = std::iter::once(all)
                .chain(names.iter().zip(&patterns).map(|(name, pattern)| Filter {
                    name: name.as_ptr(),
                    pattern: pattern.as_ptr(),
                }))
                .collect();
            check(unsafe {
                (table.set_file_types)(pointer, filters.len() as u32, filters.as_ptr())
            })?;
            let selected = if append { types.selected.max(1) } else { 1 };
            check(unsafe { (table.set_file_type_index)(pointer, selected) })?;
            let customize = interface::<Customize>(pointer, &IID_CUSTOMIZE)?;
            check(unsafe {
                (customize.table().add_check)(
                    customize.ptr(),
                    APPEND_EXTENSION,
                    crate::ui_text::tr_w(w!("&Append extension")),
                    i32::from(append),
                )
            })?;
            let suffixes: Vec<_> = types.types.iter().map(|item| item.suffix.clone()).collect();
            if let Some(suffix) = selected
                .checked_sub(2)
                .and_then(|index| suffixes.get(index as usize))
                && let Some(name) = name.and_then(|name| with_suffix(name, suffix, false))
            {
                suggested = Some(name);
            }
            save = Some(SaveEvents {
                dialog: pointer,
                customize,
                suffixes,
                selected: Cell::new(selected),
                language_type: Cell::new(types.selected.max(1)),
                provisional_overwrite: Cell::new(false),
            });
        } else if let Some((name, extension)) = fixed_filter {
            let pattern = wide(&format!("*.{extension}"));
            let filters = [
                Filter {
                    name,
                    pattern: pattern.as_ptr(),
                },
                all,
            ];
            let extension = wide(extension);
            check(unsafe {
                (table.set_file_types)(pointer, filters.len() as u32, filters.as_ptr())
            })?;
            check(unsafe { (table.set_file_type_index)(pointer, 1) })?;
            check(unsafe { (table.set_default_extension)(pointer, extension.as_ptr()) })?;
        } else {
            check(unsafe { (table.set_file_types)(pointer, 1, &all) })?;
        }
    }
    let workspace = if let Mode::SessionSave { workspace, .. } = mode {
        let customize = interface::<Customize>(pointer, &IID_CUSTOMIZE)?;
        check(unsafe {
            (customize.table().add_check)(
                customize.ptr(),
                SAVE_WORKSPACE,
                crate::ui_text::tr_w(w!("Save Folder as Workspace")),
                i32::from(workspace),
            )
        })?;
        check(unsafe {
            (customize.table().add_check)(
                customize.ptr(),
                LEGACY_SESSION_UTF16,
                crate::ui_text::tr_w(w!("Original 8.4.x XML compatibility (UTF-16 paths)")),
                0,
            )
        })?;
        Some(customize)
    } else {
        None
    };
    if let Some(title) = title {
        let title: Vec<_> = crate::ui_text::tr(title).encode_utf16().chain([0]).collect();
        check(unsafe { (table.set_title)(pointer, title.as_ptr()) })?;
    }
    if let Some(directory) = directory {
        let name: Vec<_> = directory.as_os_str().encode_wide().chain([0]).collect();
        if let Ok(item) = Com::<ShellItem>::create(|out| unsafe {
            SHCreateItemFromParsingName(name.as_ptr(), null_mut(), &IID_SHELL_ITEM, out)
        }) {
            // A folder can disappear between choosing it and opening the dialog.
            unsafe { (table.set_folder)(pointer, item.ptr()) };
        }
    }
    if let Some(name) = suggested.as_deref() {
        let name: Vec<_> = name.encode_wide().chain([0]).collect();
        check(unsafe { (table.set_file_name)(pointer, name.as_ptr()) })?;
    }
    let events = if remember || saving {
        Some(FolderEvents::create(remember, save, saving))
    } else {
        None
    };
    let subscription = events
        .as_ref()
        .map(|events| Subscription::new(&dialog, events))
        .transpose()?;
    let result = unsafe { (table.show)(pointer, owner) };
    // The modal loop has just processed the final acceptance on this thread.
    let open_copy = result == S_OK
        && matches!(mode, Mode::Save { copy: true, .. })
        && unsafe { GetKeyState(VK_SHIFT.into()) < 0 };
    drop(subscription);
    let last_directory = events.as_ref().and_then(|events| {
        // This sink is owned locally and receives synchronous STA callbacks.
        unsafe { &*events.ptr().cast::<FolderEvents>() }
            .last
            .borrow_mut()
            .take()
    });
    let append_extension = events.as_ref().and_then(|events| {
        let event = unsafe { &*events.ptr().cast::<FolderEvents>() };
        event.save.as_ref()?.append()
    });
    if result == CANCELLED {
        return Ok(Choice {
            paths: Vec::new(),
            last_directory,
            append_extension,
            open_copy: false,
            save_workspace: false,
            legacy_session_utf16: false,
            approval: None,
        });
    }
    check(result)?;
    let mut save_workspace = 0;
    let mut legacy_session_utf16 = 0;
    if let Some(workspace) = &workspace {
        check(unsafe {
            (workspace.table().get_check)(workspace.ptr(), SAVE_WORKSPACE, &mut save_workspace)
        })?;
        check(unsafe {
            (workspace.table().get_check)(workspace.ptr(), LEGACY_SESSION_UTF16, &mut legacy_session_utf16)
        })?;
    }
    let approval = if saving {
        let mut approval = events
            .as_ref()
            .and_then(|events| {
                let event = unsafe { &*events.ptr().cast::<FolderEvents>() };
                event.targets.as_ref()?.accepted.take()
            })
            .ok_or_else(|| io::Error::other("Windows did not approve the save destination"))?;
        if let Some(lock) = &approval.lock {
            approval.target.refresh_picker_metadata(lock)?;
        }
        Some(approval)
    } else {
        None
    };
    let paths = if matches!(mode, Mode::Open) {
        // The open case created IID_IFileOpenDialog, with this extended slot.
        let open = unsafe { vtable::<OpenDialog>(pointer) };
        let items = Com::<ShellItems>::create(|out| unsafe { (open.get_results)(pointer, out) })?;
        let mut count = 0;
        check(unsafe { (items.table().get_count)(items.ptr(), &mut count) })?;
        if count > MAX_SELECTIONS {
            return Err(io::Error::other("Too many files selected"));
        }
        (0..count)
            .map(|index| {
                let item = Com::<ShellItem>::create(|out| unsafe {
                    (items.table().get_item_at)(items.ptr(), index, out)
                })?;
                item_path(item.ptr())
            })
            .collect::<io::Result<_>>()?
    } else {
        vec![result_path(pointer)?]
    };
    let last_directory = last_directory.or_else(|| paths.first()?.parent().map(Path::to_owned));
    Ok(Choice {
        paths,
        last_directory,
        append_extension,
        open_copy,
        save_workspace: save_workspace != 0,
        legacy_session_utf16: legacy_session_utf16 != 0,
        approval,
    })
}

fn result_path(dialog: Interface) -> io::Result<PathBuf> {
    let item = Com::<ShellItem>::create(|out| unsafe {
        (vtable::<FileDialog>(dialog).get_result)(dialog, out)
    })?;
    item_path(item.ptr())
}

fn dialog_window(dialog: Interface) -> io::Result<HWND> {
    let ole = interface::<OleWindow>(dialog, &IID_OLE_WINDOW)?;
    let mut window = null_mut();
    check(unsafe { (ole.table().get_window)(ole.ptr(), &mut window) })?;
    if window.is_null() {
        return Err(io::Error::other("Windows returned no save dialog window"));
    }
    Ok(window)
}

fn item_path(item: Interface) -> io::Result<PathBuf> {
    if item.is_null() {
        return Err(io::Error::other("The selected item has no file path"));
    }
    shell_text(|name| unsafe {
        (vtable::<ShellItem>(item).get_display_name)(item, SIGDN_FILESYSPATH, name)
    })
    .map(PathBuf::from)
}

fn shell_text(request: impl FnOnce(*mut *mut u16) -> HRESULT) -> io::Result<OsString> {
    let mut name = null_mut();
    let status = request(&mut name);
    struct ShellString(*mut u16);
    impl Drop for ShellString {
        fn drop(&mut self) {
            unsafe { CoTaskMemFree(self.0.cast()) };
        }
    }
    let name = ShellString(name);
    check(status)?;
    if name.0.is_null() {
        return Err(io::Error::other("The selected item has no file path"));
    }
    let length = (0..=super::MAX_PATH_UNITS)
        .find(|&index| unsafe { *name.0.add(index) == 0 })
        .ok_or_else(|| io::Error::other("The selected path is too long"))?;
    let units = unsafe { std::slice::from_raw_parts(name.0, length) };
    Ok(OsString::from_wide(units))
}

fn interface<T>(object: Interface, iid: &GUID) -> io::Result<Com<T>> {
    Com::create(|out| unsafe { (vtable::<Unknown>(object).query)(object, iid, out) })
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn with_suffix(name: &OsStr, suffix: &str, replace: bool) -> Option<OsString> {
    let mut units: Vec<_> = name.encode_wide().collect();
    let start = units
        .iter()
        .rposition(|&unit| unit == u16::from(b'\\') || unit == u16::from(b'/'))
        .map_or(0, |index| index + 1);
    let basename = &units[start..];
    if basename.is_empty()
        || basename
            .iter()
            .any(|unit| [0, u16::from(b':'), u16::from(b'"')].contains(unit))
    {
        return None;
    }
    if let Some(dot) = basename.iter().rposition(|&unit| unit == u16::from(b'.')) {
        if !replace || dot == 0 {
            return None;
        }
        units.truncate(start + dot);
    }
    units.extend(suffix.encode_utf16());
    Some(OsString::from_wide(&units))
}

fn check(result: HRESULT) -> io::Result<()> {
    if result < 0 {
        Err(io::Error::other(format!(
            "Windows file dialog error (0x{:08X})",
            result as u32
        )))
    } else {
        Ok(())
    }
}

#[repr(C)]
struct EventTable {
    unknown: Unknown,
    file_ok: unsafe extern "system" fn(Interface, Interface) -> HRESULT,
    folder_changing: unsafe extern "system" fn(Interface, Interface, Interface) -> HRESULT,
    folder_change: unsafe extern "system" fn(Interface, Interface) -> HRESULT,
    selection_change: unsafe extern "system" fn(Interface, Interface) -> HRESULT,
    share_violation:
        unsafe extern "system" fn(Interface, Interface, Interface, *mut i32) -> HRESULT,
    type_change: unsafe extern "system" fn(Interface, Interface) -> HRESULT,
    overwrite: unsafe extern "system" fn(Interface, Interface, Interface, *mut i32) -> HRESULT,
}

#[repr(C)]
struct ControlEventTable {
    unknown: Unknown,
    item_selected: unsafe extern "system" fn(Interface, Interface, u32, u32) -> HRESULT,
    button_clicked: unsafe extern "system" fn(Interface, Interface, u32) -> HRESULT,
    check_toggled: unsafe extern "system" fn(Interface, Interface, u32, i32) -> HRESULT,
    control_activating: unsafe extern "system" fn(Interface, Interface, u32) -> HRESULT,
}

// COM's second interface shares the primary event object's lifetime and IUnknown.
#[repr(C)]
struct ControlEvents {
    table: &'static ControlEventTable,
    owner: *mut FolderEvents,
}

#[repr(C)]
struct FolderEvents {
    table: &'static EventTable,
    controls: ControlEvents,
    refs: Cell<u32>,
    last: RefCell<Option<PathBuf>>,
    remember: bool,
    save: Option<SaveEvents>,
    targets: Option<SaveTargets>,
}

impl FolderEvents {
    fn create(remember: bool, save: Option<SaveEvents>, saving: bool) -> Com<EventTable> {
        let mut event = Box::new(Self {
            table: &EVENTS,
            controls: ControlEvents {
                table: &CONTROL_EVENTS,
                owner: null_mut(),
            },
            refs: Cell::new(1),
            last: RefCell::new(None),
            remember,
            save,
            targets: saving.then(SaveTargets::default),
        });
        event.controls.owner = &raw mut *event;
        Com {
            pointer: NonNull::from(Box::leak(event)).cast(),
            table: PhantomData,
        }
    }
}

#[derive(Default)]
struct SaveTargets {
    pending: RefCell<Option<(PathBuf, SaveTarget)>>,
    accepted: RefCell<Option<SaveApproval>>,
}

impl SaveTargets {
    fn approve(&self, dialog: Interface) -> io::Result<()> {
        let pending = self.pending.take();
        let path = result_path(dialog)?;
        let approval = if let Some((name, approval)) = pending
            && (name == path || approval.matches_path(&path)?)
        {
            approval
        } else {
            let approval = SaveTarget::capture(&path)?;
            if !approval.is_vacant() {
                return Err(io::Error::other(
                    "The destination appeared while choosing its name. Select Save again to review it.",
                ));
            }
            approval
        };
        let lock = approval.lock(&path)?;
        self.accepted.replace(Some(SaveApproval {
            target: approval,
            lock,
        }));
        Ok(())
    }
}

fn report_save_error(dialog: Interface, error: &io::Error) {
    if let Ok(window) = dialog_window(dialog) {
        crate::app::show_error(window, "Could not approve the save destination", error);
    } else {
        eprintln!("NoteX: could not approve the save destination: {error}");
    }
}

struct SaveEvents {
    dialog: Interface,
    customize: Com<Customize>,
    suffixes: Vec<String>,
    selected: Cell<u32>,
    language_type: Cell<u32>,
    provisional_overwrite: Cell<bool>,
}

impl SaveEvents {
    fn append(&self) -> Option<bool> {
        let mut checked = 0;
        check(unsafe {
            (self.customize.table().get_check)(self.customize.ptr(), APPEND_EXTENSION, &mut checked)
        })
        .ok()?;
        Some(checked != 0)
    }

    fn type_index(dialog: Interface) -> io::Result<u32> {
        let mut index = 0;
        check(unsafe { (vtable::<FileDialog>(dialog).get_file_type_index)(dialog, &mut index) })?;
        Ok(index)
    }

    fn suffix(&self, index: u32) -> Option<&str> {
        self.suffixes
            .get(index.checked_sub(2)? as usize)
            .map(String::as_str)
    }

    fn replacement(&self, dialog: Interface) -> io::Result<Option<OsString>> {
        let Some(suffix) = self.suffix(self.selected.get()) else {
            return Ok(None);
        };
        if !self
            .append()
            .ok_or_else(|| io::Error::other("Could not read the save extension preference"))?
        {
            return Ok(None);
        }
        Self::name_with_suffix(dialog, suffix, false)
    }

    fn name_with_suffix(
        dialog: Interface,
        suffix: &str,
        replace: bool,
    ) -> io::Result<Option<OsString>> {
        let name =
            shell_text(|out| unsafe { (vtable::<FileDialog>(dialog).get_file_name)(dialog, out) })?;
        Ok(with_suffix(&name, suffix, replace))
    }

    fn change_type(&self, index: u32) {
        if self.selected.replace(index) == index {
            return;
        }
        let Some(suffix) = self.suffix(index) else {
            return;
        };
        self.language_type.set(index);
        if let Ok(Some(name)) = Self::name_with_suffix(self.dialog, suffix, true) {
            let _ = Self::set_name(self.dialog, &name);
        }
        if self.append() == Some(false) {
            unsafe {
                (self.customize.table().set_check)(self.customize.ptr(), APPEND_EXTENSION, 1)
            };
        }
    }

    fn set_name(dialog: Interface, name: &OsStr) -> io::Result<()> {
        let units: Vec<_> = name.encode_wide().chain([0]).collect();
        check(unsafe { (vtable::<FileDialog>(dialog).set_file_name)(dialog, units.as_ptr()) })
    }

    fn redirect(&self, dialog: Interface, name: &OsStr) -> io::Result<()> {
        let window = dialog_window(dialog)?;
        Self::set_name(dialog, name)?;
        if unsafe {
            PostMessageW(
                window,
                WM_COMMAND,
                IDOK as usize,
                GetDlgItem(window, IDOK) as isize,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        self.provisional_overwrite.set(false);
        Ok(())
    }
}

struct Subscription<'a> {
    dialog: &'a Com<FileDialog>,
    cookie: u32,
}

impl<'a> Subscription<'a> {
    fn new(dialog: &'a Com<FileDialog>, events: &Com<EventTable>) -> io::Result<Self> {
        let mut cookie = 0;
        check(unsafe { (dialog.table().advise)(dialog.ptr(), events.ptr(), &mut cookie) })?;
        Ok(Self { dialog, cookie })
    }
}

impl Drop for Subscription<'_> {
    fn drop(&mut self) {
        unsafe { (self.dialog.table().unadvise)(self.dialog.ptr(), self.cookie) };
    }
}

static EVENTS: EventTable = EventTable {
    unknown: Unknown {
        query,
        add_ref,
        release,
    },
    file_ok,
    folder_changing,
    folder_change: ignore,
    selection_change: ignore,
    share_violation: default_response,
    type_change,
    overwrite,
};

static CONTROL_EVENTS: ControlEventTable = ControlEventTable {
    unknown: Unknown {
        query: control_query,
        add_ref: control_add_ref,
        release: control_release,
    },
    item_selected: ignore_item,
    button_clicked: ignore_control,
    check_toggled: toggle_extension,
    control_activating: ignore_control,
};

fn same_guid(left: &GUID, right: &GUID) -> bool {
    (left.data1, left.data2, left.data3, left.data4)
        == (right.data1, right.data2, right.data3, right.data4)
}

unsafe extern "system" fn query(this: Interface, iid: *const GUID, out: Out) -> HRESULT {
    if iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    let iid = unsafe { &*iid };
    let event = unsafe { &*this.cast::<FolderEvents>() };
    if same_guid(iid, &IID_IUnknown) || same_guid(iid, &IID_EVENTS) {
        unsafe {
            out.write(this);
            add_ref(this);
        }
        S_OK
    } else if same_guid(iid, &IID_CONTROL_EVENTS) && event.save.is_some() {
        unsafe {
            out.write((&raw const event.controls).cast_mut().cast());
            add_ref(this);
        }
        S_OK
    } else {
        unsafe { out.write(null_mut()) };
        E_NOINTERFACE
    }
}

unsafe extern "system" fn control_query(this: Interface, iid: *const GUID, out: Out) -> HRESULT {
    let controls = unsafe { &*this.cast::<ControlEvents>() };
    unsafe { query(controls.owner.cast(), iid, out) }
}

unsafe extern "system" fn control_add_ref(this: Interface) -> u32 {
    let controls = unsafe { &*this.cast::<ControlEvents>() };
    unsafe { add_ref(controls.owner.cast()) }
}

unsafe extern "system" fn control_release(this: Interface) -> u32 {
    let controls = unsafe { &*this.cast::<ControlEvents>() };
    unsafe { release(controls.owner.cast()) }
}

unsafe extern "system" fn ignore_control(_: Interface, _: Interface, _: u32) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn ignore_item(_: Interface, _: Interface, _: u32, _: u32) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn toggle_extension(
    this: Interface,
    _: Interface,
    control: u32,
    checked: i32,
) -> HRESULT {
    if control != APPEND_EXTENSION {
        return E_NOTIMPL;
    }
    let controls = unsafe { &*this.cast::<ControlEvents>() };
    let event = unsafe { &*controls.owner };
    let Some(save) = &event.save else {
        return E_NOTIMPL;
    };
    let index = if checked == 0 {
        1
    } else {
        save.language_type.get()
    };
    if index == save.selected.get() {
        return S_OK;
    }
    let status =
        unsafe { (vtable::<FileDialog>(save.dialog).set_file_type_index)(save.dialog, index) };
    if status >= 0 {
        save.change_type(index);
    }
    status
}

unsafe extern "system" fn add_ref(this: Interface) -> u32 {
    let event = unsafe { &*this.cast::<FolderEvents>() };
    let refs = event.refs.get() + 1;
    event.refs.set(refs);
    refs
}

unsafe extern "system" fn release(this: Interface) -> u32 {
    let event = unsafe { &*this.cast::<FolderEvents>() };
    let refs = event.refs.get() - 1;
    if refs == 0 {
        unsafe { drop(Box::from_raw(this.cast::<FolderEvents>())) };
    } else {
        event.refs.set(refs);
    }
    refs
}

unsafe extern "system" fn file_ok(this: Interface, dialog: Interface) -> HRESULT {
    let event = unsafe { &*this.cast::<FolderEvents>() };
    if let Some(save) = &event.save {
        match save.replacement(dialog) {
            Ok(Some(name)) => {
                // Veto the provisional name. The next submission validates
                // and confirms the actual destination through the shell.
                if let Err(error) = save.redirect(dialog, &name) {
                    eprintln!("NoteX: could not append the save extension: {error}");
                }
                return S_FALSE;
            }
            Ok(None) if !save.provisional_overwrite.replace(false) => {}
            _ => return S_FALSE,
        }
    }
    if let Some(targets) = &event.targets
        && let Err(error) = targets.approve(dialog)
    {
        report_save_error(dialog, &error);
        return S_FALSE;
    }
    if event.remember
        && let Ok(folder) = Com::<ShellItem>::create(|out| unsafe {
            (vtable::<FileDialog>(dialog).get_folder)(dialog, out)
        })
    {
        unsafe { folder_changing(this, dialog, folder.ptr()) };
    }
    S_OK
}

unsafe extern "system" fn folder_changing(
    this: Interface,
    _: Interface,
    folder: Interface,
) -> HRESULT {
    let event = unsafe { &*this.cast::<FolderEvents>() };
    if event.remember
        && let Ok(path) = item_path(folder)
        && let Ok(mut last) = event.last.try_borrow_mut()
    {
        *last = Some(path);
    }
    S_OK
}

unsafe extern "system" fn type_change(this: Interface, dialog: Interface) -> HRESULT {
    let event = unsafe { &*this.cast::<FolderEvents>() };
    if let Some(save) = &event.save
        && let Ok(index) = SaveEvents::type_index(dialog)
    {
        save.change_type(index);
    }
    S_OK
}

unsafe extern "system" fn overwrite(
    this: Interface,
    dialog: Interface,
    item: Interface,
    response: *mut i32,
) -> HRESULT {
    if response.is_null() {
        return E_POINTER;
    }
    let event = unsafe { &*this.cast::<FolderEvents>() };
    let provisional = event.save.as_ref().is_some_and(|save| {
        let provisional = matches!(save.replacement(dialog), Ok(Some(_)));
        save.provisional_overwrite.set(provisional);
        provisional
    });
    let mut answer = OVERWRITE_DEFAULT;
    if let Some(targets) = &event.targets {
        targets.pending.take();
        if provisional {
            answer = OVERWRITE_ACCEPT;
        } else {
            let capture = item_path(item).and_then(|path| {
                let approval = SaveTarget::capture(&path)?;
                Ok((path, approval))
            });
            match capture {
                Ok((path, approval)) if !approval.is_vacant() => {
                    targets.pending.replace(Some((path, approval)));
                }
                Ok(_) => {
                    report_save_error(
                        dialog,
                        &io::Error::other(
                            "The destination disappeared while choosing its name. Select Save again.",
                        ),
                    );
                    answer = OVERWRITE_REFUSE;
                }
                Err(error) => {
                    report_save_error(dialog, &error);
                    answer = OVERWRITE_REFUSE;
                }
            }
        }
    }
    unsafe { response.write(answer) };
    S_OK
}

unsafe extern "system" fn ignore(_: Interface, _: Interface) -> HRESULT {
    0
}

unsafe extern "system" fn default_response(
    _: Interface,
    _: Interface,
    _: Interface,
    response: *mut i32,
) -> HRESULT {
    if !response.is_null() {
        unsafe { response.write(0) };
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffix_only_uses_the_filename_component() {
        let apply = |name, replace| with_suffix(OsStr::new(name), ".cpp", replace);
        assert_eq!(
            apply(r"C:\parent.dir\name", false),
            Some(r"C:\parent.dir\name.cpp".into())
        );
        assert_eq!(apply("other.custom", false), None);
        assert_eq!(apply(".dotfile", false), None);
        assert_eq!(apply("name.", false), None);
        assert_eq!(apply("name:stream", false), None);
        assert_eq!(apply(r#""explicit""#, false), None);
        assert_eq!(apply("filename.txt", true), Some("filename.cpp".into()));
        assert_eq!(apply(".dotfile", true), None);
    }
}
