use std::io;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HGLOBAL, HWND};
use windows_sys::Win32::Globalization::GetACP;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW;
use windows_sys::core::w;

use crate::document::{self, Encoding};

pub const PASTE_HTML: u16 = 42038;
pub const PASTE_RTF: u16 = 42039;
pub const COPY_BINARY: u16 = 42048;
pub const CUT_BINARY: u16 = 42049;
pub const PASTE_BINARY: u16 = 42050;
const CF_TEXT: u32 = 1;
const CF_UNICODETEXT: u32 = 13;
const BINARY_LENGTH_NAME: *const u16 = w!("notex Binary Length");
const MAX_BYTES: usize = 64 * 1024 * 1024;
const SCI_GETREADONLY: u32 = 2140;
const SCI_SETTARGETRANGE: u32 = 2686;
const SCI_REPLACETARGET: u32 = 2194;
const SCI_ADDTEXT: u32 = 2001;
const SCI_GETRANGEPOINTER: u32 = 2643;
const SCI_REPLACESEL: u32 = 2170;
const SCI_GETTEXTLENGTH: u32 = 2183;
const SCI_SETSTATUS: u32 = 2382;
const SCI_GETSTATUS: u32 = 2383;
const SCI_GETEOLMODE: u32 = 2030;
const SCI_BEGINUNDOACTION: u32 = 2078;
const SCI_ENDUNDOACTION: u32 = 2079;
const SCI_GETSELECTIONMODE: u32 = 2423;
const SCI_GETSELECTIONS: u32 = 2570;
const SCI_SETSELECTIONNSTART: u32 = 2584;
const SCI_GETSELECTIONNSTART: u32 = 2585;
const SCI_SETSELECTIONNEND: u32 = 2586;
const SCI_GETSELECTIONNEND: u32 = 2587;

pub fn paste_column_into_stream(owner: HWND, editor: HWND) -> io::Result<bool> {
    let send = |message, wparam, lparam| unsafe { SendMessageW(editor, message, wparam, lparam) };
    let selections = send(SCI_GETSELECTIONS, 0, 0).max(0) as usize;
    if selections <= 1 || send(SCI_GETREADONLY, 0, 0) != 0 || send(SCI_GETSELECTIONMODE, 0, 0) != 0
    {
        return Ok(false);
    }
    let column = register(w!("MSDEVColumnSelect"))?;
    if unsafe { IsClipboardFormatAvailable(column) } == 0 {
        return Ok(false);
    }
    let Some(text) = (|| {
        let Ok(_clipboard) = Clipboard::open(owner) else {
            return Ok(None);
        };
        if unsafe { IsClipboardFormatAvailable(column) } == 0 {
            return Ok(None);
        }
        read_bytes(CF_UNICODETEXT, MAX_BYTES + 2)
    })()?
    else {
        return Ok(false);
    };
    let units: Vec<_> = text
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_le_bytes)
        .take_while(|&unit| unit != 0)
        .collect();
    if units.is_empty() {
        return Ok(false);
    }
    paste_column_text(editor, selections, &String::from_utf16_lossy(&units))?;
    Ok(true)
}

fn paste_column_text(editor: HWND, selections: usize, text: &str) -> io::Result<()> {
    let send = |message, wparam, lparam| unsafe { SendMessageW(editor, message, wparam, lparam) };
    let eol = match send(SCI_GETEOLMODE, 0, 0) {
        1 => "\r",
        2 => "\n",
        _ => "\r\n",
    };
    let delimiter = ["\r\n", "\n", "\r"]
        .into_iter()
        .find(|delimiter| text.contains(delimiter))
        .unwrap_or(eol);
    let rows: Vec<_> = text
        .strip_suffix(delimiter)
        .unwrap_or(text)
        .split(delimiter)
        .collect();
    let used = rows.len().min(selections);
    let group_size = rows.len() / used;
    let remainder = rows.len() % used;
    let mut offset = 0;
    send(SCI_BEGINUNDOACTION, 0, 0);
    let result = (|| {
        for index in 0..used {
            let end_row = offset + group_size + if index + 1 == used { remainder } else { 0 };
            let replacement = rows[offset..end_row].join(eol);
            offset = end_row;
            let start = send(SCI_GETSELECTIONNSTART, index, 0).max(0) as usize;
            let end = send(SCI_GETSELECTIONNEND, index, 0);
            send(SCI_SETTARGETRANGE, start, end);
            let written = send(
                SCI_REPLACETARGET,
                replacement.len(),
                replacement.as_ptr() as isize,
            );
            if written != replacement.len() as isize {
                return Err(io::Error::other("Could not paste the clipboard column"));
            }
            let caret = start + written as usize;
            send(SCI_SETSELECTIONNSTART, index, caret as isize);
            send(SCI_SETSELECTIONNEND, index, caret as isize);
        }
        Ok(())
    })();
    send(SCI_ENDUNDOACTION, 0, 0);
    result
}

