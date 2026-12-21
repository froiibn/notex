use std::fs::File;
use std::io::{self, Read, Seek};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::{
    document::{self, Encoding, utf16_reader},
    encrypted_file,
    editing_engine::{DocumentLoader, OwnedDocument},
    editor_settings::{LargeFiles, NewDocument},
    session::FileStamp,
};

const BUFFER_BYTES: usize = 128 * 1024;
const MIN_STREAM_BYTES: u64 = 8 * 1024 * 1024;
/// A file at least this long is read on another thread, so that the window keeps answering.
pub(crate) const BACKGROUND_BYTES: u64 = MIN_STREAM_BYTES;
// Includes the complete language directive after the maximum leading space.
const LANGUAGE_SAMPLE_BYTES: usize = 128 * 1024 + 48;
const UTF8_BOM: &[u8; 3] = b"\xef\xbb\xbf";
const EOL_CRLF: u8 = 0;
const EOL_CR: u8 = 1;
const EOL_LF: u8 = 2;

struct Loader(DocumentLoader);

impl Loader {
    fn new(capacity: isize, unstyled: bool) -> io::Result<Self> {
        DocumentLoader::new(capacity, unstyled)
            .map(Self)
            .ok_or_else(|| io::Error::other("There is not enough memory to open the file"))
    }

    fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        const STATUS_BAD_ALLOC: i32 = 2;
        self.0.append(bytes).map_err(|status| {
            io::Error::other(if status == STATUS_BAD_ALLOC {
                "There is not enough memory to open the file"
            } else {
                "Scintilla could not append to the large document"
            })
        })
    }

    fn finish(self, eol: u8) -> io::Result<OwnedDocument> {
        self.0
            .finish(eol)
            .ok_or_else(|| io::Error::other("Scintilla could not complete the large document"))
    }
}

/// What a load on another thread shows of itself, and how it is told to stop.
#[derive(Default)]
pub(crate) struct Progress {
    /// The UTF-8 bytes in the document so far, and about how many it will have.
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
}

impl Progress {
    pub(crate) fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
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
    expected: Option<Encoding>,
    progress: &Progress,
) -> io::Result<Option<Loaded>> {
    let mut file = File::open(path)?;
    let stamp = FileStamp::from_metadata(&file.metadata()?);
    let options = Options { policy, defaults, detect_encoding, expected };
    let loaded = load(path, &mut file, stamp.length(), options, progress)?;
    if !document::read_path_matches(path, &file, stamp, false)? {
        return Err(file_changed());
    }
    Ok(loaded.map(|(document, encoding, language_sample)| Loaded {
        document,
        encoding,
        stamp,
        language_sample,
    }))
}

/// `open` for a password-protected file, which `reader` decrypts.
pub(crate) fn open_protected(
    path: &Path,
    reader: &mut encrypted_file::Reader<File>,
    policy: LargeFiles,
    defaults: NewDocument,
    detect_encoding: bool,
    expected: Option<Encoding>,
    progress: &Progress,
) -> io::Result<Option<Loaded>> {
    let stamp = FileStamp::from_metadata(&reader.get_ref().metadata()?);
    let options = Options { policy, defaults, detect_encoding, expected };
    let length = reader.len();
    let loaded = load(path, &mut *reader, length, options, progress)?;
    if !document::read_path_matches(path, reader.get_ref(), stamp, false)? {
        return Err(file_changed());
    }
    Ok(loaded.map(|(document, encoding, language_sample)| Loaded {
        document,
        encoding,
        stamp,
        language_sample,
    }))
}

#[derive(Clone, Copy)]
struct Options {
    policy: LargeFiles,
    defaults: NewDocument,
    detect_encoding: bool,
    expected: Option<Encoding>,
}

