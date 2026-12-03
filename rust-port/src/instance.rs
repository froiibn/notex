use std::ffi::{OsStr, OsString, c_void};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Component, Path, PathBuf, Prefix};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_INVALID_WINDOW_HANDLE, HANDLE, HWND, LPARAM, SetLastError, WAIT_ABANDONED,
    WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Globalization::CompareStringOrdinal;
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW, ReleaseMutex,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CharUpperBuffW, EnumWindows, GetClassNameW, GetPropW,
    GetWindowThreadProcessId, IsWindow, RemovePropW, SMTO_ABORTIFHUNG, SMTO_BLOCK,
    SMTO_ERRORONEXIT, SendMessageTimeoutW, SetPropW, WM_COPYDATA,
};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(attributes: *const c_void, initial_owner: i32, name: *const u16) -> HANDLE;
    fn RegisterApplicationRestart(arguments: *const u16, flags: u32) -> i32;
}

const COPYDATA_TAG: usize = 0x4e_54_58_31;
const VERSION: u32 = 1;
const OPEN_SESSION: u32 = 1;
const FOLDERS_AS_WORKSPACE: u32 = 2;
const READ_ONLY: u32 = 4;
const RECURSIVE: u32 = 8;
const PLUGIN_MESSAGE: u32 = 16;
const MONITOR: u32 = 32;
const USER_LANGUAGE: u32 = 64;
const ALL_FLAGS: u32 = OPEN_SESSION
    | FOLDERS_AS_WORKSPACE
    | READ_ONLY
    | RECURSIVE
    | PLUGIN_MESSAGE
    | MONITOR
    | USER_LANGUAGE;
const MAX_PAYLOAD: usize = 256 * 1024;
const MAX_FILES: usize = 4_096;
const MAX_PATH_UNITS: usize = 32_767;
const MAX_LANGUAGE: usize = 128;
const MAX_PLUGIN_MESSAGE_UNITS: usize = 32_767;
const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(2);
const DISCOVERY_RETRY: Duration = Duration::from_millis(30);
const SEND_TIMEOUT_MS: u32 = 750;
const PRESENT: HANDLE = std::ptr::without_provenance_mut(1);
const RESTART_MAX_CMD_LINE: usize = 1024;
const RESTART_NO_CRASH: u32 = 1;
const RESTART_NO_HANG: u32 = 2;
const RESTART_NO_PATCH: u32 = 4;

/// Only document-opening options and an optional plugin notification cross the
/// process boundary. Loading DLLs and selecting profiles stay process-local.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartupRequest {
    pub paths: Vec<PathBuf>,
    pub open_session: bool,
    pub folders_as_workspace: bool,
    pub read_only: bool,
    pub recursive: bool,
    pub monitor: bool,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub position: Option<usize>,
    pub language: Option<String>,
    pub user_language: Option<String>,
    pub plugin_message: Option<OsString>,
}

pub enum Delivery {
    Primary,
    Forwarded,
}

pub fn always_new_window(profile: &Path) -> bool {
    legacy_window_mode(profile) == 2
}

pub fn open_sessions_in_new_window() -> bool {
    crate::identity::profile_dir().is_some_and(|profile| legacy_window_mode(&profile) != 0)
}

pub fn launch_session_window(path: &Path) -> io::Result<()> {
    let path = std::path::absolute(path)?;
    let mut child = std::process::Command::new(std::env::current_exe()?);
    child.args(["--multi-instance", "--no-session", "-openSession"]);
    if let Some(profile) = crate::identity::profile_dir() {
        child.arg("--profile").arg(std::path::absolute(profile)?);
    }
    child.arg("--").arg(path).spawn()?;
    Ok(())
}

fn legacy_window_mode(profile: &Path) -> u8 {
    if let Ok(settings) = crate::preferences::extra::Settings::read(profile) {
        return settings.instance_mode;
    }
    crate::shortcuts_xml::read_profile(profile, "config.xml", |root| {
        for entry in root
            .children("GUIConfigs")
            .flat_map(|configs| configs.children("GUIConfig"))
        {
            if entry.attribute("name")?.as_deref() == Some("multiInst") {
                return Ok(entry
                    .number::<u8>("setting")?
                    .filter(|&value| value <= 2)
                    .unwrap_or(0));
            }
        }
        Ok(0)
    })
    .unwrap_or_default()
}

