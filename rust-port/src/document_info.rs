use std::fmt::Write;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::ptr::null;

use windows_sys::Win32::Foundation::{FILETIME, HWND, SYSTEMTIME};
use windows_sys::Win32::Globalization::{DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx};
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_OK, SendMessageW};
use windows_sys::core::w;

use crate::editor::Editor;

pub const SUMMARY: u16 = 44049;

const SCI_GETLINECOUNT: u32 = 2154;
const SCI_SELECTIONISRECTANGLE: u32 = 2372;
const SCI_GETSELECTIONS: u32 = 2570;
const SCI_GETSELECTIONNSTART: u32 = 2585;
const SCI_GETSELECTIONNEND: u32 = 2587;

pub fn show_summary(owner: HWND, editor: &Editor, path: Option<&Path>) -> io::Result<()> {
    let document = editor.text().map_err(io::Error::other)?;
    let mut summary = String::new();
    if let Some(path) = path
        && let Ok(metadata) = std::fs::metadata(path)
    {
        let _ = writeln!(summary, "Full file path: {}", path.display());
        if let Some(created) = local_file_time(metadata.creation_time()) {
            let _ = writeln!(summary, "Created: {created}");
        }
        if let Some(modified) = local_file_time(metadata.last_write_time()) {
            let _ = writeln!(summary, "Modified: {modified}");
        }
        summary.push('\n');
    }
    let lines = query(editor, SCI_GETLINECOUNT, 0);
    let characters = character_count(document.as_bytes());
    let words = document
        .split(|character| " \t\\.,;:!?()+\r\n-*/=[]{}&~\"'`|@$%<>^".contains(character))
        .filter(|word| !word.is_empty())
        .count();
    let selections = query(editor, SCI_GETSELECTIONS, 0);
    let mut selected_bytes = 0;
    let mut selected_characters = 0;
    let mut selected_ranges = 0;
    for index in 0..selections {
        let start = query(editor, SCI_GETSELECTIONNSTART, index).min(document.len());
        let end = query(editor, SCI_GETSELECTIONNEND, index).min(document.len());
        if start < end {
            selected_ranges += 1;
            selected_bytes += end - start;
            selected_characters += character_count(&document.as_bytes()[start..end]);
        }
    }
    if selected_ranges != 0 && query(editor, SCI_SELECTIONISRECTANGLE, 0) != 0 {
        selected_ranges = 1;
    }
    let _ = write!(
        summary,
        "Characters (without line endings): {characters}\nWords: {words}\nLines: {lines}\n\
         Document length: {} bytes\n{selected_characters} selected characters \
         ({selected_bytes} bytes) in {selected_ranges} ranges",
        document.len()
    );
    let text: Vec<u16> = crate::ui_text::tr_lines(&summary).encode_utf16().chain([0]).collect();
    unsafe { crate::confirmation::message_box(owner, text.as_ptr(), w!("Summary"), MB_OK) };
    Ok(())
}

fn query(editor: &Editor, message: u32, index: usize) -> usize {
    unsafe { SendMessageW(editor.hwnd(), message, index, 0) }.max(0) as usize
}

fn character_count(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .filter(|&&byte| byte & 0xc0 != 0x80 && !matches!(byte, b'\r' | b'\n'))
        .count()
}

fn local_file_time(ticks: u64) -> Option<String> {
    let time = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    let mut date = [0; 128];
    let mut clock = [0; 128];
    unsafe {
        if FileTimeToSystemTime(&time, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(null(), &utc, &mut local) == 0
        {
            return None;
        }
        let date_len = GetDateFormatEx(
            null(),
            DATE_SHORTDATE,
            &local,
            null(),
            date.as_mut_ptr(),
            date.len() as i32,
            null(),
        );
        let time_len = GetTimeFormatEx(
            null(),
            0,
            &local,
            null(),
            clock.as_mut_ptr(),
            clock.len() as i32,
        );
        if date_len <= 1 || time_len <= 1 {
            return None;
        }
        Some(format!(
            "{} {}",
            String::from_utf16_lossy(&date[..date_len as usize - 1]),
            String::from_utf16_lossy(&clock[..time_len as usize - 1])
        ))
    }
}
