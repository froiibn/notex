use std::ffi::{CStr, OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{
    ERROR_BAD_EXE_FORMAT, ERROR_EXE_MACHINE_TYPE_MISMATCH, FreeLibrary, HMODULE, HWND, LPARAM,
    LRESULT, WPARAM,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_SHARE_READ,
};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
    LoadLibraryExW,
};
use windows_sys::Win32::UI::Controls::NMHDR;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ACCEL, FALT, FCONTROL, FSHIFT, FVIRTKEY, WM_COMMAND, WM_USER,
};

use crate::plugin_lexer::{self, ExternalLexer};

/// NoteX does not offer plugins yet. While this is false no plugin DLL is
/// loaded, and the menu, Plugin Admin and the command-line options are off.
pub const PLUGINS_SUPPORTED: bool = false;

// The Win32 message numbers and C structures match Notepad_plus_msgs.h and
// PluginInterface.h. The plugin command range comes from resource.h.
const NPPMSG: u32 = WM_USER + 1000;
const RUNCOMMAND_USER: u32 = WM_USER + 3000;
pub const NPPM_GETCURRENTSCINTILLA: u32 = NPPMSG + 4;
pub const NPPM_GETNBOPENFILES: u32 = NPPMSG + 7;
pub const NPPM_GETCURRENTDOCINDEX: u32 = NPPMSG + 23;
pub const NPPM_GETMENUHANDLE: u32 = NPPMSG + 25;
pub const NPPM_MSGTOPLUGIN: u32 = NPPMSG + 47;
pub const NPPM_MENUCOMMAND: u32 = NPPMSG + 48;
pub const NPPM_GETPOSFROMBUFFERID: u32 = NPPMSG + 57;
pub const NPPM_GETFULLPATHFROMBUFFERID: u32 = NPPMSG + 58;
pub const NPPM_GETBUFFERIDFROMPOS: u32 = NPPMSG + 59;
pub const NPPM_GETCURRENTBUFFERID: u32 = NPPMSG + 60;
pub const NPPM_GETBUFFERLANGTYPE: u32 = NPPMSG + 64;
pub const NPPM_GETBUFFERENCODING: u32 = NPPMSG + 66;
pub const NPPM_GETBUFFERFORMAT: u32 = NPPMSG + 68;
pub const NPPM_DOOPEN: u32 = NPPMSG + 77;
pub const NPPM_GETCURRENTVIEW: u32 = NPPMSG + 88;
pub const NPPM_GETFULLCURRENTPATH: u32 = RUNCOMMAND_USER + 1;
pub const NPPM_GETCURRENTDIRECTORY: u32 = RUNCOMMAND_USER + 2;
pub const NPPM_GETFILENAME: u32 = RUNCOMMAND_USER + 3;
pub const NPPM_GETCURRENTLINE: u32 = RUNCOMMAND_USER + 8;
pub const NPPM_GETCURRENTWORD: u32 = RUNCOMMAND_USER + 6;
pub const NPPM_GETCURRENTLINESTR: u32 = RUNCOMMAND_USER + 12;
pub const NPPM_GETCURRENTCOLUMN: u32 = RUNCOMMAND_USER + 9;
pub const NPPM_GETTABCOLORID: u32 = NPPMSG + 114;