pub fn register_os_restart(startup: &crate::cli::Startup) -> io::Result<()> {
    let Some(profile) = crate::identity::profile_dir() else {
        return Ok(());
    };
    let executable = std::env::current_exe()?;
    const DISABLE: &str = "noRestartAutomatically.xml";
    if startup.no_session
        || startup.quick_print
        || profile.join(DISABLE).is_file()
        || executable
            .parent()
            .is_some_and(|parent| parent.join(DISABLE).is_file())
    {
        return Ok(());
    }
    let arguments = restart_arguments(startup, &std::path::absolute(profile)?)?;
    if arguments.len() >= RESTART_MAX_CMD_LINE {
        return Ok(());
    }
    let result = unsafe {
        RegisterApplicationRestart(
            arguments.as_ptr(),
            RESTART_NO_CRASH | RESTART_NO_HANG | RESTART_NO_PATCH,
        )
    };
    if result < 0 {
        Err(io::Error::other(format!(
            "Could not register Windows application restart (0x{:08x})",
            result.cast_unsigned()
        )))
    } else {
        Ok(())
    }
}

fn restart_arguments(startup: &crate::cli::Startup, profile: &Path) -> io::Result<Vec<u16>> {
    let mut arguments = Vec::new();
    let mut append = |value: &OsStr| {
        if !arguments.is_empty() {
            arguments.push(u16::from(b' '));
        }
        quote_argument(&mut arguments, value);
    };
    append(OsStr::new("--profile"));
    append(profile.as_os_str());
    for (enabled, flag) in [
        (startup.no_plugins, "-noPlugin"),
        (startup.read_only, "-ro"),
        (startup.recursive, "-r"),
        (startup.folders_as_workspace, "-openFoldersAsWorkspace"),
        (
            startup.session_files && startup.files.len() == 1,
            "-openSession",
        ),
        (startup.monitor, "-monitor"),
        (startup.system_tray, "-systemtray"),
        (startup.always_on_top, "-alwaysOnTop"),
        (startup.hide_tab_bars, "-notabbar"),
        (startup.forbid_saving, "-fullReadOnlySavingForbidden"),
        (
            startup.all_read_only && !startup.forbid_saving,
            "-fullReadOnly",
        ),
    ] {
        if enabled {
            append(OsStr::new(flag));
        }
    }
    for (prefix, value) in [
        ("-l", startup.language.as_deref()),
        ("-udl=", startup.user_language.as_deref()),
        ("-L", startup.locale.as_deref()),
        ("-titleAdd=", startup.title_suffix.as_deref()),
    ] {
        if let Some(value) = value {
            append(OsStr::new(&format!("{prefix}{value}")));
        }
    }
    for (prefix, value) in [
        ("-p", startup.position),
        ("-n", startup.line.map(|value| value.saturating_add(1))),
        ("-c", startup.column.map(|value| value.saturating_add(1))),
    ] {
        if let Some(value) = value {
            append(OsStr::new(&format!("{prefix}{value}")));
        }
    }
    if !startup.files.is_empty() {
        append(OsStr::new("--"));
        for path in &startup.files {
            let path = std::path::absolute(path)?;
            if !valid_file_path(&path) {
                return Err(invalid_request("Unsupported Windows restart path"));
            }
            append(path.as_os_str());
        }
    }
    arguments.push(0);
    Ok(arguments)
}

fn quote_argument(output: &mut Vec<u16>, value: &OsStr) {
    const QUOTE: u16 = b'"' as u16;
    const SLASH: u16 = b'\\' as u16;
    output.push(QUOTE);
    let mut backslashes = 0;
    for unit in value.encode_wide() {
        if unit == SLASH {
            backslashes += 1;
            continue;
        }
        let count = if unit == QUOTE {
            backslashes * 2 + 1
        } else {
            backslashes
        };
        output.extend(std::iter::repeat_n(SLASH, count));
        output.push(unit);
        backslashes = 0;
    }
    output.extend(std::iter::repeat_n(SLASH, backslashes * 2));
    output.push(QUOTE);
}

