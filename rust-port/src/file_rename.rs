use std::ffi::{OsString, c_void};
use std::fs::{self, File, OpenOptions};
use std::io;
use std::mem::ManuallyDrop;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use windows_sys::Win32::Foundation::{
    ERROR_INVALID_FUNCTION, ERROR_INVALID_PARAMETER, ERROR_NOT_SAME_DEVICE, ERROR_NOT_SUPPORTED,
    HANDLE, HWND, LPARAM, WPARAM,
};
use windows_sys::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, COPY_FILE_FAIL_IF_EXISTS, CopyFileExW, DELETE,
    FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_BASIC_INFO, FILE_DISPOSITION_INFO,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_INFO, FILE_READ_ATTRIBUTES, FILE_READ_DATA,
    FILE_RENAME_INFO, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_WRITE_DATA,
    FileBasicInfo, FileDispositionInfo, FileIdInfo, FileRenameInfo, FileRenameInfoEx,
    GetFileInformationByHandle, GetFileInformationByHandleEx, PROGRESS_CANCEL, PROGRESS_QUIET,
    SetFileInformationByHandle,
};
use windows_sys::Win32::UI::Controls::Dialogs::{
    CDM_GETSPEC, CDN_FILEOK, CommDlgExtendedError, GetSaveFileNameW, OFN_DONTADDTORECENT,
    OFN_ENABLEHOOK, OFN_EXPLORER, OFN_NOCHANGEDIR, OFN_NODEREFERENCELINKS, OFN_NOTESTFILECREATE,
    OFN_PATHMUSTEXIST, OFNOTIFYW, OPENFILENAMEW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetParent, SendMessageW, WM_NOTIFY};
use windows_sys::core::w;

const MAX_PATH_UNITS: usize = 32_768;

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Identity {
    Extended(u64, [u8; 16]),
    Legacy(u32, u32, u32),
}

impl Identity {
    pub(crate) fn read(file: &File) -> io::Result<Self> {
        let mut info = FILE_ID_INFO::default();
        if unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileIdInfo,
                (&raw mut info).cast(),
                size_of::<FILE_ID_INFO>() as u32,
            )
        } != 0
        {
            return Ok(Self::Extended(
                info.VolumeSerialNumber,
                info.FileId.Identifier,
            ));
        }
        let error = io::Error::last_os_error();
        if !matches!(
            error.raw_os_error().map(|code| code as u32),
            Some(ERROR_INVALID_FUNCTION | ERROR_INVALID_PARAMETER | ERROR_NOT_SUPPORTED)
        ) {
            return Err(error);
        }
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self::Legacy(
            info.dwVolumeSerialNumber,
            info.nFileIndexHigh,
            info.nFileIndexLow,
        ))
    }

    pub(crate) fn differs_from(self, other: Self) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other) && self != other
    }
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct FileState {
    identity: Identity,
    length: u64,
    last_write: i64,
    changed: i64,
    attributes: u32,
}

impl FileState {
    pub(crate) fn same_file(self, other: Self) -> bool {
        self.identity == other.identity
    }

    pub(crate) fn same_content_state(self, other: Self) -> bool {
        self.identity == other.identity && self.length == other.length
            && self.last_write == other.last_write
    }

    pub(crate) fn read(file: &File) -> io::Result<Self> {
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Expected an ordinary file",
            ));
        }
        let mut info = FILE_BASIC_INFO::default();
        if unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileBasicInfo,
                (&raw mut info).cast(),
                size_of::<FILE_BASIC_INFO>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            identity: Identity::read(file)?,
            length: metadata.len(),
            last_write: info.LastWriteTime,
            changed: info.ChangeTime,
            attributes: info.FileAttributes,
        })
    }

    pub(crate) fn matches_stamp(self, stamp: crate::session::FileStamp) -> bool {
        self.length == stamp.length() && self.last_write as u64 == stamp.last_write()
    }

    pub(crate) fn matches_while_locked(self, state: Self) -> bool {
        self == Self {
            changed: self.changed,
            ..state
        }
    }
}

#[derive(Clone, Copy)]
enum Target {
    Vacant,
    CaseOnly,
    Replace(FileState),
}

pub struct Plan {
    source: Source,
    destination: PathBuf,
    target: Target,
}

pub struct Source {
    path: PathBuf,
    original: FileState,
}

impl Source {
    pub fn capture(path: &Path) -> io::Result<Self> {
        let path = ordinary_file_path(path)?;
        let original = FileState::read(&inspect(&path)?)?;
        Ok(Self { path, original })
    }