pub const NPPN_READY: u32 = 1001;
pub const NPPN_FILEBEFORECLOSE: u32 = 1003;
pub const NPPN_FILEOPENED: u32 = 1004;
pub const NPPN_FILECLOSED: u32 = 1005;
pub const NPPN_FILEBEFOREOPEN: u32 = 1006;
pub const NPPN_FILEBEFORESAVE: u32 = 1007;
pub const NPPN_FILESAVED: u32 = 1008;
pub const NPPN_SHUTDOWN: u32 = 1009;
pub const NPPN_TBMODIFICATION: u32 = 1002;
pub const NPPN_SNAPSHOTDIRTYFILELOADED: u32 = 1018;
pub const NPPN_BEFORESHUTDOWN: u32 = 1019;
pub const NPPN_CANCELSHUTDOWN: u32 = 1020;
pub const NPPN_BUFFERACTIVATED: u32 = 1010;
pub const NPPN_LANGCHANGED: u32 = 1011;
pub const NPPN_WORDSTYLESUPDATED: u32 = 1012;
pub const NPPN_SHORTCUTREMAPPED: u32 = 1013;
pub const NPPN_FILEBEFORELOAD: u32 = 1014;
pub const NPPN_FILELOADFAILED: u32 = 1015;
pub const NPPN_READONLYCHANGED: u32 = 1016;
pub const NPPN_DOCORDERCHANGED: u32 = 1017;
pub const NPPN_FILEBEFORERENAME: u32 = 1021;
pub const NPPN_FILERENAMECANCEL: u32 = 1022;
pub const NPPN_FILERENAMED: u32 = 1023;
pub const NPPN_FILEBEFOREDELETE: u32 = 1024;
pub const NPPN_FILEDELETEFAILED: u32 = 1025;
pub const NPPN_FILEDELETED: u32 = 1026;
pub const NPPN_DARKMODECHANGED: u32 = 1027;
pub const NPPN_CMDLINEPLUGINMSG: u32 = 1028;
pub const NPPN_EXTERNALLEXERBUFFER: u32 = 1029;
pub const NPPN_GLOBALMODIFIED: u32 = 1030;
pub const NPPN_TOOLBARICONSETCHANGED: u32 = 1032;

pub struct PluginEvent {
    code: u32,
    id: usize,
    source: Option<usize>,
    shortcut: Option<ShortcutKey>,
}

impl PluginEvent {
    pub const fn window(code: u32, id: usize) -> Self {
        Self {
            code,
            id,
            source: None,
            shortcut: None,
        }
    }

    pub const fn source(code: u32, id: usize, source: usize) -> Self {
        Self {
            code,
            id,
            source: Some(source),
            shortcut: None,
        }
    }

    pub const fn shortcut(id: u16, shortcut: ShortcutKey) -> Self {
        Self {
            code: NPPN_SHORTCUTREMAPPED,
            id: id as usize,
            source: None,
            shortcut: Some(shortcut),
        }
    }
}

pub struct ScintillaNotice {
    snapshot: ScNotification,
    text: Vec<u8>,
}

impl ScintillaNotice {
    /// # Safety
    ///
    /// `lparam` identifies a live Scintilla notification from this GUI thread.
    pub unsafe fn capture(lparam: LPARAM) -> Option<Self> {
        let source = lparam as *const ScNotification;
        if source.is_null() || !source.is_aligned() {
            return None;
        }
        let mut snapshot = unsafe { source.read() };
        let mut text = Vec::new();
        if !snapshot.text.is_null() {
            if snapshot.header.code == SCN_MODIFIED {
                let length = usize::try_from(snapshot.length).unwrap_or(0);
                text.extend_from_slice(unsafe {
                    std::slice::from_raw_parts(snapshot.text.cast::<u8>(), length)
                });
                text.push(0);
            } else {
                text.extend_from_slice(
                    unsafe { CStr::from_ptr(snapshot.text) }.to_bytes_with_nul(),
                );
            }
            snapshot.text = std::ptr::null();
        }
        Some(Self { snapshot, text })
    }
}

const FIRST_COMMAND: u16 = 22000;
const COMMAND_LIMIT: usize = 1000;
const MENU_LABEL_LEN: usize = 64;
const MAX_NAME_LEN: usize = 1024;
const SCN_MODIFIED: u32 = 2008;

type PluginCommand = unsafe extern "C" fn();
type RawExport = unsafe extern "system" fn() -> isize;
type IsUnicode = unsafe extern "C" fn() -> i32;
type SetInfo = unsafe extern "C" fn(NppData);
type GetName = unsafe extern "C" fn() -> *const u16;
type GetFuncsArray = unsafe extern "C" fn(*mut i32) -> *mut FuncItem;
type BeNotified = unsafe extern "C" fn(*mut ScNotification);
type MessageProc = unsafe extern "C" fn(u32, WPARAM, LPARAM) -> LRESULT;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NppData {
    pub npp: HWND,
    pub scintilla_main: HWND,
    pub scintilla_second: HWND,
}