pub fn command(command: u16, owner: HWND, editor: HWND, encoding: Encoding) -> io::Result<()> {
    let send = |message, wparam, lparam| unsafe { SendMessageW(editor, message, wparam, lparam) };
    if command != COPY_BINARY && send(SCI_GETREADONLY, 0, 0) != 0 {
        return Ok(());
    }
    if matches!(command, COPY_BINARY | CUT_BINARY) {
        let Some(bytes) = selected_binary(editor)? else {
            return Ok(());
        };
        let mut data = Block::from_bytes(&bytes)?;
        let length_bytes = ((bytes.len() - 1) as u32).to_le_bytes();
        let mut size = Block::from_bytes(&length_bytes)?;
        let mut legacy_size = Block::from_bytes(&length_bytes)?;
        let length_format = register(BINARY_LENGTH_NAME)?;
        let legacy_length_format = legacy_binary_length_format()?;
        let _clipboard = Clipboard::open(owner)?;
        if unsafe { EmptyClipboard() } == 0 {
            return Err(io::Error::last_os_error());
        }
        size.publish(length_format)?;
        legacy_size.publish(legacy_length_format)?;
        data.publish(CF_TEXT)?;
        if command == COPY_BINARY {
            return Ok(());
        }
        drop(_clipboard);
        return replace_selection_bytes(editor, Vec::new());
    }

    let format = match command {
        PASTE_HTML => register(w!("HTML Format"))?,
        PASTE_RTF => register(w!("Rich Text Format"))?,
        _ => CF_TEXT,
    };
    let (bytes, length) = {
        let _clipboard = Clipboard::open(owner)?;
        let Some(bytes) = read_bytes(format, MAX_BYTES + 1)? else {
            return Ok(());
        };
        let length = if command == PASTE_BINARY {
            let length = match read_bytes(register(BINARY_LENGTH_NAME)?, 32)? {
                Some(size) => Some(size),
                None => read_bytes(legacy_binary_length_format()?, 32)?,
            };
            length
                .as_deref()
                .and_then(|size| size.get(..4))
                .map(|size| u32::from_le_bytes(size.try_into().expect("4-byte length")) as usize)
        } else {
            None
        };
        (bytes, length)
    };
    let legacy = match encoding {
        Encoding::Ansi(_)
        | Encoding::CodePage(_)
        | Encoding::Windows1252
        | Encoding::Windows949
            if command == PASTE_BINARY =>
        {
            encoding
        }
        _ => Encoding::Ansi(unsafe { GetACP() } as u16),
    };
    replace_selection_bytes(editor, paste_data(bytes, length, legacy)?)
}

