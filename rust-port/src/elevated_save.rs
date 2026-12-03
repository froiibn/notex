//! A one-operation UAC helper. No document contents or request files touch disk.
use crate::{
    document::{self, SaveTarget},
    file_rename::Identity,
};
use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    io::{self, Write},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::OpenOptionsExt,
    },
    path::{Component, Path, Prefix},
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::{CloseHandle, DuplicateHandle, HANDLE, HWND, INVALID_HANDLE_VALUE},
        Storage::FileSystem::FILE_SHARE_READ,
        System::{Diagnostics::ToolHelp::*, Memory::*, Threading::*},
        UI::{
            Shell::{
                SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
                ShellExecuteExW,
            },
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

const COMMAND: &str = "--notex-elevated-save";
const MAGIC: &[u8; 8] = b"NTXSAVE2";
const MAX_HEADER: usize = 1024 * 1024;
const CHUNK_SIZE: usize = 8 * 1024 * 1024;
const MAX_CHUNKS: usize = 16_384;

struct Handle(HANDLE);
impl Handle {
    fn new(raw: HANDLE) -> io::Result<Self> {
        if raw.is_null() || raw == INVALID_HANDLE_VALUE {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
struct View(MEMORY_MAPPED_VIEW_ADDRESS);
impl View {
    fn read(mapping: HANDLE, length: usize) -> io::Result<Self> {
        let raw = unsafe { MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, length) };
        if raw.Value.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            UnmapViewOfFile(self.0);
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    path: Vec<u16>,
    approval: Vec<u8>,
    chunks: Vec<Chunk>,
    length: u64,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Chunk {
    handle: usize,
    length: usize,
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "Invalid elevated save request")
}

fn local_path(path: &Path) -> bool {
    matches!(path.components().next(), Some(Component::Prefix(prefix))
        if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
        && path.is_absolute()
        && !path.as_os_str().encode_wide().any(|unit| unit == 0)
}

// Each section is populated once, then all writable handles/views are closed.
// Only read-only anonymous handles remain while consent/helper execution runs.
struct Frozen {
    mapping: Handle,
    length: usize,
    _chunks: Vec<Handle>,
}

fn readonly(writable: Handle) -> io::Result<Handle> {
    let mut read_only = null_mut();
    if unsafe {
        DuplicateHandle(
            GetCurrentProcess(),
            writable.0,
            GetCurrentProcess(),
            &mut read_only,
            FILE_MAP_READ,
            0,
            0,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Handle::new(read_only)
}

fn writable(length: usize) -> io::Result<(Handle, View)> {
    let length64 = length as u64;
    let section = Handle::new(unsafe {
        CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            null(),
            PAGE_READWRITE,
            (length64 >> 32) as u32,
            length64 as u32,
            null(),
        )
    })?;
    let raw = unsafe { MapViewOfFile(section.0, FILE_MAP_WRITE, 0, 0, length) };
    if raw.Value.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok((section, View(raw)))
}

fn freeze(bytes: &[u8]) -> io::Result<Handle> {
    let (section, view) = writable(bytes.len())?;
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), view.0.Value.cast(), bytes.len());
    }
    drop(view);
    readonly(section)
}

#[derive(Default)]
struct ChunkWriter {
    current: Option<(Handle, View)>,
    used: usize,
    length: u64,
    chunks: Vec<Chunk>,
    handles: Vec<Handle>,
}
impl ChunkWriter {
    fn finish_chunk(&mut self) -> io::Result<()> {
        if let Some((section, view)) = self.current.take() {
            drop(view);
            let handle = readonly(section)?;
            self.chunks.push(Chunk {
                handle: handle.0 as usize,
                length: self.used,
            });
            self.handles.push(handle);
            self.used = 0;
        }
        Ok(())
    }
}
impl Write for ChunkWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.is_empty() {
            return Ok(0);
        }
        if self.current.is_none() {
            if self.handles.len() == MAX_CHUNKS {
                return Err(io::Error::new(
                    io::ErrorKind::OutOfMemory,
                    "Elevated save section handle limit reached",
                ));
            }
            self.current = Some(writable(CHUNK_SIZE)?);
        }
        let count = bytes.len().min(CHUNK_SIZE - self.used);
        let length = self.length.checked_add(count as u64).ok_or_else(invalid)?;
        let view = &self.current.as_ref().unwrap().1;
        unsafe {
            std::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                view.0.Value.cast::<u8>().add(self.used),
                count,
            );
        }
        self.used += count;
        self.length = length;
        if self.used == CHUNK_SIZE {
            self.finish_chunk()?;
        }
        Ok(count)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn prepare(
    path: &Path,
    approval: &SaveTarget,
    write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<Frozen> {
    if !local_path(path) || !local_path(approval.destination()) {
        return Err(invalid());
    }
    let mut writer = ChunkWriter::default();
    write(&mut writer)?;
    writer.finish_chunk()?;
    let header = serde_json::to_vec(&Request {
        path: path.as_os_str().encode_wide().collect(),
        approval: approval.snapshot()?,
        chunks: writer.chunks,
        length: writer.length,
    })
    .map_err(io::Error::other)?;
    if header.len() > MAX_HEADER {
        return Err(invalid());
    }
    let mut packet = Vec::with_capacity(16 + header.len());
    packet.extend_from_slice(MAGIC);
    packet.extend_from_slice(&(header.len() as u64).to_le_bytes());
    packet.extend_from_slice(&header);
    Ok(Frozen {
        mapping: freeze(&packet)?,
        length: packet.len(),
        _chunks: writer.handles,
    })
}

fn duplicate(parent: HANDLE, raw: usize) -> io::Result<Handle> {
    if raw == 0 {
        return Err(invalid());
    }
    let mut handle = null_mut();
    if unsafe {
        DuplicateHandle(
            parent,
            raw as HANDLE,
            GetCurrentProcess(),
            &mut handle,
            FILE_MAP_READ,
            0,
            0,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Handle::new(handle)
}

fn request(packet: &[u8]) -> io::Result<(std::path::PathBuf, SaveTarget, Request)> {
    if packet.len() < 16 || &packet[..8] != MAGIC {
        return Err(invalid());
    }
    let length = usize::try_from(u64::from_le_bytes(packet[8..16].try_into().unwrap()))
        .map_err(|_| invalid())?;
    if length > MAX_HEADER || length != packet.len() - 16 {
        return Err(invalid());
    }
    let request: Request = serde_json::from_slice(&packet[16..]).map_err(|_| invalid())?;
    if request.path.is_empty() || request.path.len() > 32_767 || request.path.contains(&0) {
        return Err(invalid());
    }
    let path = std::path::PathBuf::from(OsString::from_wide(&request.path));
    let approval = SaveTarget::from_snapshot(&request.approval)?;
    if !local_path(&path) || !local_path(approval.destination()) {
        return Err(invalid());
    }
    let mut total = 0u64;
    if request.chunks.len() > MAX_CHUNKS {
        return Err(invalid());
    }
    let mut handles = std::collections::HashSet::new();
    for chunk in &request.chunks {
        if chunk.length == 0
            || chunk.length > CHUNK_SIZE
            || chunk.handle == 0
            || !handles.insert(chunk.handle)
        {
            return Err(invalid());
        }
        total = total.checked_add(chunk.length as u64).ok_or_else(invalid)?;
    }
    if total != request.length {
        return Err(invalid());
    }
    Ok((path, approval, request))
}

fn perform(parent: HANDLE, packet: &[u8]) -> io::Result<()> {
    let (path, approval, request) = request(packet)?;
    document::save_with_writer(&path, Some(&approval), |writer| {
        for chunk in request.chunks {
            let section = duplicate(parent, chunk.handle)?;
            let view = View::read(section.0, chunk.length)?;
            writer.write_all(unsafe {
                std::slice::from_raw_parts(view.0.Value.cast(), chunk.length)
            })?;
        }
        Ok(())
    })
}

fn process_path(process: HANDLE) -> io::Result<std::path::PathBuf> {
    let mut path = vec![0; 32_768];
    let mut length = path.len() as u32;
    if unsafe { QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(OsString::from_wide(&path[..length as usize]).into())
}

fn verified_parent(expected: u32) -> io::Result<Handle> {
    let snapshot = Handle::new(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) })?;
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut found = unsafe { Process32FirstW(snapshot.0, &mut entry) } != 0;
    let current = unsafe { GetCurrentProcessId() };
    while found && entry.th32ProcessID != current {
        found = unsafe { Process32NextW(snapshot.0, &mut entry) } != 0;
    }
    if !found || expected == 0 || entry.th32ParentProcessID != expected {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let parent = Handle::new(unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_DUP_HANDLE,
            0,
            expected,
        )
    })?;
    let parent_file = File::open(process_path(parent.0)?)?;
    let own_file = File::open(std::env::current_exe()?)?;
    if Identity::read(&parent_file)? != Identity::read(&own_file)? {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(parent)
}

fn helper(args: &[OsString]) -> io::Result<()> {
    if !is_elevated()? {
        return Err(invalid());
    }
    receive(args)
}

fn receive(args: &[OsString]) -> io::Result<()> {
    if args.len() != 3 {
        return Err(invalid());
    }
    let number = |index: usize| {
        args[index]
            .to_str()
            .and_then(|text| text.parse::<u64>().ok())
            .ok_or_else(invalid)
    };
    let parent_id = u32::try_from(number(0)?).map_err(|_| invalid())?;
    let raw = usize::try_from(number(1)?).map_err(|_| invalid())?;
    let length = usize::try_from(number(2)?).map_err(|_| invalid())?;
    if !(16..=MAX_HEADER + 16).contains(&length) {
        return Err(invalid());
    }
    let parent = verified_parent(parent_id)?;
    let mapping = duplicate(parent.0, raw)?;
    let view = View::read(mapping.0, length)?;
    perform(parent.0, unsafe {
        std::slice::from_raw_parts(view.0.Value.cast(), length)
    })
}

pub fn dispatch() -> Option<u32> {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new(COMMAND)) {
        return None;
    }
    Some(match helper(&args.collect::<Vec<_>>()) {
        Ok(()) => 0,
        Err(error) => error.raw_os_error().filter(|&code| code > 0).unwrap_or(1) as u32,
    })
}

fn is_elevated() -> io::Result<bool> {
    use windows_sys::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    let mut raw = null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let token = Handle::new(raw)?;
    let mut elevation = TOKEN_ELEVATION::default();
    let mut length = 0;
    if unsafe {
        GetTokenInformation(
            token.0,
            TokenElevation,
            (&raw mut elevation).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut length,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(elevation.TokenIsElevated != 0)
}

pub fn retry(
    owner: HWND,
    path: &Path,
    bytes: &[u8],
    approval: &SaveTarget,
    error: io::Error,
) -> io::Result<bool> {
    retry_with_writer(owner, path, approval, error, |writer| {
        writer.write_all(bytes)
    })
}

pub fn retry_with_writer(
    owner: HWND,
    path: &Path,
    approval: &SaveTarget,
    error: io::Error,
    write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<bool> {
    if error.raw_os_error() != Some(5) || is_elevated()? || !local_path(path) {
        return Err(error);
    }
    let prompt: Vec<u16> = format!("Windows denied access to {}.\n\nSave this file with administrator permission? Your other documents will stay in this window.", path.display()).encode_utf16().chain([0]).collect();
    if unsafe {
        crate::confirmation::message_box(
            owner,
            prompt.as_ptr(),
            w!("Save with administrator permission"),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        )
    } != IDYES
    {
        return Ok(false);
    }
    let frozen = prepare(path, approval, write)?;
    let length = frozen.length;
    let executable = std::env::current_exe()?;
    // Keep the image used for UAC consent from being replaced during this save.
    let _image_guard = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&executable)?;
    let file: Vec<u16> = executable.as_os_str().encode_wide().chain([0]).collect();
    let parameters: Vec<u16> = format!(
        "{COMMAND} {} {} {length}",
        std::process::id(),
        frozen.mapping.0 as usize
    )
    .encode_utf16()
    .chain([0])
    .collect();
    let mut launch = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        hwnd: owner,
        lpVerb: w!("runas"),
        lpFile: file.as_ptr(),
        lpParameters: parameters.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    if unsafe { ShellExecuteExW(&mut launch) } == 0 {
        let error = io::Error::last_os_error();
        return if error.raw_os_error() == Some(1223) {
            Ok(false)
        } else {
            Err(error)
        };
    }
    let child = Handle::new(launch.hProcess)?;
    if unsafe { WaitForSingleObject(child.0, INFINITE) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let mut code = 0;
    if unsafe { GetExitCodeProcess(child.0, &mut code) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if code != 0 {
        return Err(io::Error::other(format!(
            "Administrator save failed (Windows error {code}). The document remains unsaved."
        )));
    }
    Ok(true)
}

#[cfg(test)]
#[path = "../tests/elevated_save_stream_tests.rs"]
mod tests;