pub struct Instance {
    mutex: Handle,
    primary: bool,
    property: Vec<u16>,
    registered_window: HWND,
}

impl Instance {
    pub fn acquire(profile: &Path) -> io::Result<Self> {
        let identity = profile_identity(profile)?;
        let name: Vec<u16> = format!("Local\\notex.instance.{identity:016x}")
            .encode_utf16()
            .chain([0])
            .collect();
        let property = format!("notex.instance.{identity:016x}")
            .encode_utf16()
            .chain([0])
            .collect();
        let mutex = Handle::new(unsafe { CreateMutexW(null(), 0, name.as_ptr()) })?;
        let primary = mutex.try_own()?;
        Ok(Self {
            mutex,
            primary,
            property,
            registered_window: null_mut(),
        })
    }

    pub fn is_primary(&self) -> bool {
        self.primary
    }

    /// Register after the window can enqueue requests, before opening startup
    /// files that may be slow or prompt the user.
    pub fn register(&mut self, window: HWND) -> io::Result<()> {
        if !self.primary || !self.registered_window.is_null() || window.is_null() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid primary window registration",
            ));
        }
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(window, &mut pid) };
        if pid != unsafe { GetCurrentProcessId() } || !is_notex_window(window) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Primary window is not owned by notex",
            ));
        }
        if unsafe { SetPropW(window, self.property.as_ptr(), PRESENT) } == 0 {
            return Err(io::Error::last_os_error());
        }
        self.registered_window = window;
        Ok(())
    }

    pub fn handoff(&mut self, request: &StartupRequest) -> io::Result<Delivery> {
        if self.primary {
            return Ok(Delivery::Primary);
        }
        let executable = executable_key(&std::env::current_exe()?);
        let payload = encode(request)?;
        let deadline = Instant::now() + DISCOVERY_TIMEOUT;
        let mut rejected = false;
        loop {
            if self.mutex.try_own()? {
                self.primary = true;
                return Ok(Delivery::Primary);
            }
            let mut search = Search {
                property: &self.property,
                executable: &executable,
                candidate: None,
            };
            // The callback lives only for this synchronous enumeration.
            unsafe { EnumWindows(Some(find_primary), (&raw mut search) as LPARAM) };
            if let Some(candidate) = search.candidate {
                // Keep the validated process handle alive while rechecking its HWND.
                let mut pid = 0;
                unsafe { GetWindowThreadProcessId(candidate.window, &mut pid) };
                if pid == candidate.pid
                    && unsafe { GetPropW(candidate.window, self.property.as_ptr()) } == PRESENT
                {
                    // Retry only a definite rejection. An acknowledged request
                    // belongs to the recipient, and a timeout may still be delivered.
                    if candidate.send(&payload)? {
                        return Ok(Delivery::Forwarded);
                    }
                    rejected = true;
                }
            }
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    if rejected {
                        "The primary notex window did not queue the startup request"
                    } else {
                        "Could not find the primary notex window for this profile"
                    },
                ));
            }
            std::thread::sleep(DISCOVERY_RETRY);
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        if !self.primary {
            return;
        }
        let window = self.registered_window;
        if !window.is_null() && unsafe { IsWindow(window) } != 0 {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(window, &mut pid) };
            if pid == unsafe { GetCurrentProcessId() } {
                unsafe { RemovePropW(window, self.property.as_ptr()) };
            }
        }
        unsafe { ReleaseMutex(self.mutex.0) };
    }
}

struct Handle(HANDLE);

