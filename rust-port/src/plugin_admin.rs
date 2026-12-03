use std::cell::RefCell;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU64, Ordering};

use windows_sys::Win32::Foundation::{
    ERROR_SHARING_VIOLATION, ERROR_USER_MAPPED_FILE, GENERIC_READ, GENERIC_WRITE, HWND, LPARAM,
    LRESULT, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT, WPARAM,
};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, DELETE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_INFO,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_RENAME_INFO, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, FileDispositionInfo, FileRenameInfo,
    GetFileInformationByHandle, GetFileVersionInfoSizeW, GetFileVersionInfoW,
    GetFinalPathNameByHandleW, SetFileInformationByHandle, VS_FIXEDFILEINFO, VerQueryValueW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, OFN_DONTADDTORECENT, OFN_EXPLORER, OFN_FILEMUSTEXIST,
    OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use crate::plugins::{Plugins, open_plain_path, pe_machine};

mod catalog;
mod download;
pub(crate) use download::preview_image;
mod package;
mod sidecars;

pub const COMMAND: u16 = 48015;

const LIST: i32 = 1000;
const INSTALL: i32 = 1001;
const REMOVE: i32 = 1002;
const STATUS: i32 = 1003;
const UPDATE: i32 = 1004;
const CATALOG: i32 = 1005;
const REMOVAL_MARKER: &str = ".notex-remove";
const UPDATE_MARKER: &str = ".notex-update";
const UPDATE_BACKUP: &str = ".notex-update.previous";
const MAX_DLL_BYTES: u64 = 256 * 1024 * 1024;
const MARKER_MAGIC: u32 = u32::from_le_bytes(*b"NPR1");
type FileIdentity = [u8; 32];
const UPDATE_MAGIC: [u8; 4] = *b"NPU1";
const UPDATE_HEADER: u64 = (UPDATE_MAGIC.len() + size_of::<FileIdentity>()) as u64;

#[derive(Clone)]
struct Entry {
    path: PathBuf,
    identity: FileIdentity,
    loaded: bool,
    pending: bool,
    update: bool,
}

struct Admin<'a> {
    executable: PathBuf,
    loaded: &'a [PathBuf],
    entries: Vec<Entry>,
}

pub fn show(owner: HWND, loaded: &[PathBuf]) -> io::Result<bool> {
    let executable = std::env::current_exe()?;
    let entries = inventory(&executable, loaded)?;
    let state = RefCell::new(Admin {
        executable,
        loaded,
        entries,
    });
    let template = dialog_template();
    let result = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            template.as_ptr().cast(),
            owner,
            Some(dialog_proc),
            (&raw const state) as LPARAM,
        )
    };
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(result == IDRETRY as isize)
}