#[repr(C)]
struct FuncItem {
    name: [u16; MENU_LABEL_LEN],
    function: Option<PluginCommand>,
    command_id: i32,
    initially_checked: u8,
    shortcut: *const ShortcutKey,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub struct ShortcutKey {
    ctrl: u8,
    alt: u8,
    shift: u8,
    key: u8,
}

// The plugin ABI of PluginInterface.h on 64-bit Windows.
const _: () = assert!(size_of::<NppData>() == 24 && size_of::<FuncItem>() == 152 && size_of::<ShortcutKey>() == 4);

impl ShortcutKey {
    pub fn from_accelerator(accelerator: ACCEL) -> Option<Self> {
        Some(Self {
            ctrl: u8::from(accelerator.fVirt & FCONTROL != 0),
            alt: u8::from(accelerator.fVirt & FALT != 0),
            shift: u8::from(accelerator.fVirt & FSHIFT != 0),
            key: u8::try_from(accelerator.key).ok()?,
        })
    }

    fn accelerator(self, command: u16) -> Option<ACCEL> {
        if self.key == 0 {
            return None;
        }
        let mut flags = FVIRTKEY;
        if self.ctrl != 0 {
            flags |= FCONTROL;
        }
        if self.alt != 0 {
            flags |= FALT;
        }
        if self.shift != 0 {
            flags |= FSHIFT;
        }
        Some(ACCEL {
            fVirt: flags,
            key: u16::from(self.key),
            cmd: command,
        })
    }
}

// This is the full SCNotification in Scintilla.h. Plugin events populate
// only the notification header; the remaining fields are initialized to zero.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct ScNotification {
    header: NMHDR,
    pub(crate) position: isize,
    ch: i32,
    pub(crate) modifiers: i32,
    pub(crate) modification_type: i32,
    text: *const i8,
    pub(crate) length: isize,
    lines_added: isize,
    message: i32,
    wparam: usize,
    lparam: isize,
    line: isize,
    fold_level_now: i32,
    fold_level_prev: i32,
    pub(crate) margin: i32,
    list_type: i32,
    x: i32,
    y: i32,
    token: i32,
    annotation_lines_added: isize,
    pub(crate) updated: i32,
    list_completion_method: i32,
    character_source: i32,
}

pub enum MenuItem {
    Command {
        id: u16,
        label: Vec<u16>,
        checked: bool,
    },
    Separator,
}

struct Module(HMODULE);

impl Module {
    /// The caller has authorized this DLL to execute in the process.
    unsafe fn load(path: &Path) -> io::Result<Self> {
        let filename: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let module = unsafe {
            LoadLibraryExW(
                filename.as_ptr(),
                null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
            )
        };
        if module.is_null() {
            let error = io::Error::last_os_error();
            return Err(explain_bad_image(path, error));
        }
        Ok(Self(module))
    }

    fn export(&self, name: &CStr) -> io::Result<RawExport> {
        unsafe { GetProcAddress(self.0, name.as_ptr().cast()) }.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Missing plugin export {}", name.to_string_lossy()),
            )
        })
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        unsafe { FreeLibrary(self.0) };
    }
}

struct Plugin {
    path: PathBuf,
    module_name: OsString,
    name: Vec<u16>,
    menu: Vec<MenuItem>,
    notify: BeNotified,
    message: MessageProc,
    _module: Module,
    _installed_file: Option<File>,
}

struct Command {
    function: PluginCommand,
    default_shortcut: Option<ShortcutKey>,
}

pub struct PluginShortcut {
    pub id: u16,
    pub label: String,
    pub module: Vec<u16>,
    pub internal_id: u16,
}

#[derive(Default)]
pub struct Plugins {
    external_lexers: Vec<ExternalLexer>,
    loaded: Vec<Plugin>,
    commands: Vec<Command>,
    // setInfo can create native windows before getFuncsArray is validated.
    rejected: Vec<(Module, Option<File>)>,
}

