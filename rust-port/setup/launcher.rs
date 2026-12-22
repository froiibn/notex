#![windows_subsystem = "windows"]

use std::ffi::{OsStr, OsString, c_void};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output, Stdio};
use std::ptr::{null, null_mut, without_provenance};

#[cfg(notex_signed_release)]
mod signature;
pub mod running;
mod win32;
mod wizard;

const RT_RCDATA: *const u16 = without_provenance(10);
const PORTABLE_ZIP: *const u16 = without_provenance(1000);
const INSTALL_SCRIPT: *const u16 = without_provenance(1001);
const LICENSE: *const u16 = without_provenance(1002);
const VERSION: *const u16 = without_provenance(1003);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_SHARE_READ: u32 = 0x0001;
const FILE_SHARE_WRITE: u32 = 0x0002;
const MB_ICONERROR: u32 = 0x0010;
const MB_ICONINFORMATION: u32 = 0x0040;
const USAGE: &str = "NoteX setup\n\nDouble-click to install or update for all users of this PC.\nAdministrator approval is required. A running NoteX is closed first.\n\nOptions\n  --install-dir <path>\n  --desktop-shortcut\n  --shell-integration\n  --silent\n  --uninstall\n  --update <process id> [--launch]\n  --help\n\nWith --silent, an update keeps the desktop shortcut and Explorer commands\nthat are installed; the two options add them. --update is how NoteX updates\nitself: setup waits for that NoteX process to end, updates without the wizard,\nshows only errors and, with --launch, starts NoteX again.";
/// How long --update waits for NoteX to close. NoteX that stays open keeps its version.
const UPDATE_WAIT_MS: u32 = 120_000;
/// How long setup waits for a running NoteX to exit, its questions about unsaved
/// documents included.
pub const CLOSE_WAIT: std::time::Duration = std::time::Duration::from_secs(120);
const SYNCHRONIZE: u32 = 0x0010_0000;
const WAIT_OBJECT_0: u32 = 0;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn FindResourceW(module: *mut c_void, name: *const u16, kind: *const u16) -> *mut c_void;
    fn LoadResource(module: *mut c_void, resource: *mut c_void) -> *mut c_void;
    fn LockResource(resource: *mut c_void) -> *const u8;
    fn SizeofResource(module: *mut c_void, resource: *mut c_void) -> u32;
    fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
    fn AttachConsole(process_id: u32) -> i32;
    fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> *mut c_void;
    fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(owner: *mut c_void, text: *const u16, title: *const u16, style: u32) -> i32;
}

#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptGenRandom(algorithm: *mut c_void, output: *mut u8, size: u32, flags: u32) -> i32;
}

#[derive(Default)]
struct Options {
    install_dir: Option<PathBuf>,
    desktop_shortcut: bool,
    shell_integration: bool,
    silent: bool,
    uninstall: bool,
    help: bool,
    /// The NoteX process that started this update and must end first.
    update: Option<u32>,
    launch: bool,
}

/// What one run of the installer script does.
#[derive(Clone)]
pub struct Plan {
    pub uninstall: bool,
    pub directory: Option<PathBuf>,
    pub desktop_shortcut: bool,
    pub shell_integration: bool,
}

/// The installation for all users that Windows lists under Installed apps.
pub struct Installed {
    pub directory: PathBuf,
    pub version: String,
    pub desktop_shortcut: bool,
    pub shell_integration: bool,
}

impl Installed {
    pub fn find() -> Option<Self> {
        let key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\notex";
        let directory = PathBuf::from(win32::machine_string(key, Some("InstallLocation"))?);
        let version = win32::machine_string(key, Some("DisplayVersion")).unwrap_or_default();
        let desktop_shortcut = win32::machine_string(key, Some("NotexDesktopShortcutHash")).is_some();
        let command = format!("\"{}\" -- \"%1\"", directory.join("NoteX.exe").display());
        let shell_integration = win32::machine_string(r"Software\Classes\*\shell\notex.Edit\command", None)
            .is_some_and(|registered| registered.eq_ignore_ascii_case(&command));
        Some(Self { directory, version, desktop_shortcut, shell_integration })
    }
}

/// The version of NoteX this setup installs.
pub fn setup_version() -> String {
    resource(VERSION)
        .map(|bytes| String::from_utf8_lossy(bytes).trim_matches(char::from(0)).trim().to_owned())
        .unwrap_or_default()
}