/// Apply approved plugin changes before loading installed DLLs.
pub fn apply_pending(executable: &Path) -> io::Result<()> {
    let install = installation(executable)?;
    let root = install.join("plugins");
    let _install = open_directory(&install)?;
    let _root = match open_directory(&root) {
        Ok(directory) => directory,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let mut failures = package::apply_installs(&root, &_root);
    for directory in fs::read_dir(&root)? {
        let directory = directory?;
        let name = directory.file_name();
        if !valid_module_name(&name) {
            continue;
        }
        let path = directory.path();
        let Ok(directory) = open_directory(&path) else {
            continue;
        };
        let dll = path.join(dll_name(&name));
        if ![REMOVAL_MARKER, UPDATE_MARKER]
            .into_iter()
            .any(|name| fs::symlink_metadata(path.join(name)).is_ok())
            && !sidecars::needs_maintenance(&dll)
        {
            continue;
        }
        let result = maintenance_lock(&directory).and_then(|_lock| {
            apply_removal(&directory, &dll)?;
            apply_update(&directory, &dll)?;
            package::apply_update(&root, &_root, &directory, &dll, &name)
        });
        if let Err(error) = result {
            failures.push(format!("{} — {error}", name.to_string_lossy()));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(io::Error::other(failures.join("\n")))
    }
}

pub fn removal_pending(path: &Path) -> bool {
    let expected =
        open_plain_path(&path.with_file_name(REMOVAL_MARKER), false).and_then(read_removal);
    expected.is_ok_and(|expected| {
        open_plain_path(path, false)
            .and_then(|file| verify_identity(&file, &expected))
            .is_ok()
    })
}

pub fn update_pending(path: &Path) -> bool {
    if sidecars::has_pending(path) {
        return true;
    }
    let expected = open_plain_path(&path.with_file_name(UPDATE_MARKER), false)
        .and_then(|mut file| read_update(&mut file).map(|(identity, _)| identity));
    expected.is_ok_and(|expected| {
        open_plain_path(path, false)
            .and_then(|file| verify_identity(&file, &expected))
            .is_ok()
    })
}

fn inventory(executable: &Path, loaded: &[PathBuf]) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for path in Plugins::discover_installed(executable)? {
        let Some(directory) = path.parent() else {
            continue;
        };
        if !directory.file_name().is_some_and(valid_module_name) {
            continue;
        }
        let Ok(file) = open_plain_path(&path, false) else {
            continue;
        };
        let identity = file_identity(&file)?;
        let loaded = loaded
            .iter()
            .any(|loaded| loaded.as_os_str().eq_ignore_ascii_case(path.as_os_str()));
        let pending = fs::symlink_metadata(directory.join(REMOVAL_MARKER)).is_ok();
        let update = fs::symlink_metadata(directory.join(UPDATE_MARKER)).is_ok()
            || sidecars::has_pending(&path);
        entries.push(Entry {
            path,
            identity,
            loaded,
            pending,
            update,
        });
    }
    Ok(entries)
}

fn install_dll(
    executable: &Path,
    source: &Path,
    confirm: impl FnOnce() -> bool,
) -> io::Result<bool> {
    let (mut input, length, stem) = local_dll(source)?;
    if !confirm() {
        return Ok(false);
    }
    let install = installation(executable)?;
    let _install = open_directory(&install)?;
    let root = install.join("plugins");
    let _root = create_directory(&root)?;
    let directory = root.join(stem);
    let directory_handle = create_directory(&directory)?;
    let _lock = maintenance_lock(&directory_handle)?;
    if [REMOVAL_MARKER, UPDATE_MARKER, UPDATE_BACKUP]
        .into_iter()
        .any(|name| fs::symlink_metadata(directory.join(name)).is_ok())
        || sidecars::needs_maintenance(&directory.join(dll_name(stem)))
    {
        return Err(io::Error::other("This plugin already has a pending change"));
    }
    new_file(
        &directory_handle,
        &directory.join(dll_name(stem)),
        |output| copy_dll(&mut input, output, length),
    )?;
    Ok(true)
}

fn local_dll(source: &Path) -> io::Result<(File, u64, &OsStr)> {
    let stem = source
        .file_stem()
        .filter(|name| valid_module_name(name))
        .filter(|_| {
            source
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
        })
        .ok_or_else(|| invalid("Choose a DLL with a valid plugin name"))?;
    let mut input = open_plain_path(source, false)?;
    let length = input.metadata()?.len();
    if length == 0 || length > MAX_DLL_BYTES {
        return Err(invalid("The DLL is empty or larger than 256 MiB"));
    }
    validate_machine(&mut input)?;
    Ok((input, length, stem))
}

fn validate_machine(file: &mut File) -> io::Result<()> {
    let (machine, architecture) = if cfg!(target_arch = "x86") {
        (0x014c, "x86")
    } else if cfg!(target_arch = "x86_64") {
        (0x8664, "x64")
    } else {
        (0xaa64, "ARM64")
    };
    if pe_machine(file)? != machine {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!("Choose a DLL built for {architecture}, the architecture of this notex build"),
        ));
    }
    file.seek(SeekFrom::Start(0))?;
    Ok(())
}

fn copy_dll(input: &mut File, output: &mut File, length: u64) -> io::Result<()> {
    if io::copy(input, output)? != length {
        return Err(invalid("The plugin DLL changed while it was being copied"));
    }
    Ok(())
}

enum Removal {
    Canceled,
    Pending,
    Removed,
}

fn change_removal(executable: &Path, entry: &Entry) -> io::Result<Removal> {
    let directory = installed_directory(executable, &entry.path)?;
    let directory_handle = &directory.handle;
    let _lock = maintenance_lock(directory_handle)?;
    let marker = entry.path.with_file_name(REMOVAL_MARKER);
    if fs::symlink_metadata(entry.path.with_file_name(UPDATE_MARKER)).is_ok()
        || sidecars::needs_maintenance(&entry.path)
    {
        return Err(invalid(
            "Cancel the pending update before removing this plugin",
        ));
    }
    if entry.pending {
        let file = open_for_delete(&marker)?;
        verify_parent(&file, directory_handle)?;
        delete_file(&file)?;
        return Ok(Removal::Canceled);
    }
    if !entry.loaded {
        let result = open_for_delete(&entry.path).and_then(|file| {
            verify_parent(&file, directory_handle)?;
            verify_identity(&file, &entry.identity)?;
            delete_file(&file)
        });
        match result {
            Ok(()) => return Ok(Removal::Removed),
            Err(error) if file_busy(&error) => {}
            Err(error) => return Err(error),
        }
    }
    let file = open_plain_path(&entry.path, false)?;
    verify_parent(&file, directory_handle)?;
    verify_identity(&file, &entry.identity)?;
    new_file(directory_handle, &marker, |output| {
        output.write_all(&entry.identity)
    })?;
    Ok(Removal::Pending)
}

