use std::ffi::c_void;
use std::fs::File;
use std::io::{self, Read, Seek};
use std::path::Path;
use std::ptr::NonNull;

use crate::{
    document::{self, Encoding, utf16_reader},
    editor_settings::{LargeFiles, NewDocument},
    session::FileStamp,
};

const BUFFER_BYTES: usize = 128 * 1024;
const MIN_STREAM_BYTES: u64 = 8 * 1024 * 1024;
// Includes the complete language directive after the maximum leading space.
const LANGUAGE_SAMPLE_BYTES: usize = 128 * 1024 + 48;
const UTF8_BOM: &[u8; 3] = b"\xef\xbb\xbf";
const EOL_CRLF: u8 = 0;
const EOL_CR: u8 = 1;
const EOL_LF: u8 = 2;

unsafe extern "C" {
    fn notex_utf8_loader_create(capacity: isize, unstyled: bool) -> *mut c_void;
    fn notex_utf8_loader_append(loader: *mut c_void, bytes: *const u8, length: isize) -> i32;
    fn notex_utf8_loader_finish(loader: *mut c_void, eol: u8) -> *mut c_void;
    fn notex_utf8_loader_discard(loader: *mut c_void);
    fn notex_utf8_loaded_document_release(document: *mut c_void);
}

struct Loader(NonNull<c_void>);

impl Loader {
    fn new(capacity: isize, unstyled: bool) -> io::Result<Self> {
        // SAFETY: the factory returns one owned loader reference or null.
        NonNull::new(unsafe { notex_utf8_loader_create(capacity, unstyled) })
            .map(Self)
            .ok_or_else(|| io::Error::other("Scintilla could not allocate the large document"))
    }

    fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        // SAFETY: the loader and supplied bounded slice are live for the call.
        match unsafe {
            notex_utf8_loader_append(self.0.as_ptr(), bytes.as_ptr(), bytes.len() as isize)
        } {
            0 => Ok(()),
            2 => Err(io::Error::other(
                "Scintilla could not allocate the large document",
            )),
            _ => Err(io::Error::other(
                "Scintilla could not append to the large document",
            )),
        }
    }

    fn finish(self, eol: u8) -> io::Result<OwnedDocument> {
        // SAFETY: the factory returned a live loader and all three EOLs are valid.
        let document = NonNull::new(unsafe { notex_utf8_loader_finish(self.0.as_ptr(), eol) })
            .ok_or_else(|| io::Error::other("Scintilla could not complete the large document"))?;
        std::mem::forget(self);
        Ok(OwnedDocument(document))
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        // SAFETY: this is the one owned loader reference unless finish transferred it.
        unsafe { notex_utf8_loader_discard(self.0.as_ptr()) };
    }
}

pub(crate) struct OwnedDocument(NonNull<c_void>);

impl OwnedDocument {
    pub(crate) fn into_raw(self) -> isize {
        let document = self.0.as_ptr() as isize;
        std::mem::forget(self);
        document
    }
}

impl Drop for OwnedDocument {
    fn drop(&mut self) {
        // SAFETY: this is the one owned document reference unless into_raw transferred it.
        unsafe { notex_utf8_loaded_document_release(self.0.as_ptr()) };
    }
}

pub(crate) struct Loaded {
    pub document: OwnedDocument,
    pub encoding: Encoding,
    pub stamp: FileStamp,
    pub language_sample: String,
}

