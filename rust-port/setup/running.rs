//! Finds the NoteX processes that run from the folders setup changes and closes them.
//! A running NoteX.exe cannot be replaced or removed, so setup closes it first, the way
//! File → Exit does: NoteX saves its session and asks about unsaved documents itself.
#![allow(non_snake_case)]
use std::ffi::c_void;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

type H = *mut c_void;

const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const SYNCHRONIZE: u32 = 0x0010_0000;
const WAIT_OBJECT_0: u32 = 0;
const WM_COMMAND: u32 = 0x0111;
/// NoteX's File → Exit. Unlike WM_CLOSE it is not turned into "close to the tray".
const EXIT: usize = 104;
/// The class of the NoteX main window (`identity::WINDOW_CLASS`).
const MAIN_WINDOW_CLASS: &str = "notex";

#[link(name = "kernel32")]
unsafe extern "system" {
    fn K32EnumProcesses(processes: *mut u32, size: u32, needed: *mut u32) -> i32;
    fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> H;
    fn QueryFullProcessImageNameW(process: H, flags: u32, name: *mut u16, size: *mut u32) -> i32;
    fn WaitForSingleObject(handle: H, milliseconds: u32) -> u32;
    fn CloseHandle(handle: H) -> i32;
    fn GetCurrentProcessId() -> u32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumWindows(callback: unsafe extern "system" fn(H, isize) -> i32, data: isize) -> i32;
    fn GetWindowThreadProcessId(window: H, process_id: *mut u32) -> u32;
    fn GetClassNameW(window: H, name: *mut u16, size: i32) -> i32;
    fn PostMessageW(window: H, message: u32, w: usize, l: isize) -> i32;
}

/// A running process, held open so that its ID cannot be reused while setup waits.
pub struct Process {
    pub id: u32,
    handle: H,
}

// A process handle may be waited on from any thread.
unsafe impl Send for Process {}

impl Drop for Process {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.handle) };
    }
}

impl Process {
    fn ended(&self, milliseconds: u32) -> bool {
        unsafe { WaitForSingleObject(self.handle, milliseconds) == WAIT_OBJECT_0 }
    }
}

/// The processes, other than setup itself, whose executable is `file_name` in one of
/// `directories`.
pub fn find_in(directories: &[PathBuf], file_name: &str) -> Vec<Process> {
    let mut ids = vec![0u32; 4096];
    let mut needed = 0u32;
    let listed = unsafe { K32EnumProcesses(ids.as_mut_ptr(), (ids.len() * 4) as u32, &mut needed) } != 0;
    if !listed {
        return Vec::new();
    }
    ids.truncate(needed as usize / 4);
    let own = unsafe { GetCurrentProcessId() };
    ids.into_iter()
        .filter(|&id| id != 0 && id != own)
        .filter_map(|id| {
            let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, id) };
            if handle.is_null() {
                return None;
            }
            let process = Process { id, handle };
            let path = image_path(process.handle)?;
            let matches = path.file_name().is_some_and(|name| name.eq_ignore_ascii_case(file_name))
                && path.parent().is_some_and(|parent| directories.iter().any(|directory| same_directory(parent, directory)));
            (matches && !process.ended(0)).then_some(process)
        })
        .collect()
}

/// The running NoteX copies of `directories`.
pub fn find(directories: &[PathBuf]) -> Vec<Process> {
    find_in(directories, "NoteX.exe")
}

fn image_path(process: H) -> Option<PathBuf> {
    let mut buffer = vec![0u16; 32_768];
    let mut size = buffer.len() as u32;
    if unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut size) } == 0 {
        return None;
    }
    Some(PathBuf::from(std::ffi::OsString::from_wide(&buffer[..size as usize])))
}

/// Paths compared as Windows compares them: without case and a trailing separator.
pub fn same_directory(left: &Path, right: &Path) -> bool {
    let normal = |path: &Path| path.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    normal(left) == normal(right)
}

/// Asks every NoteX window of `processes` to exit and waits up to `timeout` for the
/// processes to end. NoteX may ask about unsaved documents meanwhile. True when all
/// ended; false when one stayed open (its user kept it open, or it runs in another
/// Windows session, where setup cannot reach its windows).
pub fn close(processes: &[Process], timeout: Duration) -> bool {
    if processes.is_empty() {
        return true;
    }
    let ids: Vec<u32> = processes.iter().map(|process| process.id).collect();
    for window in main_windows(&ids) {
        unsafe { PostMessageW(window, WM_COMMAND, EXIT, 0) };
    }
    let deadline = Instant::now() + timeout;
    processes.iter().all(|process| {
        let left = deadline.saturating_duration_since(Instant::now());
        process.ended(left.as_millis().min(u128::from(u32::MAX - 1)) as u32)
    })
}

fn main_windows(ids: &[u32]) -> Vec<H> {
    struct Search<'a> {
        ids: &'a [u32],
        windows: Vec<H>,
    }
    unsafe extern "system" fn visit(window: H, data: isize) -> i32 {
        let search = unsafe { &mut *(data as *mut Search) };
        let mut id = 0;
        unsafe { GetWindowThreadProcessId(window, &mut id) };
        if search.ids.contains(&id) {
            let mut class = [0u16; 64];
            let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) }.max(0) as usize;
            if String::from_utf16_lossy(&class[..length]) == MAIN_WINDOW_CLASS {
                search.windows.push(window);
            }
        }
        1
    }
    let mut search = Search { ids, windows: Vec::new() };
    unsafe { EnumWindows(visit, (&raw mut search) as isize) };
    search.windows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directories_compare_without_case_and_trailing_separator() {
        assert!(same_directory(Path::new(r"C:\Program Files\NoteX"), Path::new(r"c:\program files\notex\")));
        assert!(same_directory(Path::new("C:/Tools/NoteX"), Path::new(r"C:\Tools\NoteX")));
        assert!(!same_directory(Path::new(r"C:\Program Files\NoteX"), Path::new(r"C:\Program Files\NoteX2")));
    }

    #[test]
    fn finds_a_running_executable_by_its_folder() {
        let system = std::env::var_os("SystemRoot").map(|root| PathBuf::from(root).join("System32")).unwrap();
        let mut child = std::process::Command::new(system.join("PING.EXE"))
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let found = find_in(std::slice::from_ref(&system), "ping.exe");
        let other = find_in(&[PathBuf::from(r"C:\Not\There")], "ping.exe");
        let _ = child.kill();
        let _ = child.wait();
        assert!(found.iter().any(|process| process.id == child.id()));
        assert!(other.is_empty());
        // A process without a NoteX window is not closed by setup: it reports it.
        let found: Vec<Process> = found.into_iter().filter(|process| process.id == child.id()).collect();
        assert!(close(&found, Duration::from_millis(2000)), "the killed process has ended");
    }
}