/// The license text shown before installing, with Windows line ends.
pub fn license_text() -> String {
    let text = resource(LICENSE).map(String::from_utf8_lossy).unwrap_or_default();
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// The size of the files in the embedded portable ZIP, from its central directory.
pub fn payload_size() -> u64 {
    let Ok(zip) = resource(PORTABLE_ZIP) else { return 0 };
    let Some(end) = zip.len().checked_sub(22).and_then(|start| {
        (0..=start).rev().take(65_557).find(|&at| zip[at..].starts_with(&[0x50, 0x4b, 0x05, 0x06]))
    }) else {
        return 0;
    };
    let word = |at: usize| zip.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let long = |at: usize| zip.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (count, mut at) = (word(end + 10), long(end + 16) as usize);
    let mut total = 0u64;
    for _ in 0..count {
        if long(at) != 0x0201_4b50 {
            break;
        }
        total += u64::from(long(at + 24));
        at += 46 + word(at + 28) + word(at + 30) + word(at + 32);
    }
    total
}

impl Options {
    fn parse(args: &[OsString]) -> io::Result<Self> {
        let mut options = Self::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--install-dir") if options.install_dir.is_none() => {
                    let path = args
                        .next()
                        .filter(|path| {
                            !path.is_empty() && !path.to_string_lossy().starts_with("--")
                        })
                        .ok_or_else(|| {
                            io::Error::new(
                                io::ErrorKind::InvalidInput,
                                "--install-dir requires a path",
                            )
                        })?;
                    options.install_dir = Some(std::path::absolute(path)?);
                }
                Some("--desktop-shortcut") => options.desktop_shortcut = true,
                Some("--shell-integration") => options.shell_integration = true,
                Some("--silent") => options.silent = true,
                Some("--uninstall") => options.uninstall = true,
                Some("--help" | "-h") => options.help = true,
                Some("--update") if options.update.is_none() => {
                    let process = args
                        .next()
                        .and_then(|id| id.to_str())
                        .and_then(|id| id.parse::<u32>().ok())
                        .filter(|&id| id != 0)
                        .ok_or_else(|| {
                            io::Error::new(io::ErrorKind::InvalidInput, "--update requires a process ID")
                        })?;
                    options.update = Some(process);
                }
                Some("--launch") => options.launch = true,
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!("Unknown option {}", arg.to_string_lossy()),
                    ));
                }
            }
        }
        if options.launch && options.update.is_none() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "--launch requires --update"));
        }
        if options.update.is_some() && (options.uninstall || options.silent) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "--update cannot be combined with --uninstall or --silent",
            ));
        }
        Ok(options)
    }
}

/// Waits for the NoteX process that asked for the update to end. False when it stayed open.
fn wait_for_process(process: u32) -> bool {
    let handle = unsafe { OpenProcess(SYNCHRONIZE, 0, process) };
    if handle.is_null() {
        // It has ended already.
        return true;
    }
    let ended = unsafe { WaitForSingleObject(handle, UPDATE_WAIT_MS) } == WAIT_OBJECT_0;
    unsafe { CloseHandle(handle) };
    ended
}

/// The update NoteX asked for: install without the wizard once NoteX has closed, report
/// only errors (in a message box, as nobody watches a console) and start NoteX again.
fn update(options: &Options, process: u32) -> io::Result<()> {
    if !wait_for_process(process) {
        // The user kept NoteX open; NoteX says so itself.
        return Ok(());
    }
    let installed = Installed::find();
    let plan = Plan {
        uninstall: false,
        directory: options.install_dir.clone().or_else(|| installed.as_ref().map(|i| i.directory.clone())),
        desktop_shortcut: options.desktop_shortcut || installed.as_ref().is_some_and(|i| i.desktop_shortcut),
        shell_integration: options.shell_integration || installed.as_ref().is_some_and(|i| i.shell_integration),
    };
    // Other NoteX windows of the installation, such as ones opened with -multiInst.
    let result = close_running(&plan).and_then(|()| invoke_installer(&plan)).and_then(|output| {
        if output.status.success() { Ok(()) } else { Err(io::Error::other(failure_details(&output))) }
    });
    if let Err(error) = &result {
        report(&error.to_string(), false, true);
    }
    // Start NoteX again, updated or not, so that its documents come back.
    if options.launch
        && let Some(installed) = Installed::find()
    {
        wizard::launch(&installed.directory.join("NoteX.exe"));
    }
    result.or(Ok(()))
}