impl Handle {
    fn new(handle: HANDLE) -> io::Result<Self> {
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(handle))
        }
    }

    fn try_own(&self) -> io::Result<bool> {
        match unsafe { WaitForSingleObject(self.0, 0) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(true),
            WAIT_TIMEOUT => Ok(false),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

struct Candidate {
    window: HWND,
    pid: u32,
    _process: Handle,
}

impl Candidate {
    fn send(&self, payload: &[u8]) -> io::Result<bool> {
        let data = COPYDATASTRUCT {
            dwData: COPYDATA_TAG,
            cbData: payload.len() as u32,
            lpData: payload.as_ptr().cast_mut().cast(),
        };
        let mut accepted = 0;
        let sent = unsafe {
            // The new process may transfer its foreground permission, but
            // only the primary chooses whether to activate its window.
            AllowSetForegroundWindow(self.pid);
            SetLastError(0);
            SendMessageTimeoutW(
                self.window,
                WM_COPYDATA,
                0,
                (&raw const data) as LPARAM,
                SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
                SEND_TIMEOUT_MS,
                &mut accepted,
            )
        };
        if sent == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() == Some(ERROR_INVALID_WINDOW_HANDLE as i32) {
                return Ok(false);
            }
            return if error.raw_os_error() == Some(0) {
                Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "The primary notex window did not acknowledge the request",
                ))
            } else {
                Err(error)
            };
        }
        Ok(accepted != 0)
    }
}

struct Search<'a> {
    property: &'a [u16],
    executable: &'a [u16],
    candidate: Option<Candidate>,
}

unsafe extern "system" fn find_primary(window: HWND, lparam: LPARAM) -> i32 {
    let search = unsafe { &mut *(lparam as *mut Search<'_>) };
    if unsafe { GetPropW(window, search.property.as_ptr()) } != PRESENT || !is_notex_window(window)
    {
        return 1;
    }
    let mut pid = 0;
    if unsafe { GetWindowThreadProcessId(window, &mut pid) } == 0
        || pid == unsafe { GetCurrentProcessId() }
    {
        return 1;
    }
    let Ok(process) =
        Handle::new(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) })
    else {
        return 1;
    };
    let mut buffer = vec![0; MAX_PATH_UNITS + 1];
    let mut length = buffer.len() as u32;
    if unsafe { QueryFullProcessImageNameW(process.0, 0, buffer.as_mut_ptr(), &mut length) } == 0 {
        return 1;
    }
    let image = PathBuf::from(OsString::from_wide(&buffer[..length as usize]));
    let image = executable_key(&image);
    if image.len() != search.executable.len()
        || unsafe {
            CompareStringOrdinal(
                image.as_ptr(),
                image.len() as i32,
                search.executable.as_ptr(),
                search.executable.len() as i32,
                1,
            )
        } != 2
    {
        return 1;
    }
    search.candidate = Some(Candidate {
        window,
        pid,
        _process: process,
    });
    0
}

fn is_notex_window(window: HWND) -> bool {
    const CLASS: [u16; 5] = [
        b'n' as u16,
        b'o' as u16,
        b't' as u16,
        b'e' as u16,
        b'x' as u16,
    ];
    let mut class = [0; 16];
    let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) };
    length == CLASS.len() as i32 && class[..CLASS.len()] == CLASS
}

fn profile_identity(profile: &Path) -> io::Result<u64> {
    let absolute = std::path::absolute(profile)?;
    // A profile directory may not exist until the primary opens its settings.
    // Resolve the deepest existing ancestor before appending the missing suffix.
    let canonical = absolute
        .ancestors()
        .find_map(|ancestor| {
            let parent = std::fs::canonicalize(ancestor).ok()?;
            let suffix = absolute.strip_prefix(ancestor).ok()?;
            Some(if suffix.as_os_str().is_empty() {
                parent
            } else {
                parent.join(suffix)
            })
        })
        .unwrap_or(absolute);
    let mut key = path_units(canonical.as_os_str());
    if !key.is_empty() {
        unsafe { CharUpperBuffW(key.as_mut_ptr(), key.len() as u32) };
    }
    while key.last() == Some(&(b'\\' as u16)) {
        key.pop();
    }
    // FNV-1a over UTF-16LE is stable across executable builds and architectures.
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in key.into_iter().flat_map(u16::to_le_bytes) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    Ok(hash)
}