/// The installer's ownership record. A copy with this file beside it lives where
/// only administrators can write.
const INSTALL_RECORD: &str = ".notex-install.json";

/// The folder that holds `plugins` for this executable. An installed copy keeps
/// each user's plugins in the local profile, because ordinary users cannot write
/// beside it. A portable or development copy keeps them beside the executable.
pub fn plugin_base(executable: &Path) -> io::Result<PathBuf> {
    plugin_base_with(executable, crate::identity::profile_anchor)
}

fn plugin_base_with(
    executable: &Path,
    profile: impl FnOnce() -> Option<PathBuf>,
) -> io::Result<PathBuf> {
    let install = executable.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Executable has no parent folder",
        )
    })?;
    if !install.join(INSTALL_RECORD).is_file() {
        return Ok(install.to_path_buf());
    }
    let profile = profile().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "No profile folder is available for plugins",
        )
    })?;
    std::path::absolute(profile)
}

impl Plugins {
    pub fn is_empty(&self) -> bool {
        self.loaded.is_empty()
    }

    /// Scan `plugins/Name/Name.dll` under [`plugin_base`].
    /// Callers must get the user's opt-in before loading any candidates.
    pub fn discover_installed(executable: &Path) -> io::Result<Vec<PathBuf>> {
        // Plugin Admin compares these paths with its own canonical root.
        let install_dir = match plugin_base(&executable.canonicalize()?)?.canonicalize() {
            Ok(base) => base,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let root = install_dir.join("plugins");
        let _root = match open_plain_directory(&root) {
            Ok(root) => root,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut candidates = Vec::new();
        for entry in fs::read_dir(&root)?.flatten() {
            let path = entry.path();
            let Some(dll_name) = installed_dll_name(&path) else {
                continue;
            };
            let Ok(_directory) = open_plain_directory(&path) else {
                continue;
            };
            let dll = path.join(dll_name);
            match fs::symlink_metadata(&dll) {
                Ok(info) if info.is_file() && !is_reparse_point(&info) => candidates.push(dll),
                Err(error) if error.kind() != io::ErrorKind::NotFound => candidates.push(dll),
                _ => {}
            }
        }
        candidates.sort_unstable();
        Ok(candidates)
    }

    /// # Safety
    ///
    /// The path must come from discovery for this installation and the user
    /// must trust the installation's plugins and their dependencies to execute
    /// in this process. The same ABI and GUI-thread requirements as `load` apply.
    pub unsafe fn load_installed(&mut self, path: &Path, data: NppData) -> io::Result<()> {
        let (root, directory) = path
            .parent()
            .and_then(|directory| directory.parent().map(|root| (root, directory)))
            .filter(|(root, _)| root.file_name().is_some_and(|name| name == "plugins"))
            .filter(|(_, directory)| {
                installed_dll_name(directory)
                    .zip(path.file_name())
                    .is_some_and(|(expected, actual)| expected.eq_ignore_ascii_case(actual))
            })
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "Invalid installed plugin path")
            })?;
        // Keep these handles open through loading. Excluding write and delete
        // sharing prevents changing or swapping these path components in use.
        let _root = open_plain_directory(root)?;
        let _directory = open_plain_directory(directory)?;
        let dll = open_plain_path(path, false)?;
        unsafe { self.load_file(path.canonicalize()?, data, Some(dll)) }
    }

    /// # Safety
    ///
    /// Only load a trusted editor plugin DLL. Loading executes DLL code, and the
    /// DLL must implement the C ABI with valid callbacks and backing storage.
    /// Invoke this and the callbacks on the main window's GUI thread while
    /// `data`'s main window and editor handles are live.
    pub unsafe fn load(&mut self, path: &Path, data: NppData) -> io::Result<()> {
        let path = path.canonicalize()?;
        let installed_file = if looks_installed(&path) {
            Some(open_plain_path(&path, false)?)
        } else {
            None
        };
        unsafe { self.load_file(path, data, installed_file) }
    }

    unsafe fn load_file(
        &mut self,
        path: PathBuf,
        data: NppData,
        installed_file: Option<File>,
    ) -> io::Result<()> {
        if !PLUGINS_SUPPORTED {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "NoteX does not support plugins",
            ));
        }
        let module_name = path.file_name().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "Plugin path has no DLL name")
        })?;
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Expected a plugin DLL",
            ));
        }
        if self.loaded.iter().any(|plugin| plugin.path == path) {
            return Ok(());
        }
        if installed_file.is_some()
            && (crate::plugin_admin::update_pending(&path)
                || crate::plugin_admin::removal_pending(&path))
        {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "A pending installation change must finish before this plugin can be loaded",
            ));
        }
        if self
            .loaded
            .iter()
            .any(|plugin| plugin.module_name.eq_ignore_ascii_case(module_name))
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "A plugin DLL with this name is already loaded",
            ));
        }
        let module_name = module_name.to_os_string();
        let module = unsafe { Module::load(&path)? };

        // GetProcAddress returns an erased type. Each symbol is cast to its
        // matching __cdecl declaration in PluginInterface.h.
        let (is_unicode, set_info, get_name, get_functions, notify, message) = unsafe {
            (
                std::mem::transmute::<RawExport, IsUnicode>(module.export(c"isUnicode")?),
                std::mem::transmute::<RawExport, SetInfo>(module.export(c"setInfo")?),
                std::mem::transmute::<RawExport, GetName>(module.export(c"getName")?),
                std::mem::transmute::<RawExport, GetFuncsArray>(module.export(c"getFuncsArray")?),
                std::mem::transmute::<RawExport, BeNotified>(module.export(c"beNotified")?),
                std::mem::transmute::<RawExport, MessageProc>(module.export(c"messageProc")?),
            )
        };
        let mut unicode = 0;
        if unsafe { crate::plugin_ffi::notex_plugin_unicode(is_unicode as *const _, &mut unicode) } == 0 {
            return Err(io::Error::other("Plugin isUnicode raised a native exception"));
        }
        if unicode == 0 {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "ANSI plugins are unsupported",
            ));
        }
        let mut raw_name = std::ptr::null();
        if unsafe { crate::plugin_ffi::notex_plugin_name(get_name as *const _, &mut raw_name) } == 0 {
            return Err(io::Error::other("Plugin getName raised a native exception"));
        }
        let mut name = unsafe { read_name(raw_name) }
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Invalid plugin name"))?;
        name.push(0);
        if unsafe { crate::plugin_ffi::notex_plugin_info(set_info as *const _, data) } == 0 {
            send_notification(notify, data.npp, NPPN_SHUTDOWN, 0);
            self.rejected.push((module, installed_file));
            return Err(io::Error::other("Plugin setInfo raised a native exception"));
        }

        let mut count = 0;
        let mut raw_functions = null_mut();
        let completed = unsafe { crate::plugin_ffi::notex_plugin_functions(get_functions as *const _, &mut count, &mut raw_functions) };
        let functions = raw_functions.cast::<FuncItem>();
        if completed == 0 || functions.is_null()
            || !functions.is_aligned()
            || count <= 0
            || count as usize > COMMAND_LIMIT
        {
            send_notification(notify, data.npp, NPPN_SHUTDOWN, 0);
            self.rejected.push((module, installed_file));
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid plugin function array",
            ));
        }
        // The plugin owns the writable array for its lifetime. Save command
        // IDs there as expected by plugins, then keep only our own copies.
        let functions = unsafe { std::slice::from_raw_parts_mut(functions, count as usize) };
        let num_commands = functions
            .iter()
            .filter(|item| item.function.is_some())
            .count();
        if self.commands.len() + num_commands > COMMAND_LIMIT {
            send_notification(notify, data.npp, NPPN_SHUTDOWN, 0);
            self.rejected.push((module, installed_file));
            return Err(io::Error::other("Plugin menu command limit reached"));
        }
        let lexers = match unsafe { plugin_lexer::register(module.0, &path, &self.external_lexers) }
        {
            Ok(lexers) => lexers,
            Err(error) => {
                send_notification(notify, data.npp, NPPN_SHUTDOWN, 0);
                self.rejected.push((module, installed_file));
                return Err(error);
            }
        };
        let menu = functions
            .iter_mut()
            .map(|item| {
                let Some(function) = item.function else {
                    return MenuItem::Separator;
                };
                let id = FIRST_COMMAND + self.commands.len() as u16;
                item.command_id = i32::from(id);
                self.commands.push(Command {
                    function,
                    default_shortcut: unsafe { item.shortcut.as_ref() }.copied(),
                });
                let label = item
                    .name
                    .iter()
                    .copied()
                    .take_while(|&ch| ch != 0)
                    .chain([0])
                    .collect();
                MenuItem::Command {
                    id,
                    label,
                    checked: item.initially_checked != 0,
                }
            })
            .collect();

        self.loaded.push(Plugin {
            path,
            module_name,
            name,
            menu,
            notify,
            message,
            _module: module,
            _installed_file: installed_file,
        });
        self.external_lexers.extend(lexers);
        Ok(())
    }

    pub fn external_lexers(&self) -> &[ExternalLexer] {
        &self.external_lexers
    }

    pub fn loaded_paths(&self) -> impl Iterator<Item = &Path> {
        self.loaded.iter().map(|plugin| plugin.path.as_path())
    }

    pub fn menus(&self) -> impl Iterator<Item = (&[u16], &[MenuItem])> {
        self.loaded
            .iter()
            .map(|plugin| (plugin.name.as_slice(), plugin.menu.as_slice()))
    }

    pub fn dispatch(&self, id: u16) -> bool {
        let Some(index) = id.checked_sub(FIRST_COMMAND) else {
            return false;
        };
        let Some(command) = self.commands.get(usize::from(index)) else {
            return false;
        };
        unsafe { crate::plugin_ffi::notex_plugin_command(command.function as *const _) };
        true
    }

    pub fn dock_command(&self, module: &str, index: i32) -> Option<u16> {
        let plugin = self
            .loaded
            .iter()
            .find(|plugin| plugin.module_name.eq_ignore_ascii_case(OsStr::new(module)))?;
        match plugin.menu.get(usize::try_from(index).ok()?)? {
            MenuItem::Command { id, .. } => Some(*id),
            MenuItem::Separator => None,
        }
    }

    pub fn install_shortcuts(&self, accelerators: &mut Vec<ACCEL>) {
        const KEY_FLAGS: u8 = FVIRTKEY | FALT | FCONTROL | FSHIFT;
        for (index, command) in self.commands.iter().enumerate() {
            let Some(accelerator) = command
                .default_shortcut
                .and_then(|key| key.accelerator(FIRST_COMMAND + index as u16))
            else {
                continue;
            };
            if accelerators.iter().any(|existing| {
                existing.key == accelerator.key && (existing.fVirt & KEY_FLAGS) == accelerator.fVirt
            }) {
                continue;
            }
            accelerators.push(accelerator);
        }
    }

    pub fn shortcut_commands(&self) -> Vec<PluginShortcut> {
        let name = |label: &[u16]| {
            let end = label
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(label.len());
            String::from_utf16_lossy(&label[..end])
        };
        self.loaded
            .iter()
            .flat_map(|plugin| {
                let module: Vec<_> = plugin.module_name.encode_wide().collect();
                let plugin_name = name(&plugin.name);
                plugin
                    .menu
                    .iter()
                    .enumerate()
                    .filter_map(move |(index, item)| {
                        let MenuItem::Command { id, label, .. } = item else {
                            return None;
                        };
                        Some(PluginShortcut {
                            id: *id,
                            label: format!("{plugin_name} > {}", name(label)),
                            module: module.clone(),
                            internal_id: index as u16,
                        })
                    })
            })
            .collect()
    }

    pub fn relay_command(&self, wparam: WPARAM, lparam: LPARAM) {
        for plugin in &self.loaded {
            unsafe { crate::plugin_ffi::notex_plugin_message(plugin.message as *const _, WM_COMMAND, wparam, lparam) };
        }
    }

    pub fn notify(&self, source: HWND, code: u32, id_from: usize) {
        for plugin in &self.loaded {
            send_notification(plugin.notify, source, code, id_from);
        }
    }

    pub fn notify_startup_message(&self, source: HWND, message: &std::ffi::OsStr) {
        use std::os::windows::ffi::OsStrExt;
        let wide: Vec<_> = message.encode_wide().chain([0]).collect();
        self.notify(source, NPPN_CMDLINEPLUGINMSG, wide.as_ptr() as usize);
    }

    pub fn notify_queued(&self, window: HWND, events: Vec<PluginEvent>) {
        for event in events {
            if let Some(shortcut) = event.shortcut {
                for plugin in &self.loaded {
                    let mut key = shortcut;
                    send_notification(plugin.notify, (&raw mut key).cast(), event.code, event.id);
                }
                continue;
            }
            let source = event
                .source
                .map_or(window, std::ptr::without_provenance_mut);
            self.notify(source, event.code, event.id);
        }
    }

    pub fn notify_scintilla(&self, notice: ScintillaNotice) {
        for plugin in &self.loaded {
            let mut notification = notice.snapshot;
            if !notice.text.is_empty() {
                notification.text = notice.text.as_ptr().cast();
            }
            unsafe { crate::plugin_ffi::notex_plugin_notify(plugin.notify as *const _, (&raw mut notification).cast()) };
        }
    }

    /// # Safety
    ///
    /// `destination` must address a readable, NUL-terminated UTF-16 DLL name.
    /// `communication` must be valid for the destination plugin's callback.
    pub unsafe fn relay_to(&self, destination: WPARAM, communication: LPARAM) -> bool {
        if communication == 0 { return false; }
        let Some(module_name) = (unsafe { read_name(destination as *const u16) }) else {
            return false;
        };
        let module_name = OsString::from_wide(&module_name);
        let Some(plugin) = self.loaded.iter().find(|plugin| {
            plugin
                .module_name
                .eq_ignore_ascii_case(OsStr::new(&module_name))
        }) else {
            return false;
        };
        // Match the original: finding a recipient succeeds independently of
        // messageProc's return value (and of a contained callback exception).
        unsafe { crate::plugin_ffi::notex_plugin_message(plugin.message as *const _, NPPM_MSGTOPLUGIN, destination, communication) };
        true
    }
}