/// Fills a document from `file`, which holds `length` bytes of the file at `path`.
fn load(
    path: &Path,
    mut file: impl Read + Seek,
    length: u64,
    Options { policy, defaults, detect_encoding, expected }: Options,
    progress: &Progress,
) -> io::Result<Option<(OwnedDocument, Encoding, String)>> {
    let unstyled = policy.restricted(length);
    if !unstyled && length < MIN_STREAM_BYTES {
        return Ok(None);
    }
    let bom = read_bom(&mut file)?;
    // The UTF-8 of a legacy code page is longer than the file: its share of the prefix.
    let mut growth = None;
    let (encoding, bom_length, preserve_utf8) = if let Some((encoding, length)) = bom {
        (encoding, length, true)
    } else {
        file.rewind()?;
        let mut prefix =
            vec![0; length.min(document::ENCODING_SAMPLE_BYTES as u64) as usize];
        file.read_exact(&mut prefix)?;
        file.rewind()?;
        // A legacy code page that the whole-file reader would try first, such as the
        // Korean code page of a log written by a Windows program.
        if let Some(encoding) =
            document::streamable_legacy_encoding(path, &prefix, detect_encoding)
        {
            growth = Some(utf8_growth(&prefix, encoding));
            (encoding, 0, true)
        } else {
            let Some(preserve_utf8) =
                document::probable_unmarked_utf8(path, &prefix, length, detect_encoding)
            else {
                return Ok(None);
            };
            (Encoding::Utf8, 0, preserve_utf8)
        }
    };

    let mut ascii_ansi_candidate = bom.is_none() && !preserve_utf8 && defaults.open_ascii_as_ansi;
    // A file reopened in the encoding it had: anything else is for the whole-file reader.
    if let Some(expected) = expected
        && expected != encoding
        && !(ascii_ansi_candidate && expected == document::editor_ansi_encoding())
    {
        return Ok(None);
    }
    let raw_length = length.saturating_sub(bom_length);
    let capacity = growth.map_or(raw_length, |(utf8, raw)| {
        (raw_length.saturating_mul(utf8) / raw.max(1)).max(raw_length) + raw_length / 64
    });
    progress.total.store(capacity, Ordering::Relaxed);
    let capacity = isize::try_from(capacity)
        .map_err(|_| io::Error::other("The large document exceeds the editor's address space"))?;
    let mut loader = Loader::new(capacity, unstyled)?;
    let mut language_sample = String::new();
    let mut append = |bytes: &[u8]| {
        if progress.cancelled() {
            return Err(io::Error::other("The file was not opened"));
        }
        progress.done.fetch_add(bytes.len() as u64, Ordering::Relaxed);
        if ascii_ansi_candidate && (!bytes.is_ascii() || bytes.contains(&0)) {
            ascii_ansi_candidate = false;
        }
        if !policy.at_threshold(length) && language_sample.len() < LANGUAGE_SAMPLE_BYTES {
            let block = std::str::from_utf8(bytes).expect("loader supplies complete UTF-8 blocks");
            let remaining = LANGUAGE_SAMPLE_BYTES - language_sample.len();
            let end = block.floor_char_boundary(remaining.min(block.len()));
            language_sample.push_str(&block[..end]);
        }
        loader.append(bytes)
    };
    let default_eol = defaults.newline as u8;
    let result = match encoding {
        Encoding::Utf8 | Encoding::Utf8Bom => {
            stream_bounded(&mut file, raw_length, default_eol, &mut append)
        }
        Encoding::Utf16Le | Encoding::Utf16Be => stream_utf16_bounded(
            &mut file,
            raw_length,
            encoding == Encoding::Utf16Le,
            default_eol,
            &mut append,
        ),
        legacy => stream_legacy_bounded(&mut file, raw_length, legacy, default_eol, &mut append),
    };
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
    if expected.is_some_and(|expected| expected != encoding) {
        return Ok(None);
    }
    Ok(Some((loader.finish(eol)?, encoding, language_sample)))
}

