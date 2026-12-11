use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS, HANDLE, WAIT_ABANDONED,
    WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};
use windows_sys::Win32::Storage::FileSystem::DELETE;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use windows_sys::core::w;

const APPLICATION: &str = r"Software\Classes\Applications\notex.exe";
const EXPLORER_VERB: &str = r"Software\Classes\*\shell\notex.Edit";
const TEXT_TYPES: &[&str] = &[
    ".txt",
    ".log",
    ".md",
    ".csv",
    ".ini",
    ".cfg",
    ".properties",
    ".json",
    ".xml",
    ".yaml",
    ".yml",
    ".toml",
    ".diff",
    ".patch",
    ".rs",
    ".c",
    ".cpp",
    ".h",
    ".hpp",
    ".py",
    ".js",
    ".ts",
    ".html",
    ".css",
    ".bat",
    ".cmd",
    ".ps1",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Register,
    Unregister,
}

pub fn apply(action: Action) -> io::Result<()> {
    let executable = std::env::current_exe()?;
    let _lock = RegistrationLock::acquire()?;
    match action {
        Action::Register => register(HKEY_CURRENT_USER, &executable, REG_OPTION_NON_VOLATILE)?,
        Action::Unregister => unregister(HKEY_CURRENT_USER, &executable)?,
    }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null()) };
    Ok(())
}

fn register(root: HKEY, executable: &Path, options: REG_OPEN_CREATE_OPTIONS) -> io::Result<()> {
    let application = Key::create(root, APPLICATION, options)?;
    application.set(Some("FriendlyAppName"), "NoteX")?;
    let command = command_line(executable);
    let open = Key::create(application.0, r"shell\open\command", options)?;
    open.set(None, &command)?;
    let types = Key::create(application.0, "SupportedTypes", options)?;
    for extension in TEXT_TYPES {
        types.set(Some(extension), "")?;
    }
    let explorer = Key::create(root, EXPLORER_VERB, options)?;
    explorer.set(None, "Edit with NoteX")?;
    let mut icon = OsString::from("\"");
    icon.push(executable);
    icon.push("\",0");
    explorer.set(Some("Icon"), icon)?;
    let explorer_command = Key::create(explorer.0, "command", options)?;
    explorer_command.set(None, command)
}

fn command_line(executable: &Path) -> OsString {
    let mut command = OsString::from("\"");
    command.push(executable);
    command.push("\" -- \"%1\"");
    command
}

fn unregister(root: HKEY, executable: &Path) -> io::Result<()> {
    let command = wide(command_line(executable));
    let remove = |path: &str, command_path: String| {
        if !owns_command(root, &command_path, &command)? {
            return Ok(());
        }
        let path = wide(path);
        let status = unsafe { RegDeleteTreeW(root, path.as_ptr()) };
        if status == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            checked(status)
        }
    };
    let application = remove(APPLICATION, format!(r"{APPLICATION}\shell\open\command"));
    let explorer = remove(EXPLORER_VERB, format!(r"{EXPLORER_VERB}\command"));
    application.and(explorer)
}