fn looks_installed(path: &Path) -> bool {
    path.parent()
        .filter(|directory| {
            directory.parent().is_some_and(|root| {
                root.file_name()
                    .is_some_and(|name| name.eq_ignore_ascii_case("plugins"))
            })
        })
        .and_then(installed_dll_name)
        .zip(path.file_name())
        .is_some_and(|(expected, actual)| expected.eq_ignore_ascii_case(actual))
}

fn installed_dll_name(directory: &Path) -> Option<OsString> {
    let name = directory.file_name()?;
    if name.eq_ignore_ascii_case("config") || name.eq_ignore_ascii_case("disabled") {
        return None;
    }
    let mut dll_name = name.to_os_string();
    dll_name.push(".dll");
    Some(dll_name)
}

fn open_plain_directory(path: &Path) -> io::Result<File> {
    open_plain_path(path, true)
}

pub(crate) fn open_plain_path(path: &Path, directory: bool) -> io::Result<File> {
    let mut flags = FILE_FLAG_OPEN_REPARSE_POINT;
    if directory {
        flags |= FILE_FLAG_BACKUP_SEMANTICS;
    }
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(flags)
        .open(path)?;
    let info = file.metadata()?;
    if is_reparse_point(&info) || (directory && !info.is_dir()) || (!directory && !info.is_file()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Installed plugins require ordinary files and folders",
        ));
    }
    Ok(file)
}