    pub fn pick_destination(&self, owner: HWND) -> io::Result<Option<PathBuf>> {
        let mut typed = vec![0u16; MAX_PATH_UNITS];
        let mut filename = vec![0u16; MAX_PATH_UNITS];
        if let Some(name) = self.path.file_name() {
            for (slot, unit) in filename
                .iter_mut()
                .take(MAX_PATH_UNITS - 1)
                .zip(name.encode_wide())
            {
                *slot = unit;
            }
        }
        let directory: Option<Vec<_>> = self
            .path
            .parent()
            .map(|path| path.as_os_str().encode_wide().chain([0]).collect());
        let filter = crate::ui_text::file_filter("All files (*.*)\0*.*\0");
        let mut dialog = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: owner,
            lpstrFilter: filter.as_ptr(),
            nFilterIndex: 1,
            lpstrFile: filename.as_mut_ptr(),
            nMaxFile: MAX_PATH_UNITS as u32,
            lpstrInitialDir: directory
                .as_ref()
                .map_or(std::ptr::null(), |path| path.as_ptr()),
            lpstrTitle: crate::ui_text::tr_w(w!("Rename File")),
            Flags: OFN_ENABLEHOOK
                | OFN_EXPLORER
                | OFN_NOCHANGEDIR
                | OFN_PATHMUSTEXIST
                | OFN_DONTADDTORECENT
                | OFN_NODEREFERENCELINKS
                | OFN_NOTESTFILECREATE,
            lCustData: typed.as_mut_ptr() as LPARAM,
            lpfnHook: Some(collect_typed_name),
            ..Default::default()
        };
        if unsafe { GetSaveFileNameW(&mut dialog) } == 0 {
            let code = unsafe { CommDlgExtendedError() };
            return if code == 0 {
                Ok(None)
            } else {
                Err(io::Error::other(format!("File dialog error (0x{code:X})")))
            };
        }
        let mut selected = PathBuf::from(OsString::from_wide(before_nul(&filename)));
        let typed = OsString::from_wide(before_nul(&typed));
        if let Some(name) = Path::new(&typed).file_name() {
            let candidate = selected.with_file_name(name);
            if case_only(&selected, &candidate) {
                selected = candidate;
            }
        }
        Ok(Some(selected))
    }

    pub fn plan(self, destination: &Path) -> io::Result<Plan> {
        let destination = ordinary_file_path(destination)?;
        self.verify(&inspect(&self.path)?)?;
        let target = match inspect(&destination) {
            Ok(file) => {
                let state = FileState::read(&file)?;
                if state.identity == self.original.identity {
                    if !case_only(&self.path, &destination) {
                        return Err(io::Error::new(
                            io::ErrorKind::AlreadyExists,
                            "The destination refers to the same file",
                        ));
                    }
                    Target::CaseOnly
                } else if state.attributes & FILE_ATTRIBUTE_READONLY != 0 {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "The destination is read-only",
                    ));
                } else {
                    Target::Replace(state)
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Target::Vacant,
            Err(error) => return Err(error),
        };
        Ok(Plan {
            source: self,
            destination,
            target,
        })
    }

    fn verify(&self, file: &File) -> io::Result<()> {
        if FileState::read(file)? != self.original {
            return Err(io::Error::other(
                "The source changed while choosing its new name",
            ));
        }
        Ok(())
    }
}

impl Plan {
    pub fn requires_confirmation(&self) -> bool {
        matches!(self.target, Target::Replace(_))
    }

    pub fn replaces_file_at(&self, path: &Path) -> bool {
        let Target::Replace(expected) = self.target else {
            return false;
        };
        OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .open(path)
            .and_then(|file| Identity::read(&file))
            .is_ok_and(|identity| identity == expected.identity)
    }