struct InstalledDirectory {
    _install: File,
    _root: File,
    handle: File,
}

fn installed_directory(executable: &Path, dll: &Path) -> io::Result<InstalledDirectory> {
    let install = installation(executable)?;
    let root = install.join("plugins");
    let directory = dll
        .parent()
        .filter(|path| path.parent() == Some(root.as_path()))
        .ok_or_else(|| invalid("This DLL is outside the installed plugin directory"))?;
    Ok(InstalledDirectory {
        _install: open_directory(&install)?,
        _root: open_directory(&root)?,
        handle: open_directory(directory)?,
    })
}

struct MaintenanceLock(OwnedHandle);

fn maintenance_lock(directory: &File) -> io::Result<MaintenanceLock> {
    let identity = file_identity(directory)?;
    let name = wide(format!(
        "Local\\notex-plugin-maintenance-{:02x?}",
        &identity[4..16]
    ));
    let handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    match unsafe { WaitForSingleObject(handle.as_raw_handle(), 0) } {
        WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(MaintenanceLock(handle)),
        WAIT_TIMEOUT => Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "This plugin is being changed by another notex window",
        )),
        _ => Err(io::Error::last_os_error()),
    }
}

impl Drop for MaintenanceLock {
    fn drop(&mut self) {
        unsafe { ReleaseMutex(self.0.as_raw_handle()) };
    }
}