pub(crate) fn open(
    path: &Path,
    policy: LargeFiles,
    defaults: NewDocument,
    detect_encoding: bool,
) -> io::Result<Option<Loaded>> {
    let mut file = File::open(path)?;
    let stamp = FileStamp::from_metadata(&file.metadata()?);
    let unstyled = policy.restricted(stamp.length());
    if !unstyled && stamp.length() < MIN_STREAM_BYTES {
        return Ok(None);
    }
    let bom = read_bom(&mut file)?;
    let (encoding, bom_length, preserve_utf8) = if let Some((encoding, length)) = bom {
        (encoding, length, true)
    } else {
        file.rewind()?;
        let mut prefix =
            vec![0; stamp.length().min(document::ENCODING_SAMPLE_BYTES as u64) as usize];
        file.read_exact(&mut prefix)?;
        let Some(preserve_utf8) =
            document::probable_unmarked_utf8(path, &prefix, stamp.length(), detect_encoding)
        else {
            return Ok(None);
        };
        file.rewind()?;
        (Encoding::Utf8, 0, preserve_utf8)
    };

    let expected = stamp.length().saturating_sub(bom_length);
    let capacity = isize::try_from(expected)
        .map_err(|_| io::Error::other("The large document exceeds the editor's address space"))?;
    let mut loader = Loader::new(capacity, unstyled)?;
    let mut language_sample = String::new();
    let mut ascii_ansi_candidate = bom.is_none() && !preserve_utf8 && defaults.open_ascii_as_ansi;
    let mut append = |bytes: &[u8]| {
        if ascii_ansi_candidate && (!bytes.is_ascii() || bytes.contains(&0)) {
            ascii_ansi_candidate = false;
        }
        if !policy.at_threshold(stamp.length()) && language_sample.len() < LANGUAGE_SAMPLE_BYTES {
            let block = std::str::from_utf8(bytes).expect("loader supplies complete UTF-8 blocks");
            let remaining = LANGUAGE_SAMPLE_BYTES - language_sample.len();
            let end = block.floor_char_boundary(remaining.min(block.len()));
            language_sample.push_str(&block[..end]);
        }
        loader.append(bytes)
    };
    let default_eol = defaults.newline as u8;
    let result = if matches!(encoding, Encoding::Utf8 | Encoding::Utf8Bom) {
        stream_bounded(&file, expected, default_eol, &mut append)
    } else {
        stream_utf16_bounded(
            &file,
            expected,
            encoding == Encoding::Utf16Le,
            default_eol,
            &mut append,
        )
    };
    if !document::read_path_matches(path, &file, stamp, false)? {
        return Err(file_changed());
    }
    let eol = match result {
        Err(error) if bom.is_none() && error.kind() == io::ErrorKind::InvalidData => {
            return Ok(None);
        }
        result => result?,
    };
    let encoding = if ascii_ansi_candidate {
        document::editor_ansi_encoding()
    } else {
        encoding
    };
    Ok(Some(Loaded {
        document: loader.finish(eol)?,
        encoding,
        stamp,
        language_sample,
    }))
}