fn executable_key(path: &Path) -> Vec<u16> {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    path_units(canonical.as_os_str())
}

pub(crate) fn path_units(path: &OsStr) -> Vec<u16> {
    const VERBATIM: [u16; 4] = [92, 92, 63, 92];
    let units: Vec<u16> = path
        .encode_wide()
        .map(|unit| if unit == 47 { 92 } else { unit })
        .collect();
    let Some(rest) = units.strip_prefix(&VERBATIM) else {
        return units;
    };
    if matches!(rest, [85 | 117, 78 | 110, 67 | 99, 92, ..]) {
        return [92, 92]
            .into_iter()
            .chain(rest[4..].iter().copied())
            .collect();
    }
    rest.to_vec()
}

/// # Safety
///
/// lparam must be the live COPYDATASTRUCT provided by Windows during a
/// synchronous WM_COPYDATA. Copy the returned request into a queue and return
/// immediately. Do not retain the message buffer or open files in the handler.
pub unsafe fn decode_copydata(lparam: LPARAM) -> Option<StartupRequest> {
    let pointer = lparam as *const COPYDATASTRUCT;
    if pointer.is_null() || !pointer.is_aligned() {
        return None;
    }
    let data = unsafe { &*pointer };
    let length = data.cbData as usize;
    if data.dwData != COPYDATA_TAG || !(1..=MAX_PAYLOAD).contains(&length) || data.lpData.is_null()
    {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data.lpData.cast::<u8>(), length) };
    decode(bytes)
}