fn is_reparse_point(info: &fs::Metadata) -> bool {
    info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn explain_bad_image(path: &Path, error: io::Error) -> io::Error {
    if !matches!(
        error.raw_os_error().map(|code| code as u32),
        Some(ERROR_BAD_EXE_FORMAT | ERROR_EXE_MACHINE_TYPE_MISMATCH)
    ) {
        return error;
    }
    let Ok(machine) = File::open(path).and_then(|mut file| pe_machine(&mut file)) else {
        return error;
    };
    let (host_machine, host_name) = if cfg!(target_arch = "x86") {
        (0x014c, "x86")
    } else if cfg!(target_arch = "x86_64") {
        (0x8664, "x64")
    } else if cfg!(target_arch = "aarch64") {
        (0xaa64, "ARM64")
    } else {
        return error;
    };
    if machine == host_machine {
        return error;
    }
    let image_name = match machine {
        0x014c => "x86",
        0x8664 => "x64",
        0xaa64 => "ARM64",
        _ => return error,
    };
    io::Error::new(
        io::ErrorKind::Unsupported,
        format!("Windows rejected this {image_name} DLL. NoteX runs as {host_name}."),
    )
}

pub(crate) fn pe_machine(file: &mut File) -> io::Result<u16> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "Invalid PE header");
    file.seek(SeekFrom::Start(0))?;
    let mut dos = [0; 64];
    file.read_exact(&mut dos)?;
    let offset = u32::from_le_bytes(dos[60..64].try_into().unwrap());
    if !dos.starts_with(b"MZ") || offset < dos.len() as u32 {
        return Err(invalid());
    }
    file.seek(SeekFrom::Start(u64::from(offset)))?;
    let mut header = [0; 24];
    file.read_exact(&mut header)?;
    let characteristics = u16::from_le_bytes([header[22], header[23]]);
    if !header.starts_with(b"PE\0\0") || characteristics & 0x2000 == 0 {
        return Err(invalid());
    }
    let machine = u16::from_le_bytes([header[4], header[5]]);
    let sections = u16::from_le_bytes([header[6], header[7]]);
    let optional_length = u16::from_le_bytes([header[20], header[21]]);
    let mut magic = [0; 2];
    file.read_exact(&mut magic)?;
    let minimum = match (machine, u16::from_le_bytes(magic)) {
        (_, 0x10b) if !matches!(machine, 0x8664 | 0xaa64) => 96,
        (_, 0x20b) if machine != 0x014c => 112,
        _ => return Err(invalid()),
    };
    let headers_end = u64::from(offset)
        + header.len() as u64
        + u64::from(optional_length)
        + u64::from(sections) * 40;
    if !(1..=96).contains(&sections)
        || optional_length < minimum
        || headers_end > file.metadata()?.len()
    {
        return Err(invalid());
    }
    Ok(machine)
}