fn read_bom(mut input: impl Read) -> io::Result<Option<(Encoding, u64)>> {
    let mut prefix = [0; 2];
    match input.read_exact(&mut prefix) {
        Ok(()) => (),
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    match prefix {
        [0xff, 0xfe] => Ok(Some((Encoding::Utf16Le, 2))),
        [0xfe, 0xff] => Ok(Some((Encoding::Utf16Be, 2))),
        prefix if prefix == UTF8_BOM[..2] => {
            let mut third = [0];
            match input.read_exact(&mut third) {
                Ok(()) if third[0] == UTF8_BOM[2] => Ok(Some((Encoding::Utf8Bom, 3))),
                Ok(()) => Ok(None),
                Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
                Err(error) => Err(error),
            }
        }
        _ => Ok(None),
    }
}

fn file_changed() -> io::Error {
    io::Error::other("The file changed while it was being read. Open it again.")
}

fn stream_utf16_bounded(
    mut input: impl Read,
    expected: u64,
    little_endian: bool,
    default_eol: u8,
    mut append: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<u8> {
    let mut bounded = (&mut input).take(expected);
    let mut eol = Eol::default();
    let result = utf16_reader::decode_into(&mut bounded, little_endian, |block| {
        let bytes = block.as_bytes();
        eol.observe(bytes);
        append(bytes)
    });
    let remaining = bounded.limit();
    if remaining == 0 {
        // Only the captured raw payload goes to the transcoder. One extra
        // byte is enough to detect growth, even when it is an odd UTF-16 byte.
        match input.read_exact(&mut [0]) {
            Ok(()) => return Err(file_changed()),
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => (),
            Err(error) => return Err(error),
        }
    }
    result?;
    if remaining != 0 {
        return Err(file_changed());
    }
    Ok(eol.resolve(default_eol))
}

fn stream_bounded(
    input: impl Read,
    expected: u64,
    default_eol: u8,
    mut append: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<u8> {
    let mut input = input.take(expected + 1);
    let mut appended = 0;
    let result = stream(&mut input, default_eol, |block| {
        appended += block.len() as u64;
        if appended > expected {
            return Err(file_changed());
        }
        append(block)
    });
    // A byte beyond the captured size is a file change, even if it starts an
    // incomplete character. Never submit that byte to the native loader.
    if input.limit() == 0 {
        return Err(file_changed());
    }
    let (read, eol) = result?;
    if read != expected {
        return Err(file_changed());
    }
    Ok(eol)
}

#[derive(Default)]
enum Eol {
    #[default]
    Unseen,
    PendingCr,
    Known(u8),
}

impl Eol {
    fn observe(&mut self, bytes: &[u8]) {
        match self {
            Self::Known(_) => (),
            Self::PendingCr => {
                if let Some(&first) = bytes.first() {
                    *self = Self::Known(if first == b'\n' { EOL_CRLF } else { EOL_CR });
                }
            }
            Self::Unseen => {
                if let Some(index) = bytes.iter().position(|byte| matches!(byte, b'\r' | b'\n')) {
                    *self = match (bytes[index], bytes.get(index + 1)) {
                        (b'\n', _) => Self::Known(EOL_LF),
                        (b'\r', Some(b'\n')) => Self::Known(EOL_CRLF),
                        (b'\r', Some(_)) => Self::Known(EOL_CR),
                        _ => Self::PendingCr,
                    };
                }
            }
        }
    }

    fn resolve(self, default: u8) -> u8 {
        match self {
            Self::Unseen => default,
            Self::PendingCr => EOL_CR,
            Self::Known(mode) => mode,
        }
    }
}

fn stream(
    mut input: impl Read,
    default_eol: u8,
    mut append: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<(u64, u8)> {
    let mut bytes = vec![0; BUFFER_BYTES];
    let mut carry = 0;
    let mut offset = 0;
    let mut eol = Eol::default();
    loop {
        let read = match input.read(&mut bytes[carry..]) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let count = carry + read;
        let valid = match std::str::from_utf8(&bytes[..count]) {
            Ok(_) => count,
            Err(error) => {
                let valid = error.valid_up_to();
                if let Some(length) = error.error_len() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!(
                            "invalid utf-8 sequence of {length} bytes from index {}",
                            offset + valid as u64
                        ),
                    ));
                }
                valid
            }
        };
        if valid != 0 {
            let block = &bytes[..valid];
            eol.observe(block);
            append(block)?;
            offset += valid as u64;
        }
        bytes.copy_within(valid..count, 0);
        carry = count - valid;
    }
    if carry != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("incomplete utf-8 byte sequence from index {offset}"),
        ));
    }
    Ok((offset, eol.resolve(default_eol)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16_bytes(text: &str, little_endian: bool) -> Vec<u8> {
        text.encode_utf16()
            .flat_map(|unit| {
                if little_endian {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                }
            })
            .collect()
    }

    #[test]
    fn utf16_sink_keeps_split_surrogates_crlf_and_nul() -> io::Result<()> {
        // CR ends the first raw block. The high surrogate ends the second.
        let text = format!(
            "{}\r\n{}🦀\0\r{}",
            "x".repeat(8191),
            "日".repeat(8190),
            "日".repeat(8192)
        );
        for little_endian in [false, true] {
            let payload = utf16_bytes(&text, little_endian);
            let mut output = Vec::new();
            let eol = stream_utf16_bounded(
                &payload[..],
                payload.len() as u64,
                little_endian,
                EOL_LF,
                |block| {
                    assert!(std::str::from_utf8(block).is_ok());
                    output.extend_from_slice(block);
                    Ok(())
                },
            )?;
            assert_eq!(eol, EOL_CRLF);
            assert_eq!(output, text.as_bytes());
            assert!(output.len() > payload.len());
        }
        Ok(())
    }

    #[test]
    fn utf16_stream_keeps_strict_errors_and_rejects_odd_growth() {
        for little_endian in [false, true] {
            let valid = utf16_bytes("abc", little_endian);
            let mut malformed = valid.clone();
            malformed.extend(if little_endian { [0, 0xd8] } else { [0xd8, 0] });
            let error = stream_utf16_bounded(
                &malformed[..],
                malformed.len() as u64,
                little_endian,
                EOL_LF,
                |_| Ok(()),
            )
            .unwrap_err();
            assert_eq!(error.to_string(), "UTF-16 contains an invalid surrogate");
            malformed.push(0);
            let error = stream_utf16_bounded(
                &malformed[..],
                malformed.len() as u64,
                little_endian,
                EOL_LF,
                |_| Ok(()),
            )
            .unwrap_err();
            assert_eq!(error.to_string(), "UTF-16 ends with a partial code unit");
            let mut staged = Vec::new();
            let error = stream_utf16_bounded(
                &malformed[..],
                valid.len() as u64,
                little_endian,
                EOL_LF,
                |block| {
                    staged.extend_from_slice(block);
                    Ok(())
                },
            )
            .unwrap_err();
            assert_eq!(error.to_string(), file_changed().to_string());
            assert_eq!(staged, b"abc");
        }
    }

    #[test]
    fn exact_chunks_and_first_eol_match_whole_input() -> io::Result<()> {
        for (text, fallback, expected) in [
            (
                format!("{}\r\n日🦀\0\n", "x".repeat(BUFFER_BYTES - 1)),
                EOL_LF,
                EOL_CRLF,
            ),
            (
                format!("{}🦀\0\r", "x".repeat(BUFFER_BYTES - 1)),
                EOL_CRLF,
                EOL_CR,
            ),
            ("a\n\r\n".into(), EOL_CR, EOL_LF),
            ("no terminator\0日".into(), EOL_LF, EOL_LF),
            (String::new(), EOL_CR, EOL_CR),
        ] {
            let mut combined = Vec::new();
            let (length, eol) = stream(text.as_bytes(), fallback, |block| {
                assert!(block.len() <= BUFFER_BYTES);
                assert!(std::str::from_utf8(block).is_ok());
                combined.extend_from_slice(block);
                Ok(())
            })?;
            assert_eq!((length, eol), (text.len() as u64, expected));
            assert_eq!(combined, text.as_bytes());
        }
        Ok(())
    }

    #[test]
    fn malformed_sequences_report_the_original_payload_offsets() {
        for tail in [
            &b"\xf0\x9f\xa6"[..],
            b"\xed\xa0\x80",
            b"\xc0\x80",
            b"\xf0\x9f\xa6A",
        ] {
            let mut payload = vec![b'x'; BUFFER_BYTES - 1];
            payload.extend(tail);
            let expected = String::from_utf8(payload.clone()).unwrap_err().utf8_error();
            let actual = stream(&payload[..], EOL_LF, |_| Ok(())).unwrap_err();
            assert_eq!(actual.kind(), io::ErrorKind::InvalidData);
            assert_eq!(actual.to_string(), expected.to_string());
        }
    }

    #[test]
    fn bounded_loader_never_appends_beyond_the_captured_size() {
        #[derive(Default)]
        struct Growing(usize);
        impl Read for Growing {
            fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
                bytes.fill(b'x');
                self.0 += bytes.len();
                Ok(bytes.len())
            }
        }

        let mut input = Growing::default();
        let mut appended = 0;
        let expected = BUFFER_BYTES * 2 + 17;
        let error = stream_bounded(&mut input, expected as u64, EOL_LF, |block| {
            appended += block.len();
            Ok(())
        })
        .unwrap_err();
        assert_eq!(error.to_string(), file_changed().to_string());
        assert_eq!(input.0, expected + 1);
        assert_eq!(appended, BUFFER_BYTES * 2);
    }
}