struct Stage {
    path: PathBuf,
    guards: Vec<File>,
    files: Vec<(PathBuf, File)>,
}

impl Stage {
    fn create() -> io::Result<Self> {
        let mut random = [0; 16];
        // BCRYPT_USE_SYSTEM_PREFERRED_RNG
        if unsafe { BCryptGenRandom(null_mut(), random.as_mut_ptr(), random.len() as u32, 2) } < 0 {
            return Err(io::Error::other(
                "Could not secure the setup staging directory",
            ));
        }
        let name = random
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let parent = std::path::absolute(std::env::temp_dir())?;
        let mut guards = parent
            .ancestors()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(guard_directory)
            .collect::<io::Result<Vec<_>>>()?;
        let path = parent.join(format!("notex-setup-{name}"));
        fs::create_dir(&path)?;
        guards.push(guard_directory(&path)?);
        Ok(Self {
            path,
            guards,
            files: Vec::new(),
        })
    }

    fn write(&mut self, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
        let path = self.path.join(name);
        let written = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?
            .write_all(bytes);
        let mut file = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(io::Error::other("A staged setup file was replaced"));
        }
        self.files.push((path.clone(), file.try_clone()?));
        written?;
        if metadata.len() != bytes.len() as u64 {
            return Err(io::Error::other(
                "A staged setup file has an unexpected size",
            ));
        }
        let mut buffer = [0; 64 * 1024];
        for chunk in bytes.chunks(buffer.len()) {
            let actual = &mut buffer[..chunk.len()];
            file.read_exact(actual)?;
            if actual != chunk {
                return Err(io::Error::other(
                    "A staged setup file has unexpected contents",
                ));
            }
        }
        Ok(path)
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        for (path, guard) in self.files.drain(..) {
            drop(guard);
            let _ = fs::remove_file(path);
        }
        self.guards.pop();
        let _ = fs::remove_dir(&self.path);
    }
}

fn guard_directory(path: &Path) -> io::Result<File> {
    let directory = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let metadata = directory.metadata()?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::Error::other(
            "The setup staging path is not an ordinary directory",
        ));
    }
    Ok(directory)
}

fn resource(id: *const u16) -> io::Result<&'static [u8]> {
    // The executable's image remains mapped until process exit.
    unsafe {
        let module = GetModuleHandleW(null());
        let entry = FindResourceW(module, id, RT_RCDATA);
        if entry.is_null() {
            return Err(io::Error::last_os_error());
        }
        let data = LoadResource(module, entry);
        if data.is_null() {
            return Err(io::Error::last_os_error());
        }
        let data = LockResource(data);
        let size = SizeofResource(module, entry) as usize;
        if data.is_null() || size == 0 {
            return Err(io::Error::other("The setup payload is incomplete"));
        }
        Ok(std::slice::from_raw_parts(data, size))
    }
}

fn system_directory() -> io::Result<PathBuf> {
    let mut units = [0; 32768];
    let size = unsafe { GetSystemDirectoryW(units.as_mut_ptr(), units.len() as u32) } as usize;
    if size == 0 {
        return Err(io::Error::last_os_error());
    }
    if size >= units.len() {
        return Err(io::Error::other("The Windows system directory is too long"));
    }
    Ok(OsString::from_wide(&units[..size]).into())
}

pub fn invoke_installer(plan: &Plan) -> io::Result<Output> {
    let mut stage = Stage::create()?;
    let script = stage.write("Install-NoteX.ps1", resource(INSTALL_SCRIPT)?)?;
    let system = system_directory()?;
    let mut child = Command::new(system.join("WindowsPowerShell/v1.0/powershell.exe"));
    child
        .current_dir(system)
        .creation_flags(CREATE_NO_WINDOW)
        .env_remove("PSModulePath")
        .stdin(Stdio::null())
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "RemoteSigned",
            "-File",
        ])
        .arg(script);
    if plan.uninstall {
        child.arg("-Uninstall");
    } else {
        let portable = stage.write("portable.zip", resource(PORTABLE_ZIP)?)?;
        child.arg("-PortableArchive").arg(portable);
        if plan.desktop_shortcut {
            child.arg("-DesktopShortcut");
        }
        if plan.shell_integration {
            child.arg("-ShellIntegration");
        }
    }
    if let Some(directory) = &plan.directory {
        child.arg("-InstallDirectory").arg(directory);
    }
    child.output()
}