fn encode(request: &StartupRequest) -> io::Result<Vec<u8>> {
    if request.paths.len() > MAX_FILES {
        return Err(invalid_request("Too many startup paths"));
    }
    let language = request.language.as_deref().unwrap_or_default();
    if request.language.is_some() && !valid_language(language) {
        return Err(invalid_request("Invalid startup language"));
    }
    let user_language = request.user_language.as_deref().unwrap_or_default();
    if request.user_language.is_some() && !valid_language(user_language) {
        return Err(invalid_request("Invalid startup user language"));
    }
    let plugin_message = request
        .plugin_message
        .as_deref()
        .map(|message| {
            let units: Vec<_> = message
                .encode_wide()
                .take(MAX_PLUGIN_MESSAGE_UNITS + 1)
                .collect();
            if units.is_empty() || units.len() > MAX_PLUGIN_MESSAGE_UNITS || units.contains(&0) {
                return Err(invalid_request("Invalid startup plugin message"));
            }
            Ok(units)
        })
        .transpose()?;
    let mut flags = 0;
    for (flag, enabled) in [
        (OPEN_SESSION, request.open_session),
        (FOLDERS_AS_WORKSPACE, request.folders_as_workspace),
        (READ_ONLY, request.read_only),
        (RECURSIVE, request.recursive),
        (PLUGIN_MESSAGE, plugin_message.is_some()),
        (MONITOR, request.monitor),
        (USER_LANGUAGE, request.user_language.is_some()),
    ] {
        if enabled {
            flags |= flag;
        }
    }
    let mut bytes = Vec::new();
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend(flags.to_le_bytes());
    for field in [request.line, request.column, request.position] {
        let value = field.map_or(u64::MAX, |value| value as u64);
        if field.is_some() && value == u64::MAX {
            return Err(invalid_request("Startup location is out of range"));
        }
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend((language.len() as u32).to_le_bytes());
    bytes.extend((request.paths.len() as u32).to_le_bytes());
    bytes.extend_from_slice(language.as_bytes());
    if let Some(message) = plugin_message {
        bytes.extend((message.len() as u32).to_le_bytes());
        bytes.extend(message.into_iter().flat_map(u16::to_le_bytes));
    }
    if !user_language.is_empty() {
        bytes.extend((user_language.len() as u32).to_le_bytes());
        bytes.extend_from_slice(user_language.as_bytes());
    }
    for path in &request.paths {
        // Relative paths belong to the launching process's working directory,
        // which is not necessarily the primary process's working directory.
        let path = std::path::absolute(path)?;
        if !valid_file_path(&path) {
            return Err(invalid_request("Unsupported startup path"));
        }
        let units: Vec<_> = path
            .as_os_str()
            .encode_wide()
            .take(MAX_PATH_UNITS + 1)
            .collect();
        if units.is_empty() || units.len() > MAX_PATH_UNITS || units.contains(&0) {
            return Err(invalid_request("Invalid startup path"));
        }
        if bytes.len() + size_of::<u32>() + units.len() * size_of::<u16>() > MAX_PAYLOAD {
            return Err(invalid_request("Startup request is too large"));
        }
        bytes.extend((units.len() as u32).to_le_bytes());
        bytes.extend(units.into_iter().flat_map(u16::to_le_bytes));
    }
    Ok(bytes)
}

fn decode(bytes: &[u8]) -> Option<StartupRequest> {
    if bytes.len() > MAX_PAYLOAD {
        return None;
    }
    let mut reader = Reader(bytes);
    if reader.u32()? != VERSION {
        return None;
    }
    let flags = reader.u32()?;
    if flags & !ALL_FLAGS != 0 {
        return None;
    }
    let line = reader.optional_number()?;
    let column = reader.optional_number()?;
    let position = reader.optional_number()?;
    let language_length = reader.u32()? as usize;
    let path_count = reader.u32()? as usize;
    if language_length > MAX_LANGUAGE || path_count > MAX_FILES {
        return None;
    }
    let language = if language_length == 0 {
        None
    } else {
        let value = std::str::from_utf8(reader.take(language_length)?).ok()?;
        if !valid_language(value) {
            return None;
        }
        Some(value.to_owned())
    };
    let plugin_message = if flags & PLUGIN_MESSAGE == 0 {
        None
    } else {
        Some(reader.wide(MAX_PLUGIN_MESSAGE_UNITS)?)
    };
    let user_language = if flags & USER_LANGUAGE == 0 {
        None
    } else {
        let length = reader.u32()? as usize;
        let value = std::str::from_utf8(reader.take(length)?).ok()?;
        if !valid_language(value) {
            return None;
        }
        Some(value.to_owned())
    };
    let mut paths = Vec::with_capacity(path_count);
    for _ in 0..path_count {
        let path = PathBuf::from(reader.wide(MAX_PATH_UNITS)?);
        if !valid_file_path(&path) {
            return None;
        }
        paths.push(path);
    }
    if !reader.0.is_empty() {
        return None;
    }
    Some(StartupRequest {
        paths,
        open_session: flags & OPEN_SESSION != 0,
        folders_as_workspace: flags & FOLDERS_AS_WORKSPACE != 0,
        read_only: flags & READ_ONLY != 0,
        recursive: flags & RECURSIVE != 0,
        monitor: flags & MONITOR != 0,
        line,
        column,
        position,
        language,
        user_language,
        plugin_message,
    })
}

pub fn allows_forwarded_plugin_messages() -> bool {
    let mut handle = null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut handle) } == 0 {
        return false;
    }
    let token = Handle(handle);
    let mut elevation = TOKEN_ELEVATION::default();
    let mut size = 0;
    (unsafe {
        GetTokenInformation(
            token.0,
            TokenElevation,
            (&raw mut elevation).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        )
    }) != 0
        && elevation.TokenIsElevated == 0
}

fn valid_language(language: &str) -> bool {
    !language.is_empty()
        && language.len() <= MAX_LANGUAGE
        && !language.chars().any(char::is_control)
}

fn valid_file_path(path: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    match prefix.kind() {
        Prefix::Disk(_) => !reserved_dos_leaf(path),
        Prefix::VerbatimDisk(_) => true,
        Prefix::UNC(_, share) => {
            !reserved_dos_leaf(path)
                && !share.eq_ignore_ascii_case("pipe")
                && !share.eq_ignore_ascii_case("mailslot")
        }
        Prefix::VerbatimUNC(_, share) => {
            !share.eq_ignore_ascii_case("pipe") && !share.eq_ignore_ascii_case("mailslot")
        }
        // Startup handoff carries file paths, not device or object namespaces.
        _ => false,
    }
}