fn send_notification(callback: BeNotified, source: HWND, code: u32, id_from: usize) {
    let mut notification = ScNotification {
        header: NMHDR {
            hwndFrom: source,
            idFrom: id_from,
            code,
        },
        ..Default::default()
    };
    unsafe { crate::plugin_ffi::notex_plugin_notify(callback as *const _, (&raw mut notification).cast()) };
}

unsafe fn read_name(name: *const u16) -> Option<Vec<u16>> {
    if name.is_null() || !name.is_aligned() {
        return None;
    }
    let mut result = Vec::new();
    for index in 0..MAX_NAME_LEN {
        let ch = unsafe { name.add(index).read() };
        if ch == 0 {
            return (!result.is_empty()).then_some(result);
        }
        result.push(ch);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_copy_keeps_plugins_in_the_profile() {
        let root = std::env::temp_dir().join(format!("notex-plugin-base-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let install = root.join("Program Files").join("NoteX");
        let profile = root.join("profile");
        fs::create_dir_all(&install).unwrap();
        let executable = install.join("NoteX.exe");

        // A portable or development copy never consults the profile.
        let beside = plugin_base_with(&executable, || panic!("profile consulted")).unwrap();
        assert_eq!(beside, install);

        fs::write(install.join(INSTALL_RECORD), b"{}").unwrap();
        let installed = plugin_base_with(&executable, || Some(profile.clone())).unwrap();
        assert_eq!(installed, profile);
        let missing = plugin_base_with(&executable, || None).unwrap_err();
        assert_eq!(missing.kind(), io::ErrorKind::NotFound);
        fs::remove_dir_all(&root).unwrap();
    }
}
