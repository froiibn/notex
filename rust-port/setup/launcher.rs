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

const RT_RCDATA: *const u16 = without_provenance(10);
const PORTABLE_ZIP: *const u16 = without_provenance(1000);
const INSTALL_SCRIPT: *const u16 = without_provenance(1001);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_SHARE_READ: u32 = 0x0001;
const FILE_SHARE_WRITE: u32 = 0x0002;
const MB_ICONERROR: u32 = 0x0010;
const MB_ICONQUESTION: u32 = 0x0020;
const MB_ICONINFORMATION: u32 = 0x0040;
const MB_YESNO: u32 = 0x0004;
const MB_DEFBUTTON2: u32 = 0x0100;
const IDYES: i32 = 6;
const USAGE: &str = "NoteX setup\n\nDouble-click to install or update for all users of this PC.\nAdministrator approval is required.\n\nOptions\n  --install-dir <path>\n  --silent\n  --uninstall\n  --help";

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn FindResourceW(module: *mut c_void, name: *const u16, kind: *const u16) -> *mut c_void;
    fn LoadResource(module: *mut c_void, resource: *mut c_void) -> *mut c_void;
    fn LockResource(resource: *mut c_void) -> *const u8;
    fn SizeofResource(module: *mut c_void, resource: *mut c_void) -> u32;
    fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
    fn AttachConsole(process_id: u32) -> i32;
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
    silent: bool,
    uninstall: bool,
    help: bool,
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
                Some("--silent") => options.silent = true,
                Some("--uninstall") => options.uninstall = true,
                Some("--help" | "-h") => options.help = true,
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!("Unknown option {}", arg.to_string_lossy()),
                    ));
                }
            }
        }
        Ok(options)
    }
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

fn invoke_installer(options: &Options) -> io::Result<Output> {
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
    if options.uninstall {
        child.arg("-Uninstall");
    } else {
        let portable = stage.write("portable.zip", resource(PORTABLE_ZIP)?)?;
        child.arg("-PortableArchive").arg(portable);
    }
    if let Some(directory) = &options.install_dir {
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
    if !options.silent {
        // Matches the installer script's default. A 32-bit host reports the
        // x86 folder in ProgramFiles.
        let destination = options.install_dir.clone().or_else(|| {
            std::env::var_os("ProgramW6432")
                .or_else(|| std::env::var_os("ProgramFiles"))
                .map(|root| Path::new(&root).join("NoteX"))
        });
        let action = if options.uninstall {
            "Remove NoteX"
        } else {
            "Install or update NoteX"
        };
        let destination = destination.as_deref().map_or_else(
            || String::from("the default program folder"),
            |path| path.display().to_string(),
        );
        if message(
            &format!("{action} for all users of this PC?\n\n{destination}"),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        ) != IDYES
        {
            return Ok(());
        }
    }
    let output = invoke_installer(options)?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let details = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        let details: String = details.chars().take(6000).collect();
        return Err(io::Error::other(format!(
            "NoteX setup failed ({}).\n\n{details}",
            output.status
        )));
    }
    report(stdout.trim(), options.silent, false);
    Ok(())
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