fn reserved_dos_leaf(path: &Path) -> bool {
    let Some(name) = path.file_name() else {
        return false;
    };
    let leaf = name.to_string_lossy();
    let stem = leaf
        .split(['.', ':'])
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|suffix| {
            matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

fn invalid_request(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(head)
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn wide(&mut self, maximum: usize) -> Option<OsString> {
        let length = self.u32()? as usize;
        if !(1..=maximum).contains(&length) {
            return None;
        }
        let units: Vec<_> = self
            .take(length * size_of::<u16>())?
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect();
        (!units.contains(&0)).then(|| OsString::from_wide(&units))
    }

    fn optional_number(&mut self) -> Option<Option<usize>> {
        let value = u64::from_le_bytes(self.take(8)?.try_into().ok()?);
        if value == u64::MAX {
            Some(None)
        } else {
            Some(Some(usize::try_from(value).ok()?))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extended_delivery_keeps_relative_paths_and_rejects_trailing_data() -> io::Result<()> {
        let requested = StartupRequest {
            paths: vec![PathBuf::from("한국어  파일.txt")],
            monitor: true,
            read_only: true,
            position: Some(3),
            language: Some("python".into()),
            user_language: Some("한글 규칙".into()),
            plugin_message: Some(OsString::from_wide(&[0xd800, u16::from(b'x')])),
            ..StartupRequest::default()
        };
        let mut expected = requested.clone();
        expected.paths[0] = std::path::absolute(&expected.paths[0])?;
        let mut payload = encode(&requested)?;
        assert_eq!(decode(&payload), Some(expected));
        payload.push(0);
        assert_eq!(decode(&payload), None);
        assert_eq!(
            decode(&encode(&StartupRequest::default())?),
            Some(StartupRequest::default())
        );
        Ok(())
    }

    #[test]
    fn secondary_takes_over_a_primary_that_closes_before_registration() -> io::Result<()> {
        let profile = std::env::temp_dir().join(format!("notex-handoff-{}", std::process::id()));
        let (ready, owned) = std::sync::mpsc::channel();
        let (release, done) = std::sync::mpsc::channel();
        let competing_profile = profile.clone();
        let first = std::thread::spawn(move || -> io::Result<()> {
            let owner = Instance::acquire(&competing_profile)?;
            assert!(owner.is_primary());
            ready.send(()).unwrap();
            done.recv().unwrap();
            Ok(())
        });
        owned.recv_timeout(Duration::from_secs(3)).unwrap();
        let mut waiting = Instance::acquire(&profile)?;
        assert!(!waiting.is_primary());
        release.send(()).unwrap();
        first.join().unwrap()?;
        assert!(matches!(
            waiting.handoff(&StartupRequest::default())?,
            Delivery::Primary
        ));
        assert!(waiting.is_primary());
        Ok(())
    }

    #[test]
    fn restart_arguments_keep_literal_unicode_and_omit_external_launch_requests() -> io::Result<()>
    {
        let profile = Path::new(r"E:\내 폴더\");
        let startup = crate::cli::Startup {
            files: vec![PathBuf::from(r"E:\문서\--문서.txt")],
            plugins: vec![PathBuf::from(r"E:\external.dll")],
            load_installed_plugins: true,
            plugin_message: Some("optional startup hook".into()),
            user_language: Some("이름 \"인용\"".into()),
            line: Some(0),
            column: Some(2),
            ..crate::cli::Startup::default()
        };
        let args = restart_arguments(&startup, profile)?;
        assert_eq!(args.last(), Some(&0));
        let line = String::from_utf16(&args[..args.len() - 1]).unwrap();
        assert_eq!(
            line,
            r#""--profile" "E:\내 폴더\\" "-udl=이름 \"인용\"" "-n1" "-c3" "--" "E:\문서\--문서.txt""#
        );
        Ok(())
    }
}
