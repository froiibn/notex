use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

use crate::recovery_settings::BackupMode;

pub fn backup_previous(
    path: &Path,
    mode: BackupMode,
    custom_directory: Option<&Path>,
) -> io::Result<Option<PathBuf>> {
    if mode == BackupMode::None {
        return Ok(None);
    }
    let path = std::path::absolute(path)?;
    let name = path.file_name().ok_or_else(invalid_path)?;
    if name.encode_wide().any(|unit| matches!(unit, 0 | 58)) {
        return Err(invalid_path());
    }
    let source = match fs::canonicalize(&path) {
        Ok(source) => source,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let directory = match custom_directory {
        Some(directory) => {
            fs::create_dir_all(directory)?;
            fs::canonicalize(directory)?
        }
        None => {
            let directory = fs::canonicalize(path.parent().ok_or_else(invalid_path)?)?;
            if mode == BackupMode::Verbose {
                let directory = directory.join("notex-backup");
                match fs::create_dir(&directory) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(error),
                }
                let metadata = fs::symlink_metadata(&directory)?;
                if !metadata.is_dir()
                    || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
                {
                    return Err(invalid_path());
                }
                directory
            } else {
                directory
            }
        }
    };

    let staged = StagedCopy::new(&directory)?;
    let source_lock = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&source)?;
    let metadata = source_lock.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(invalid_path());
    }
    // Windows fs::copy copies the file as-is, including alternate data streams.
    fs::copy(&source, &staged.file)?;
    drop(source_lock);
    OpenOptions::new()
        .write(true)
        .open(&staged.file)?
        .sync_all()?;
    if mode == BackupMode::Simple {
        let mut backup_name = name.to_owned();
        backup_name.push(".bak");
        let destination = directory.join(backup_name);
        match fs::symlink_metadata(&destination) {
            Ok(metadata)
                if !metadata.is_file()
                    || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 =>
            {
                return Err(invalid_path());
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        publish(&staged.file, &destination, MOVEFILE_REPLACE_EXISTING)?;
        return Ok(Some(destination));
    }

    let timestamp = timestamp();
    for collision in 0..1_000 {
        let mut backup_name: OsString = name.to_owned();
        backup_name.push(".");
        backup_name.push(&timestamp);
        if collision > 0 {
            backup_name.push(format!(".{collision}"));
        }
        backup_name.push(".bak");
        let destination = directory.join(backup_name);
        match publish(&staged.file, &destination, 0) {
            Ok(()) => return Ok(Some(destination)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "Could not allocate a unique file backup",
    ))
}

struct StagedCopy {
    directory: PathBuf,
    file: PathBuf,
}

impl StagedCopy {
    fn new(directory: &Path) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let pid = std::process::id();
        for _ in 0..128 {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let directory = directory.join(format!(".notex-backup-{pid}-{serial}.tmp"));
            match fs::create_dir(&directory) {
                Ok(()) => {
                    let file = directory.join("original");
                    return Ok(Self { directory, file });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Could not stage the file backup",
        ))
    }
}

impl Drop for StagedCopy {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.file);
        let _ = fs::remove_dir(&self.directory);
    }
}

fn publish(source: &Path, destination: &Path, flags: u32) -> io::Result<()> {
    let source: Vec<_> = source.as_os_str().encode_wide().chain([0]).collect();
    let destination: Vec<_> = destination.as_os_str().encode_wide().chain([0]).collect();
    // The staged file and its destination are on the same volume. Publish it
    // only after the complete copy is flushed.
    let moved = unsafe {
        MoveFileExW(
            source.as_ptr(),
            destination.as_ptr(),
            flags | MOVEFILE_WRITE_THROUGH,
        )
    };
    if moved == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn timestamp() -> String {
    let mut time = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut time) };
    format!(
        "{:04}-{:02}-{:02}_{:02}{:02}{:02}",
        time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond,
    )
}

fn invalid_path() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "Invalid file backup path")
}