fn selected_binary(editor: HWND) -> io::Result<Option<Vec<u8>>> {
    let get = |message, index| unsafe { SendMessageW(editor, message, index, 0) }.max(0) as usize;
    let count = get(SCI_GETSELECTIONS, 0);
    let separator: &[u8] = match (count > 1, get(SCI_GETEOLMODE, 0)) {
        (true, 1) => b"\r",
        (true, 2) => b"\n",
        (true, _) => b"\r\n",
        (false, _) => b"",
    };
    let mut ranges = Vec::new();
    let mut bound = 0usize;
    for index in 0..count {
        let start = get(SCI_GETSELECTIONNSTART, index);
        let end = get(SCI_GETSELECTIONNEND, index).max(start);
        bound = bound
            .saturating_add(end - start)
            .saturating_add(separator.len());
        if bound > MAX_BYTES {
            return Err(io::Error::other(
                "Selection exceeds the clipboard size limit",
            ));
        }
        ranges.push((start, end));
    }
    if ranges.iter().all(|&(start, end)| start == end) {
        return Ok(None);
    }
    if get(SCI_GETSELECTIONMODE, 0) == 1 {
        ranges.sort_unstable();
    }
    let mut bytes = Vec::with_capacity(bound + 1);
    for (start, end) in ranges {
        let length = end - start;
        if length != 0 {
            let pointer =
                unsafe { SendMessageW(editor, SCI_GETRANGEPOINTER, start, length as isize) }
                    as *const u8;
            if pointer.is_null() {
                return Err(io::Error::other("Could not read the selection"));
            }
            // Read before sending another message. The normal selection-text
            // API substitutes spaces for embedded NULs.
            bytes.extend_from_slice(unsafe { std::slice::from_raw_parts(pointer, length) });
        }
        bytes.extend_from_slice(separator);
    }
    bytes.push(0);
    Ok(Some(bytes))
}

fn replace_selection_bytes(editor: HWND, mut bytes: Vec<u8>) -> io::Result<()> {
    let send = |message, wparam, lparam| unsafe { SendMessageW(editor, message, wparam, lparam) };
    send(SCI_SETSTATUS, 0, 0);
    let inserted = if bytes.contains(&0) {
        // Scintilla's selection replacement takes a C string. Keep the clear
        // and length-delimited insertion together in one undo action.
        send(SCI_BEGINUNDOACTION, 0, 0);
        send(SCI_REPLACESEL, 0, c"".as_ptr() as isize);
        let cleared = send(SCI_GETTEXTLENGTH, 0, 0);
        send(SCI_ADDTEXT, bytes.len(), bytes.as_ptr() as isize);
        let inserted = send(SCI_GETTEXTLENGTH, 0, 0) - cleared == bytes.len() as isize;
        send(SCI_ENDUNDOACTION, 0, 0);
        inserted
    } else {
        bytes.push(0);
        send(SCI_REPLACESEL, 0, bytes.as_ptr() as isize);
        true
    };
    if inserted && send(SCI_GETSTATUS, 0, 0) == 0 {
        Ok(())
    } else {
        Err(io::Error::other(
            "Could not replace the selection with clipboard data",
        ))
    }
}

fn paste_data(
    mut bytes: Vec<u8>,
    binary_length: Option<usize>,
    legacy: Encoding,
) -> io::Result<Vec<u8>> {
    let length = binary_length.unwrap_or_else(|| {
        bytes
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(bytes.len())
    });
    if length > bytes.len() || length > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid clipboard data length",
        ));
    }
    bytes.truncate(length);
    if binary_length.is_some() {
        return Ok(bytes);
    }
    match String::from_utf8(bytes) {
        Ok(text) => Ok(text.into_bytes()),
        Err(error) => Ok(document::decode(error.as_bytes(), legacy)?.into_bytes()),
    }
}

fn legacy_binary_length_format() -> io::Result<u32> {
    // The registered name is a clipboard protocol identifier for legacy editors.
    register(w!("Notepad++ Binary Length"))
}

fn register(name: *const u16) -> io::Result<u32> {
    let format = unsafe { RegisterClipboardFormatW(name) };
    if format == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(format)
    }
}

fn read_bytes(format: u32, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let memory = unsafe { GetClipboardData(format) };
    if memory.is_null() {
        return Ok(None);
    }
    let size = unsafe { GlobalSize(memory) };
    if size > limit {
        return Err(io::Error::other("Clipboard data exceeds the size limit"));
    }
    let pointer = unsafe { GlobalLock(memory) }.cast::<u8>();
    if pointer.is_null() {
        return Err(io::Error::last_os_error());
    }
    let bytes = unsafe { std::slice::from_raw_parts(pointer, size) }.to_vec();
    unsafe { GlobalUnlock(memory) };
    Ok(Some(bytes))
}

struct Clipboard;