fn message(text: &str, style: u32) -> i32 {
    let wide = |string: &str| {
        OsStr::new(string)
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>()
    };
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(text).as_ptr(),
            wide("NoteX setup").as_ptr(),
            style,
        )
    }
}

fn report(text: &str, silent: bool, error: bool) {
    if silent {
        // GUI-subsystem programs have no console unless started from one.
        // Preserve any inherited redirects and attach to the parent console if present.
        unsafe { AttachConsole(u32::MAX) };
        if error {
            let _ = writeln!(io::stderr(), "{text}");
        } else {
            let _ = writeln!(io::stdout(), "{text}");
        }
    } else {
        message(
            text,
            if error {
                MB_ICONERROR
            } else {
                MB_ICONINFORMATION
            },
        );
    }
}

fn run(options: &Options) -> io::Result<()> {
    if options.help {
        report(USAGE, options.silent, false);
        return Ok(());
    }
    #[cfg(notex_signed_release)]
    signature::verify_current_executable()?;
    if let Some(process) = options.update {
        return update(options, process);
    }
    if !options.silent {
        return wizard::run(options.uninstall, options.install_dir.clone());
    }
    let installed = Installed::find();
    let plan = Plan {
        uninstall: options.uninstall,
        directory: options.install_dir.clone(),
        // An unattended update keeps what the installation has.
        desktop_shortcut: options.desktop_shortcut || installed.as_ref().is_some_and(|i| i.desktop_shortcut),
        shell_integration: options.shell_integration || installed.as_ref().is_some_and(|i| i.shell_integration),
    };
    close_running(&plan)?;
    let output = invoke_installer(&plan)?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        return Err(io::Error::other(failure_details(&output)));
    }
    report(stdout.trim(), options.silent, false);
    Ok(())
}

/// The folders whose NoteX.exe the plan replaces or removes: the chosen folder, the
/// installation for all users and the per-user one that releases up to 0.1.16 made.
pub fn affected_directories(plan: &Plan) -> Vec<PathBuf> {
    let mut directories: Vec<PathBuf> = plan.directory.iter().cloned().collect();
    directories.extend(Installed::find().map(|installed| installed.directory));
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        directories.push(PathBuf::from(local).join("Programs").join("notex"));
    }
    directories
}

/// Closes the NoteX copies that run from the folders the plan changes.
pub fn close_running(plan: &Plan) -> io::Result<()> {
    let running = running::find(&affected_directories(plan));
    if running::close(&running, CLOSE_WAIT) {
        Ok(())
    } else {
        Err(io::Error::other(
            "NoteX is still open. Answer its questions about unsaved documents or close it, then run setup again.",
        ))
    }
}

/// The message for a failed run of the installer script.
pub fn failure_details(output: &Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let details = if stderr.trim().is_empty() { stdout.trim() } else { stderr.trim() };
    let details: String = details.chars().take(6000).collect();
    format!("NoteX setup failed ({}).\n\n{details}", output.status)
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let silent = args.iter().any(|arg| arg == "--silent");
    match Options::parse(&args).and_then(|options| run(&options)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report(&error.to_string(), silent, true);
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> io::Result<Options> {
        Options::parse(&args.iter().map(OsString::from).collect::<Vec<_>>())
    }

    #[test]
    fn reads_the_update_that_notex_asks_for() {
        let options = parse(&["--update", "4242", "--launch"]).unwrap();
        assert_eq!(options.update, Some(4242));
        assert!(options.launch && !options.silent && !options.uninstall);
        assert_eq!(parse(&["--update", "7"]).unwrap().update, Some(7));
        for wrong in [
            &["--update"][..],
            &["--update", "0"],
            &["--update", "x"],
            &["--update", "--launch"],
            &["--launch"],
            &["--update", "1", "--uninstall"],
            &["--update", "1", "--silent"],
            &["--update", "1", "--update", "2"],
        ] {
            assert!(parse(wrong).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn an_ended_process_is_not_waited_for() {
        // Process IDs are multiples of four, so this one does not exist.
        assert!(wait_for_process(u32::MAX - 2));
        let child = Command::new("cmd").args(["/c", "exit"]).spawn().unwrap();
        let id = child.id();
        let mut child = child;
        child.wait().unwrap();
        assert!(wait_for_process(id));
    }
}