fn apply_removal(directory: &File, dll: &Path) -> io::Result<()> {
    let marker = dll.with_file_name(REMOVAL_MARKER);
    let marker_file = match open_for_delete(&marker) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    verify_parent(&marker_file, directory)?;
    let expected = read_removal(&marker_file)?;
    match open_for_delete(dll) {
        Ok(file) => {
            verify_parent(&file, directory)?;
            verify_identity(&file, &expected)?;
            delete_file(&file)?;
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    delete_file(&marker_file)
}

fn read_removal(mut file: impl Read) -> io::Result<FileIdentity> {
    let mut expected = FileIdentity::default();
    file.read_exact(&mut expected)?;
    if !expected.starts_with(&MARKER_MAGIC.to_le_bytes()) || file.read(&mut [0])? != 0 {
        return Err(invalid("Invalid pending removal record"));
    }
    Ok(expected)
}

enum Update {
    Pending,
    Replaced,
}

fn stage_update(
    executable: &Path,
    entry: &Entry,
    source: &Path,
    confirm: impl FnOnce() -> bool,
) -> io::Result<Option<Update>> {
    if !source
        .file_name()
        .zip(entry.path.file_name())
        .is_some_and(|(source, installed)| source.eq_ignore_ascii_case(installed))
    {
        return Err(invalid("Choose a replacement DLL with the same file name"));
    }
    let (mut input, length, _) = local_dll(source)?;
    if file_identity(&input)? == entry.identity {
        return Err(invalid(
            "Choose a different DLL file to replace the installed plugin",
        ));
    }
    if !confirm() {
        return Ok(None);
    }
    schedule_update(executable, entry, &mut input, length)?;
    if entry.loaded {
        return Ok(Some(Update::Pending));
    }
    let directory = installed_directory(executable, &entry.path)?;
    let _lock = maintenance_lock(&directory.handle)?;
    match apply_update(&directory.handle, &entry.path) {
        Ok(()) => Ok(Some(Update::Replaced)),
        Err(error) if file_busy(&error) => Ok(Some(Update::Pending)),
        Err(error) => Err(error),
    }
}

fn schedule_update(
    executable: &Path,
    entry: &Entry,
    input: &mut File,
    length: u64,
) -> io::Result<()> {
    let directory = installed_directory(executable, &entry.path)?;
    let directory = &directory.handle;
    let _lock = maintenance_lock(directory)?;
    if [REMOVAL_MARKER, UPDATE_MARKER, UPDATE_BACKUP]
        .into_iter()
        .any(|name| fs::symlink_metadata(entry.path.with_file_name(name)).is_ok())
        || sidecars::needs_maintenance(&entry.path)
    {
        return Err(invalid("This plugin already has a pending change"));
    }
    let current = open_plain_path(&entry.path, false)?;
    verify_parent(&current, directory)?;
    verify_identity(&current, &entry.identity)?;
    new_file(
        directory,
        &entry.path.with_file_name(UPDATE_MARKER),
        |output| {
            output.write_all(&UPDATE_MAGIC)?;
            output.write_all(&entry.identity)?;
            copy_dll(input, output, length)
        },
    )
}

fn read_update(file: &mut File) -> io::Result<(FileIdentity, u64)> {
    let length = file.metadata()?.len().saturating_sub(UPDATE_HEADER);
    let mut magic = [0; 4];
    let mut expected = FileIdentity::default();
    file.read_exact(&mut magic)?;
    file.read_exact(&mut expected)?;
    if magic != UPDATE_MAGIC
        || !expected.starts_with(&MARKER_MAGIC.to_le_bytes())
        || !(1..=MAX_DLL_BYTES).contains(&length)
    {
        return Err(invalid("Invalid pending plugin update"));
    }
    Ok((expected, length))
}

fn optional_delete(path: &Path) -> io::Result<Option<File>> {
    match open_for_delete(path) {
        Ok(file) => Ok(Some(file)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn apply_update(directory: &File, path: &Path) -> io::Result<()> {
    let Some(mut record) = optional_delete(&path.with_file_name(UPDATE_MARKER))? else {
        return Ok(());
    };
    verify_parent(&record, directory)?;
    let (expected, length) = read_update(&mut record)?;
    let backup_path = path.with_file_name(UPDATE_BACKUP);
    let backup = optional_delete(&backup_path)?;
    if let Some(backup) = &backup {
        verify_parent(backup, directory)?;
        verify_identity(backup, &expected)?;
    }
    let mut installed = optional_delete(path)?;
    if let Some(installed) = &mut installed {
        verify_parent(installed, directory)?;
        if file_identity(installed)? != expected {
            if !has_update_contents(&mut record, installed, length)? {
                return Err(invalid(
                    "The installed DLL changed after the update was approved",
                ));
            }
            if let Some(backup) = backup {
                delete_file(&backup)?;
            }
            return delete_file(&record);
        }
    }
    // Exactly one copy of the approved original should still exist.
    if backup.is_some() == installed.is_some() {
        return Err(invalid(
            "Could not identify the original DLL for this update",
        ));
    }

    let replacement = prepare_file(directory, path, |output| {
        record.seek(SeekFrom::Start(UPDATE_HEADER))?;
        copy_dll(&mut record, output, length)?;
        validate_machine(output)
    })?;
    let old = if let Some(installed) = installed {
        rename_new_file(&installed, &backup_path)?;
        installed
    } else {
        backup.expect("original DLL has a verified backup")
    };
    if let Err(error) = replacement.publish(path) {
        return match rename_new_file(&old, path) {
            Ok(()) => Err(error),
            Err(restore) => Err(io::Error::other(format!(
                "{error}\nThe original DLL remains at {}. Restoring it failed with {restore}",
                backup_path.display()
            ))),
        };
    }
    delete_file(&old)?;
    delete_file(&record)
}

fn has_update_contents(record: &mut File, installed: &mut File, length: u64) -> io::Result<bool> {
    if installed.metadata()?.len() != length {
        return Ok(false);
    }
    record.seek(SeekFrom::Start(UPDATE_HEADER))?;
    installed.seek(SeekFrom::Start(0))?;
    let mut expected = vec![0; 64 * 1024];
    let mut actual = vec![0; expected.len()];
    let mut remaining = length;
    while remaining != 0 {
        let count = remaining.min(expected.len() as u64) as usize;
        record.read_exact(&mut expected[..count])?;
        installed.read_exact(&mut actual[..count])?;
        if expected[..count] != actual[..count] {
            return Ok(false);
        }
        remaining -= count as u64;
    }
    Ok(true)
}

fn cancel_update(executable: &Path, entry: &Entry) -> io::Result<()> {
    let directory = installed_directory(executable, &entry.path)?;
    let directory = &directory.handle;
    let _lock = maintenance_lock(directory)?;
    if sidecars::has_pending(&entry.path) {
        return package::cancel_update(executable, &entry.path, directory);
    }
    let mut record = open_for_delete(&entry.path.with_file_name(UPDATE_MARKER))?;
    verify_parent(&record, directory)?;
    if let Some(backup) = optional_delete(&entry.path.with_file_name(UPDATE_BACKUP))? {
        verify_parent(&backup, directory)?;
        let (expected, _) = read_update(&mut record)?;
        verify_identity(&backup, &expected)?;
        rename_new_file(&backup, &entry.path)?;
    }
    delete_file(&record)
}

fn file_busy(error: &io::Error) -> bool {
    matches!(
        error.raw_os_error().map(|error| error as u32),
        Some(ERROR_SHARING_VIOLATION | ERROR_USER_MAPPED_FILE)
    )
}

fn file_identity(file: &File) -> io::Result<FileIdentity> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut identity = FileIdentity::default();
    let fields = [
        MARKER_MAGIC,
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
        info.nFileSizeHigh,
        info.nFileSizeLow,
        info.ftLastWriteTime.dwHighDateTime,
        info.ftLastWriteTime.dwLowDateTime,
    ];
    for (bytes, field) in identity.as_chunks_mut::<4>().0.iter_mut().zip(fields) {
        bytes.copy_from_slice(&field.to_le_bytes());
    }
    Ok(identity)
}

fn verify_identity(file: &File, expected: &FileIdentity) -> io::Result<()> {
    if file_identity(file)? != *expected {
        return Err(io::Error::other(
            "The plugin DLL changed after it was selected for removal",
        ));
    }
    Ok(())
}

fn verify_parent(file: &File, directory: &File) -> io::Result<()> {
    const DIRECTORY_ID_LEN: usize = 16;
    let mut path = vec![0u16; 32_768];
    let length = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            path.as_mut_ptr(),
            path.len() as u32,
            0,
        )
    } as usize;
    if length == 0 {
        return Err(io::Error::last_os_error());
    }
    if length >= path.len() {
        return Err(invalid("Installed plugin path is too long"));
    }
    let path = PathBuf::from(OsString::from_wide(&path[..length]));
    let actual = open_directory_shared(
        path.parent()
            .ok_or_else(|| invalid("Missing plugin directory"))?,
        FILE_SHARE_DELETE,
    )?;
    if file_identity(&actual)?[..DIRECTORY_ID_LEN] != file_identity(directory)?[..DIRECTORY_ID_LEN]
    {
        return Err(invalid("The installed plugin directory changed"));
    }
    Ok(())
}

fn create_directory(path: &Path) -> io::Result<File> {
    match fs::create_dir(path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    open_directory(path)
}

fn open_directory(path: &Path) -> io::Result<File> {
    open_directory_shared(path, 0)
}

fn open_directory_shared(path: &Path, share: u32) -> io::Result<File> {
    // Permit writes to children, while holding the directory against rename.
    let directory = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | share)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?;
    let metadata = directory.metadata()?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(invalid("Expected an ordinary installed plugin directory"));
    }
    Ok(directory)
}

fn open_for_delete(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .access_mode(GENERIC_READ | DELETE)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(invalid("Expected an ordinary installed plugin file"));
    }
    Ok(file)
}