fn owns_command(root: HKEY, path: &str, expected: &[u16]) -> io::Result<bool> {
    let path = wide(path);
    let mut command = vec![0u16; expected.len()];
    let size = size_of_val(expected) as u32;
    let mut bytes = size;
    let status = unsafe {
        RegGetValueW(
            root,
            path.as_ptr(),
            null(),
            RRF_RT_REG_SZ,
            null_mut(),
            command.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    match status {
        ERROR_FILE_NOT_FOUND | ERROR_MORE_DATA => Ok(false),
        // Windows paths ignore case, and the executable was named notex.exe
        // before it became NoteX.exe; the same path in either spelling is ours.
        ERROR_SUCCESS => Ok(bytes == size && same_command(&command, expected)),
        _ => Err(io::Error::from_raw_os_error(status as i32)),
    }
}

fn same_command(left: &[u16], right: &[u16]) -> bool {
    unsafe {
        CompareStringOrdinal(left.as_ptr(), left.len() as i32, right.as_ptr(), right.len() as i32, 1) == CSTR_EQUAL
    }
}

struct RegistrationLock(HANDLE);

impl RegistrationLock {
    fn acquire() -> io::Result<Self> {
        let handle = unsafe { CreateMutexW(null(), 0, w!("Local\\notex-shell-registration")) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        match unsafe { WaitForSingleObject(handle, 5_000) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self(handle)),
            status => {
                let error = if status == WAIT_TIMEOUT {
                    io::Error::new(
                        io::ErrorKind::TimedOut,
                        "Another window is changing shell registration",
                    )
                } else {
                    io::Error::last_os_error()
                };
                unsafe { CloseHandle(handle) };
                Err(error)
            }
        }
    }
}

impl Drop for RegistrationLock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

fn checked(status: u32) -> io::Result<()> {
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}

struct Key(HKEY);

impl Key {
    fn create(parent: HKEY, path: &str, options: REG_OPEN_CREATE_OPTIONS) -> io::Result<Self> {
        let path = wide(path);
        let mut key = null_mut();
        checked(unsafe {
            RegCreateKeyExW(
                parent,
                path.as_ptr(),
                0,
                null(),
                options,
                KEY_READ | KEY_WRITE | DELETE,
                null(),
                &mut key,
                null_mut(),
            )
        })?;
        Ok(Self(key))
    }

    fn set(&self, name: Option<&str>, value: impl AsRef<OsStr>) -> io::Result<()> {
        let name = name.map(wide);
        let value = wide(value);
        let bytes = u32::try_from(value.len() * size_of::<u16>()).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidInput, "Registry value is too long")
        })?;
        checked(unsafe {
            RegSetValueExW(
                self.0,
                name.as_ref().map_or(null(), |name| name.as_ptr()),
                0,
                REG_SZ,
                value.as_ptr().cast(),
                bytes,
            )
        })
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(Vec<u16>);

    impl Drop for Fixture {
        fn drop(&mut self) {
            unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, self.0.as_ptr()) };
        }
    }

    #[test]
    fn shell_registration_is_scoped_and_repeatable() {
        let path = format!(r"Software\notex-shell-test-{}", std::process::id());
        let _cleanup = Fixture(wide(&path));
        let root = Key::create(HKEY_CURRENT_USER, &path, REG_OPTION_VOLATILE).unwrap();
        let executable = Path::new(r"C:\Program Files\notex\notex.exe");
        register(root.0, executable, REG_OPTION_VOLATILE).unwrap();
        register(root.0, executable, REG_OPTION_VOLATILE).unwrap();
        let command = wide(format!(r"{EXPLORER_VERB}\command"));
        let mut value = [0u16; 128];
        let mut bytes = size_of_val(&value) as u32;
        let read = |value: &mut [u16], bytes: &mut u32| unsafe {
            RegGetValueW(
                root.0,
                command.as_ptr(),
                null(),
                RRF_RT_REG_SZ,
                null_mut(),
                value.as_mut_ptr().cast(),
                bytes,
            )
        };
        assert_eq!(read(&mut value, &mut bytes), ERROR_SUCCESS);
        assert_eq!(
            String::from_utf16_lossy(&value[..bytes as usize / 2 - 1]),
            r#""C:\Program Files\notex\notex.exe" -- "%1""#
        );
        let other = Path::new(r"C:\portable\notex.exe");
        unregister(root.0, other).unwrap();
        bytes = size_of_val(&value) as u32;
        assert_eq!(read(&mut value, &mut bytes), ERROR_SUCCESS);
        // The executable renamed to NoteX.exe still owns what notex.exe registered.
        unregister(root.0, Path::new(r"C:\Program Files\notex\NoteX.exe")).unwrap();
        unregister(root.0, executable).unwrap();
        assert_eq!(read(&mut value, &mut bytes), ERROR_FILE_NOT_FOUND);
    }
}