    pub fn execute(self) -> io::Result<()> {
        let source = open_ordinary_path(
            &self.source.path,
            DELETE | FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ,
        )?;
        self.source.verify(&source)?;
        if let Target::Replace(expected) = self.target {
            // Keep conventional opens for reading, writing, and replacing the destination
            // out of the validation window. POSIX rename requires this handle to share delete.
            let target = match open_ordinary_path(
                &self.destination,
                FILE_READ_DATA | FILE_READ_ATTRIBUTES,
                FILE_SHARE_DELETE,
            ) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    return Err(target_changed());
                }
                result => result?,
            };
            if FileState::read(&target)? != expected {
                return Err(target_changed());
            }
            if let Err(error) = rename_by_handle(&source, &self.destination, true) {
                if error.raw_os_error() == Some(ERROR_NOT_SAME_DEVICE as i32) {
                    return self.move_across_volumes(&source);
                }
                return Err(error);
            }
        } else if let Err(error) = rename_by_handle(&source, &self.destination, false) {
            if matches!(self.target, Target::Vacant)
                && error.raw_os_error() == Some(ERROR_NOT_SAME_DEVICE as i32)
            {
                return self.move_across_volumes(&source);
            }
            return Err(error);
        }
        Ok(())
    }

    fn move_across_volumes(&self, source: &File) -> io::Result<()> {
        if self.source.original.attributes & FILE_ATTRIBUTE_READONLY != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "The read-only source cannot be removed after copying it",
            ));
        }
        let mut stage = MoveStage::new(&self.destination)?;
        let staged_path = stage.path.join("file");
        copy_verified(&self.source, &staged_path)?;
        self.source.verify(source)?;
        let backup = if let Target::Replace(expected) = self.target {
            // Preserve the confirmed destination by linking its original file
            // object before publishing the replacement in a single rename.
            let path = stage.path.join("original");
            fs::hard_link(&self.destination, &path)?;
            let file = open_ordinary_path(
                &path,
                DELETE | FILE_READ_ATTRIBUTES,
                FILE_SHARE_READ | FILE_SHARE_DELETE,
            )?;
            if !expected.matches_while_locked(FileState::read(&file)?) {
                return Err(target_changed());
            }
            Some(file)
        } else {
            None
        };
        let staged = open_ordinary_path(
            &staged_path,
            DELETE | FILE_READ_ATTRIBUTES | FILE_WRITE_DATA,
            FILE_SHARE_READ,
        )?;
        staged.sync_all()?;
        let installed_identity = Identity::read(&staged)?;
        if let Target::Replace(expected) = self.target
            && !expected.matches_while_locked(FileState::read(&inspect(&self.destination)?)?)
        {
            return Err(target_changed());
        }
        rename_by_handle(&staged, &self.destination, backup.is_some())?;
        // Publish the copy before removing the original. An interrupted move
        // can leave two copies, and an ordinary deletion error rolls back the
        // published copy by handle without touching an unrelated destination.
        if let Err(error) = delete_by_handle(source) {
            let rollback = if let Some(backup) = backup {
                // Keep the installed file locked against moves through the
                // successful path. Rollback needs delete sharing to replace it.
                drop(staged);
                restore_move_destination(&backup, &self.destination, installed_identity)
            } else {
                delete_by_handle(&staged)
            };
            return match rollback {
                Ok(()) => Err(error),
                Err(rollback) => {
                    stage.keep_original = matches!(self.target, Target::Replace(_));
                    let location = if stage.keep_original {
                        format!(
                            ". The previous destination is saved at {}",
                            stage.path.join("original").display()
                        )
                    } else {
                        String::new()
                    };
                    Err(io::Error::other(format!(
                        "Could not remove the source ({error}) or roll back the copy at {} ({rollback}){location}",
                        self.destination.display(),
                    )))
                }
            };
        }
        Ok(())
    }
}

struct MoveStage {
    path: PathBuf,
    keep_original: bool,
}

impl MoveStage {
    fn new(destination: &Path) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let parent = destination.parent().ok_or_else(target_changed)?;
        for _ in 0..128 {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!(".notex-move-{}-{id}.tmp", std::process::id()));
            if path
                .as_os_str()
                .eq_ignore_ascii_case(destination.as_os_str())
            {
                continue;
            }
            match fs::create_dir(&path) {
                Ok(()) => {
                    return Ok(Self {
                        path,
                        keep_original: false,
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Unable to create a temporary move directory",
        ))
    }
}

impl Drop for MoveStage {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.path.join("file"));
        if !self.keep_original {
            let _ = fs::remove_file(self.path.join("original"));
        }
        let _ = fs::remove_dir(&self.path);
    }
}

fn restore_move_destination(
    backup: &File,
    destination: &Path,
    installed: Identity,
) -> io::Result<()> {
    if Identity::read(&inspect(destination)?)? != installed {
        return Err(target_changed());
    }
    rename_by_handle(backup, destination, true)
}