fn delete_file(file: &File) -> io::Result<()> {
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    if unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            (&raw const disposition).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn new_file(
    directory: &File,
    destination: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    prepare_file(directory, destination, write)?.publish(destination)
}

struct StagedFile {
    file: File,
    published: bool,
}

impl StagedFile {
    fn publish(mut self, destination: &Path) -> io::Result<()> {
        rename_new_file(&self.file, destination)?;
        self.published = true;
        Ok(())
    }
}

impl Drop for StagedFile {
    fn drop(&mut self) {
        if !self.published {
            let _ = delete_file(&self.file);
        }
    }
}

fn prepare_file(
    directory: &File,
    destination: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<StagedFile> {
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    let file = loop {
        let counter = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let temp =
            destination.with_file_name(format!(".notex-{}-{counter}.tmp", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
            .share_mode(FILE_SHARE_READ)
            .create_new(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(temp)
        {
            Ok(file) => break file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let mut staged = StagedFile {
        file,
        published: false,
    };
    verify_parent(&staged.file, directory)?;
    write(&mut staged.file)?;
    staged.file.sync_all()?;
    Ok(staged)
}

fn rename_new_file(file: &File, destination: &Path) -> io::Result<()> {
    let name = wide(destination.as_os_str());
    let name_offset = std::mem::offset_of!(FILE_RENAME_INFO, FileName);
    let name_length = (name.len() - 1) * size_of::<u16>();
    let bytes = (name_offset + name_length + size_of::<u16>()).max(size_of::<FILE_RENAME_INFO>());
    // FILE_RENAME_INFO ends in a variable-length UTF-16 name.
    let mut buffer = vec![0usize; bytes.div_ceil(size_of::<usize>())];
    let buffer = buffer.as_mut_ptr().cast::<u8>();
    let info = buffer.cast::<FILE_RENAME_INFO>();
    unsafe {
        (*info).FileNameLength = name_length as u32;
        std::ptr::copy_nonoverlapping(name.as_ptr(), buffer.add(name_offset).cast(), name.len());
        if SetFileInformationByHandle(
            file.as_raw_handle(),
            FileRenameInfo,
            info.cast(),
            bytes as u32,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

fn installation(executable: &Path) -> io::Result<PathBuf> {
    executable
        .canonicalize()?
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| invalid("The executable has no installation directory"))
}

fn valid_module_name(name: &OsStr) -> bool {
    let Some(name) = name.to_str() else {
        return false;
    };
    let device = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    !name.is_empty()
        && name.encode_utf16().count() <= 180
        && !name.starts_with(['.', ' '])
        && !name.ends_with(['.', ' '])
        && !name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*'])
        && !name.chars().any(char::is_control)
        && !name.eq_ignore_ascii_case("config")
        && !name.eq_ignore_ascii_case("disabled")
        && !matches!(
            device.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !["COM", "LPT"].into_iter().any(|prefix| {
            device.strip_prefix(prefix).is_some_and(|suffix| {
                matches!(
                    suffix,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        })
}

fn dll_name(stem: &OsStr) -> OsString {
    let mut name = stem.to_os_string();
    name.push(".dll");
    name
}

fn wide(value: impl AsRef<OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain([0]).collect()
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn dll_version(path: &Path) -> Option<String> {
    let name = wide(path.as_os_str());
    let bytes = unsafe { GetFileVersionInfoSizeW(name.as_ptr(), null_mut()) };
    if bytes == 0 || bytes > 1024 * 1024 {
        return None;
    }
    let mut data = vec![0u8; bytes as usize];
    let mut info = null_mut();
    let mut length = 0;
    unsafe {
        if GetFileVersionInfoW(name.as_ptr(), 0, bytes, data.as_mut_ptr().cast()) == 0
            || VerQueryValueW(data.as_ptr().cast(), w!("\\"), &mut info, &mut length) == 0
            || info.is_null()
            || length < size_of::<VS_FIXEDFILEINFO>() as u32
        {
            return None;
        }
        let offset = info.addr().checked_sub(data.as_ptr().addr())?;
        if offset.checked_add(size_of::<VS_FIXEDFILEINFO>())? > data.len() {
            return None;
        }
        let version = info.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        (version.dwSignature == 0xfeef04bd).then(|| {
            format!(
                "{}.{}.{}.{}",
                version.dwFileVersionMS >> 16,
                version.dwFileVersionMS & 0xffff,
                version.dwFileVersionLS >> 16,
                version.dwFileVersionLS & 0xffff,
            )
        })
    }
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, lparam as _) };
        crate::dark_mode::style_dialog(window);
        let state = unsafe { &*(lparam as *const RefCell<Admin<'_>>) };
        render(window, &state.borrow(), 0);
        return 1;
    }
    if message == WM_CLOSE || (message == WM_COMMAND && wparam as u16 == IDCANCEL as u16) {
        unsafe { EndDialog(window, IDCANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND || unsafe { InSendMessageEx(null_mut()) } != ISMEX_NOSEND {
        return 0;
    }
    let state = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const RefCell<Admin<'_>>;
    let Some(state) = (unsafe { state.as_ref() }) else {
        return 0;
    };
    let Ok(mut state) = state.try_borrow_mut() else {
        return 0;
    };
    let list = unsafe { GetDlgItem(window, LIST) };
    let selected = unsafe { SendMessageW(list, LB_GETCURSEL, 0, 0) };
    let result = match i32::from(wparam as u16) {
        LIST => {
            update_actions(window, state.entries.get(selected as usize));
            return 1;
        }
        INSTALL => install_from_dialog(window, &state.executable),
        REMOVE => {
            let Some(entry) = state.entries.get(selected as usize) else {
                return 0;
            };
            remove_from_dialog(window, &state.executable, entry)
        }
        UPDATE => {
            let Some(entry) = state.entries.get(selected as usize) else {
                return 0;
            };
            update_from_dialog(window, &state.executable, entry)
        }
        CATALOG => {
            match catalog::show(window, &state.executable, &state.entries) {
                Ok(true) => unsafe { EndDialog(window, IDRETRY as isize) },
                Ok(false) => 0,
                Err(error) => {
                    catalog::show_error(window, error);
                    0
                }
            };
            if let Ok(entries) = inventory(&state.executable, state.loaded) {
                state.entries = entries;
                render(window, &state, selected.max(0) as usize);
            }
            return 1;
        }
        _ => return 0,
    };
    let status = match result {
        Ok(None) => return 1,
        Ok(Some(status)) => Some(status),
        Err(error) => {
            show_error(window, error);
            None
        }
    };
    match inventory(&state.executable, state.loaded) {
        Ok(entries) => {
            state.entries = entries;
            render(window, &state, selected.max(0) as usize);
            if let Some(status) = status {
                let status = wide(status);
                unsafe { SetDlgItemTextW(window, STATUS, status.as_ptr()) };
            }
        }
        Err(error) => show_error(window, error),
    }
    1
}

fn render(window: HWND, state: &Admin<'_>, selected: usize) {
    let list = unsafe { GetDlgItem(window, LIST) };
    unsafe { SendMessageW(list, LB_RESETCONTENT, 0, 0) };
    for entry in &state.entries {
        let name = entry.path.file_name().unwrap_or_default().to_string_lossy();
        let status = if entry.pending {
            "Pending removal"
        } else if entry.update {
            "Pending update"
        } else if entry.loaded {
            "Loaded"
        } else {
            "Installed"
        };
        let version = dll_version(&entry.path).unwrap_or_else(|| "—".to_owned());
        let label = wide(format!("{name}    {version}    {status}"));
        unsafe { SendMessageW(list, LB_ADDSTRING, 0, label.as_ptr() as LPARAM) };
    }
    let selected = selected.min(state.entries.len().saturating_sub(1));
    unsafe { SendMessageW(list, LB_SETCURSEL, selected, 0) };
    update_actions(window, state.entries.get(selected));
}

fn update_actions(window: HWND, entry: Option<&Entry>) {
    let remove_label = if entry.is_some_and(|entry| entry.pending) {
        w!("Cancel removal")
    } else {
        w!("&Remove")
    };
    let update_label = if entry.is_some_and(|entry| entry.update) {
        w!("Cancel update")
    } else {
        w!("&Replace DLL…")
    };
    unsafe {
        let remove = GetDlgItem(window, REMOVE);
        let update = GetDlgItem(window, UPDATE);
        SetWindowTextW(remove, remove_label);
        SetWindowTextW(update, update_label);
        EnableWindow(remove, i32::from(entry.is_some_and(|entry| !entry.update)));
        EnableWindow(update, i32::from(entry.is_some_and(|entry| !entry.pending)));
    }
}

fn install_from_dialog(owner: HWND, executable: &Path) -> io::Result<Option<&'static str>> {
    let Some(source) = choose_dll(owner)? else {
        return Ok(None);
    };
    let message = format!(
        "Install the selected DLL?\n\n{}\n\nContinue only if you trust this plugin. Loading a plugin runs its code in notex.",
        source.display()
    );
    let installed = install_dll(executable, &source, || confirm(owner, &message))?;
    Ok(installed.then_some("Installed. Enable installed plugins when you next start notex."))
}

fn remove_from_dialog(
    owner: HWND,
    executable: &Path,
    entry: &Entry,
) -> io::Result<Option<&'static str>> {
    if !entry.pending {
        let message = if entry.loaded {
            format!(
                "Remove this loaded plugin at the next primary notex startup?\n\n{}",
                entry.path.display()
            )
        } else {
            format!(
                "Remove this installed plugin DLL?\n\n{}",
                entry.path.display()
            )
        };
        if !confirm(owner, &message) {
            return Ok(None);
        }
    }
    let status = match change_removal(executable, entry)? {
        Removal::Canceled => "Pending removal canceled.",
        Removal::Pending => "Removal scheduled for the next primary notex startup.",
        Removal::Removed => "Plugin DLL removed.",
    };
    Ok(Some(status))
}

fn update_from_dialog(
    owner: HWND,
    executable: &Path,
    entry: &Entry,
) -> io::Result<Option<&'static str>> {
    if entry.update {
        cancel_update(executable, entry)?;
        return Ok(Some("Pending update canceled."));
    }
    let Some(source) = choose_dll(owner)? else {
        return Ok(None);
    };
    let message = format!(
        "Replace the installed plugin DLL?\n\n{}\n\nContinue only if you trust this DLL. Loaded plugins are replaced on the next primary notex startup.",
        source.display()
    );
    let result = stage_update(executable, entry, &source, || confirm(owner, &message))?;
    Ok(result.map(|result| match result {
        Update::Pending => "Replacement scheduled for the next primary notex startup.",
        Update::Replaced => "Plugin DLL replaced.",
    }))
}

fn choose_dll(owner: HWND) -> io::Result<Option<PathBuf>> {
    choose_file(
        owner,
        w!("Plugin DLLs (*.dll)\0*.dll\0"),
        w!("Choose a trusted plugin DLL"),
    )
}

fn choose_file(owner: HWND, filter: *const u16, title: *const u16) -> io::Result<Option<PathBuf>> {
    let mut path = vec![0u16; 32_768];
    let mut settings = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: filter,
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as u32,
        lpstrTitle: title,
        Flags: OFN_EXPLORER
            | OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_DONTADDTORECENT,
        ..OPENFILENAMEW::default()
    };
    if unsafe { GetOpenFileNameW(&mut settings) } == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 {
            Ok(None)
        } else {
            Err(io::Error::other(format!(
                "The file chooser returned error {error:#x}"
            )))
        };
    }
    let end = path
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(path.len());
    Ok(Some(PathBuf::from(OsString::from_wide(&path[..end]))))
}

fn confirm(owner: HWND, message: &str) -> bool {
    let message = wide(message);
    unsafe {
        crate::confirmation::message_box(
            owner,
            message.as_ptr(),
            w!("Plugins Admin"),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        ) == IDYES
    }
}

fn show_error(owner: HWND, error: io::Error) {
    let message = wide(format!(
        "Could not change the installed plugins.\n\n{error}"
    ));
    unsafe {
        crate::confirmation::message_box(
            owner,
            message.as_ptr(),
            w!("Plugins Admin"),
            MB_OK | MB_ICONERROR,
        )
    };
}

fn dialog_template() -> Vec<u32> {
    let visible = WS_CHILD | WS_VISIBLE;
    let input = visible | WS_TABSTOP;
    make_dialog_template(
        "Plugins Admin",
        [304, 177],
        &[
            (
                visible,
                [8, 8, 288, 12],
                u16::MAX,
                0x82,
                "Installed plugins",
            ),
            (
                input | WS_BORDER | WS_VSCROLL | LBS_NOTIFY as u32,
                [8, 23, 288, 96],
                LIST as u16,
                0x83,
                "",
            ),
            (visible, [8, 120, 288, 16], STATUS as u16, 0x82, ""),
            (
                input,
                [8, 137, 81, 14],
                INSTALL as u16,
                0x80,
                "&Install DLL…",
            ),
            (input, [96, 137, 81, 14], REMOVE as u16, 0x80, "&Remove"),
            (
                input,
                [182, 137, 56, 14],
                UPDATE as u16,
                0x80,
                "&Replace DLL…",
            ),
            (
                input,
                [8, 155, 90, 14],
                CATALOG as u16,
                0x80,
                "&Browse Catalog…",
            ),
            (
                input | BS_DEFPUSHBUTTON as u32,
                [242, 137, 54, 14],
                IDCANCEL as u16,
                0x80,
                "Close",
            ),
        ],
    )
}

type DialogItem<'a> = (u32, [u16; 4], u16, u16, &'a str);

fn make_dialog_template(title: &str, size: [u16; 2], controls: &[DialogItem<'_>]) -> Vec<u32> {
    let mut words = Vec::new();
    write_dword(
        &mut words,
        WS_POPUP | WS_CAPTION | WS_SYSMENU | (DS_CENTER | DS_MODALFRAME | DS_SETFONT) as u32,
    );
    write_dword(&mut words, 0);
    words.extend([controls.len() as u16, 0, 0, size[0], size[1], 0, 0]);
    words.extend(wide(title));
    words.push(9);
    words.extend(wide("Segoe UI"));
    for &(style, geometry, id, class, label) in controls {
        if !words.len().is_multiple_of(2) {
            words.push(0);
        }
        write_dword(&mut words, style);
        write_dword(&mut words, 0);
        words.extend(geometry);
        words.extend([id, u16::MAX, class]);
        words.extend(wide(label));
        words.push(0);
    }
    words
        .chunks(2)
        .map(|pair| u32::from(pair[0]) | (u32::from(*pair.get(1).unwrap_or(&0)) << 16))
        .collect()
}

fn write_dword(words: &mut Vec<u16>, value: u32) {
    words.extend([value as u16, (value >> 16) as u16]);
}