/// The length of the UTF-8 that `prefix` decodes to, and the length of `prefix`.
fn utf8_growth(prefix: &[u8], encoding: Encoding) -> (u64, u64) {
    let mut utf8 = 0;
    // The end of the prefix may split a character, so a failed decode still counts.
    let _ = document::stream_legacy(prefix, encoding, |block| {
        utf8 += block.len() as u64;
        Ok(())
    });
    (utf8, prefix.len() as u64)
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

/// Like `stream_utf16_bounded` for a legacy code page. A file that is not in the code page
/// is `InvalidData`, so that the whole-file reader decides what it is.
fn stream_legacy_bounded(
    mut input: impl Read,
    expected: u64,
    encoding: Encoding,
    default_eol: u8,
    mut append: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<u8> {
    let mut bounded = (&mut input).take(expected);
    let mut eol = Eol::default();
    let result = document::stream_legacy(&mut bounded, encoding, |block| {
        let bytes = block.as_bytes();
        eol.observe(bytes);
        append(bytes)
    });
    let remaining = bounded.limit();
    if remaining == 0 {
        match input.read_exact(&mut [0]) {
            Ok(()) => return Err(file_changed()),
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => (),
            Err(error) => return Err(error),
        }
    }
    if let Err(error) = result? {
        return Err(io::Error::new(io::ErrorKind::InvalidData, error));
    }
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
    fn legacy_stream_matches_the_whole_file_decoder() -> io::Result<()> {
        let encoding = Encoding::Windows949;
        let text = format!(
            "{}\r\n{}",
            "2026-12-16 00:00:00 [INFO ] 요청 처리 완료".repeat(5000),
            "x".repeat(BUFFER_BYTES)
        );
        let Ok(payload) = document::encoded_bytes(&text, encoding) else {
            return Ok(()); // The code page is not installed.
        };
        let mut output = Vec::new();
        let eol = stream_legacy_bounded(&payload[..], payload.len() as u64, encoding, EOL_LF, |block| {
            assert!(std::str::from_utf8(block).is_ok());
            output.extend_from_slice(block);
            Ok(())
        })?;
        assert_eq!(eol, EOL_CRLF);
        assert_eq!(output, document::decode(&payload, encoding)?.as_bytes());
        let (utf8, raw) = utf8_growth(&payload[..4096], encoding);
        assert_eq!(raw, 4096);
        assert!(utf8 > raw && utf8 <= raw * 3 / 2, "{utf8} from {raw}");

        // A longer file changed while it was read; bytes outside the code page go back
        // to the whole-file reader.
        let error = stream_legacy_bounded(&payload[..], payload.len() as u64 - 1, encoding, EOL_LF, |_| Ok(()))
            .unwrap_err();
        assert_eq!(error.to_string(), file_changed().to_string());
        let mut invalid = payload.clone();
        invalid.extend([0x81, 0x00]);
        let error = stream_legacy_bounded(&invalid[..], invalid.len() as u64, encoding, EOL_LF, |_| Ok(()))
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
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

    /// A UTF-8 log long enough for the loader, removed when dropped.
    struct LongLog(std::path::PathBuf);

    impl LongLog {
        fn new(name: &str) -> io::Result<Self> {
            let path = std::env::temp_dir().join(format!("notex-{name}-{}.log", std::process::id()));
            let line = "2026-12-20 10:15:42 [INFO] 처리 완료 order=12345678 status=OK\r\n";
            let count = MIN_STREAM_BYTES as usize / line.len() + 1;
            std::fs::write(&path, line.repeat(count))?;
            Ok(Self(path))
        }
    }

    impl Drop for LongLog {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn load(path: &Path, expected: Option<Encoding>, progress: &Progress) -> io::Result<Option<Loaded>> {
        open(path, LargeFiles::default(), NewDocument::default(), true, expected, progress)
    }

    #[test]
    fn reports_its_progress_and_reopens_only_in_the_expected_encoding() -> io::Result<()> {
        let log = LongLog::new("progress")?;
        let length = std::fs::metadata(&log.0)?.len();
        let progress = Progress::default();
        let loaded = load(&log.0, None, &progress)?.expect("a long UTF-8 log streams");
        assert_eq!(loaded.encoding, Encoding::Utf8);
        assert_eq!(progress.done.load(Ordering::Relaxed), length);
        assert_eq!(progress.total.load(Ordering::Relaxed), length);

        let progress = Progress::default();
        assert!(load(&log.0, Some(Encoding::Utf8), &progress)?.is_some());
        // Another encoding is left to the whole-file reader before anything is read.
        let progress = Progress::default();
        assert!(load(&log.0, Some(Encoding::Utf16Le), &progress)?.is_none());
        assert_eq!(progress.done.load(Ordering::Relaxed), 0);
        Ok(())
    }

    #[test]
    fn streams_a_protected_file_like_the_plain_one() -> io::Result<()> {
        let log = LongLog::new("protected")?;
        let plain = std::fs::read(&log.0)?;
        let key = encrypted_file::Key::new("password")?;
        let mut writer = encrypted_file::Writer::new(Vec::new(), &key)?;
        std::io::Write::write_all(&mut writer, &plain)?;
        let sealed = LongLog(log.0.with_extension("sealed.log"));
        std::fs::write(&sealed.0, writer.finish()?)?;

        let mut reader = encrypted_file::open_file(&sealed.0, &key)?;
        assert_eq!(reader.len(), plain.len() as u64);
        let progress = Progress::default();
        let loaded = open_protected(
            &sealed.0, &mut reader, LargeFiles::default(), NewDocument::default(), true, None, &progress,
        )?
        .expect("a long protected UTF-8 log streams");
        assert_eq!(loaded.encoding, Encoding::Utf8);
        assert_eq!(progress.done.load(Ordering::Relaxed), plain.len() as u64);
        assert!(loaded.language_sample.starts_with("2026-12-20 10:15:42"));
        Ok(())
    }

    #[test]
    fn stops_when_cancelled() -> io::Result<()> {
        let log = LongLog::new("cancel")?;
        let progress = Progress::default();
        progress.cancel.store(true, Ordering::Relaxed);
        assert!(load(&log.0, None, &progress).is_err());
        assert!(progress.cancelled());
        assert_eq!(progress.done.load(Ordering::Relaxed), 0);
        Ok(())
    }
}