fn copy_verified(source: &Source, target: &Path) -> io::Result<()> {
    struct Verification {
        expected: FileState,
        matched: bool,
    }

    unsafe extern "system" fn check_source(
        _: i64,
        _: i64,
        _: i64,
        _: i64,
        _: u32,
        _: u32,
        file: HANDLE,
        _: HANDLE,
        data: *const c_void,
    ) -> u32 {
        // CopyFileEx owns the handle and calls this synchronously. Verify the
        // actual copy source in case a parent directory redirected the path.
        let file = ManuallyDrop::new(unsafe { File::from_raw_handle(file) });
        let verification = unsafe { &mut *data.cast_mut().cast::<Verification>() };
        verification.matched =
            FileState::read(&file).is_ok_and(|state| state == verification.expected);
        if verification.matched {
            PROGRESS_QUIET
        } else {
            PROGRESS_CANCEL
        }
    }

    let mut verification = Verification {
        expected: source.original,
        matched: false,
    };
    let source_path: Vec<_> = source.path.as_os_str().encode_wide().chain([0]).collect();
    let target_path: Vec<_> = target.as_os_str().encode_wide().chain([0]).collect();
    if unsafe {
        CopyFileExW(
            source_path.as_ptr(),
            target_path.as_ptr(),
            Some(check_source),
            (&raw mut verification).cast(),
            std::ptr::null_mut(),
            COPY_FILE_FAIL_IF_EXISTS,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    if !verification.matched {
        return Err(io::Error::other(
            "Could not verify the source of the file copy",
        ));
    }
    Ok(())
}

pub(crate) fn delete_by_handle(file: &File) -> io::Result<()> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    if unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            (&raw const info).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

unsafe extern "system" fn collect_typed_name(
    window: HWND,
    message: u32,
    _wparam: WPARAM,
    lparam: LPARAM,
) -> usize {
    if message == WM_NOTIFY && lparam != 0 {
        let notice = lparam as *const OFNOTIFYW;
        unsafe {
            if (*notice).hdr.code == CDN_FILEOK {
                let name = (*(*notice).lpOFN).lCustData as *mut u16;
                let size = SendMessageW(
                    GetParent(window),
                    CDM_GETSPEC,
                    MAX_PATH_UNITS,
                    name as LPARAM,
                );
                if size <= 0 || size as usize > MAX_PATH_UNITS {
                    *name = 0;
                }
            }
        }
    }
    0
}

fn before_nul(name: &[u16]) -> &[u16] {
    &name[..name
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(name.len())]
}

fn ordinary_file_path(path: &Path) -> io::Result<PathBuf> {
    let path = std::path::absolute(path)?;
    if path.components().any(|component| {
        matches!(component, std::path::Component::Normal(name) if name.encode_wide().any(|unit| unit == u16::from(b':')))
    }) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Alternate data streams cannot be renamed through the file picker",
        ));
    }
    Ok(path)
}

fn target_changed() -> io::Error {
    io::Error::other("The destination changed while waiting for confirmation")
}

fn inspect(path: &Path) -> io::Result<File> {
    open_ordinary_path(
        path,
        FILE_READ_ATTRIBUTES,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
    )
}

fn open_ordinary_path(path: &Path, access: u32, share: u32) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(access)
        .share_mode(share)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

fn case_only(source: &Path, destination: &Path) -> bool {
    let Some((source_name, destination_name)) = source.file_name().zip(destination.file_name())
    else {
        return false;
    };
    if source_name == destination_name {
        return false;
    }
    let source_name: Vec<_> = source_name.encode_wide().collect();
    let destination_name: Vec<_> = destination_name.encode_wide().collect();
    let equal = unsafe {
        CompareStringOrdinal(
            source_name.as_ptr(),
            source_name.len() as i32,
            destination_name.as_ptr(),
            destination_name.len() as i32,
            1,
        ) == CSTR_EQUAL
    };
    equal
        && source.canonicalize().is_ok_and(|source| {
            destination
                .canonicalize()
                .is_ok_and(|target| source == target)
        })
}

fn rename_by_handle(file: &File, destination: &Path, replace: bool) -> io::Result<()> {
    const REPLACE_IF_EXISTS: u32 = 1;
    const POSIX_SEMANTICS: u32 = 2;
    let name: Vec<_> = destination.as_os_str().encode_wide().chain([0]).collect();
    let name_offset = std::mem::offset_of!(FILE_RENAME_INFO, FileName);
    let name_length = (name.len() - 1) * size_of::<u16>();
    let bytes = (name_offset + name_length + size_of::<u16>()).max(size_of::<FILE_RENAME_INFO>());
    let mut storage = vec![0usize; bytes.div_ceil(size_of::<usize>())];
    let buffer = storage.as_mut_ptr().cast::<u8>();
    let info = buffer.cast::<FILE_RENAME_INFO>();
    unsafe {
        (*info).FileNameLength = name_length as u32;
        std::ptr::copy_nonoverlapping(name.as_ptr(), buffer.add(name_offset).cast(), name.len());
        let class = if replace {
            (*info).Anonymous.Flags = REPLACE_IF_EXISTS | POSIX_SEMANTICS;
            FileRenameInfoEx
        } else {
            FileRenameInfo
        };
        if SetFileInformationByHandle(file.as_raw_handle(), class, info.cast(), bytes as u32) == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