impl Clipboard {
    fn open(owner: HWND) -> io::Result<Self> {
        if unsafe { OpenClipboard(owner) } == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self)
        }
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

struct Block(HGLOBAL);

impl Block {
    fn from_bytes(bytes: &[u8]) -> io::Result<Self> {
        let block = Self(unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) });
        if block.0.is_null() {
            return Err(io::Error::last_os_error());
        }
        let pointer = unsafe { GlobalLock(block.0) }.cast::<u8>();
        if pointer.is_null() {
            return Err(io::Error::last_os_error());
        }
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), pointer, bytes.len());
            GlobalUnlock(block.0);
        }
        Ok(block)
    }

    fn publish(&mut self, format: u32) -> io::Result<()> {
        if unsafe { SetClipboardData(format, self.0) }.is_null() {
            return Err(io::Error::last_os_error());
        }
        self.0 = null_mut();
        Ok(())
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { windows_sys::Win32::Foundation::GlobalFree(self.0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unicode_search::tests::{send, set_text, with_native_window};

    fn contents(editor: HWND) -> Vec<u8> {
        let length = send(editor, SCI_GETTEXTLENGTH, 0, 0) as usize;
        let pointer = send(editor, SCI_GETRANGEPOINTER, 0, length as isize) as *const u8;
        unsafe { std::slice::from_raw_parts(pointer, length) }.to_vec()
    }

    #[test]
    fn a_binary_length_preserves_invalid_utf8_and_embedded_nuls() {
        let bytes = [0xff, 0, 0x80, 0];
        let encoding = Encoding::Windows1252;
        assert_eq!(
            paste_data(bytes.to_vec(), Some(3), encoding).unwrap(),
            bytes[..3]
        );
        assert!(paste_data(bytes.to_vec(), Some(5), encoding).is_err());
        assert_eq!(
            paste_data(bytes.to_vec(), None, encoding).unwrap(),
            "ÿ".as_bytes()
        );
    }

    #[test]
    fn column_rows_replace_stream_selections_without_losing_remainders() {
        with_native_window(|editor| {
            let original = b"aa\r\nbb\r\ncc";
            set_text(editor, original);
            send(editor, 2031, 0, 0); // SCI_SETEOLMODE, CRLF.
            send(editor, 2175, 0, 0); // SCI_EMPTYUNDOBUFFER.
            send(editor, 2160, 0, 2); // SCI_SETSEL.
            send(editor, 2573, 6, 4); // SCI_ADDSELECTION.
            assert_eq!(send(editor, SCI_GETSELECTIONS, 0, 0), 2);
            paste_column_text(editor, 2, "가\n나\n다\n").unwrap();
            assert_eq!(contents(editor), "가\r\n나\r\n다\r\ncc".as_bytes());
            assert_eq!(send(editor, SCI_GETSELECTIONNSTART, 0, 0), 3);
            assert_eq!(send(editor, SCI_GETSELECTIONNSTART, 1, 0), 13);
            send(editor, 2176, 0, 0); // SCI_UNDO.
            assert_eq!(contents(editor), original);
        });
    }

    #[test]
    fn binary_copy_and_paste_use_the_native_multiple_selection() {
        with_native_window(|editor| {
            let original = b"a\0b\r\nkeep\r\ncde";
            set_text(editor, original);
            send(editor, 2031, 0, 0); // CRLF.
            send(editor, 2565, 1, 0); // SCI_SETADDITIONALSELECTIONTYPING.
            send(editor, 2160, 0, 3); // Select a\0b.
            send(editor, 2573, 14, 11); // Select cde.
            assert_eq!(
                selected_binary(editor).unwrap().unwrap(),
                b"a\0b\r\ncde\r\n\0"
            );
            replace_selection_bytes(editor, vec![0xff, 0, b'Z']).unwrap();
            assert_eq!(contents(editor), b"\r\nkeep\r\n\xff\0Z");
            assert_eq!(send(editor, SCI_GETSELECTIONS, 0, 0), 1);
            send(editor, 2176, 0, 0); // SCI_UNDO.
            assert_eq!(contents(editor), original);
        });
    }
}
