use std::fs::{self, OpenOptions};
use std::io::{self, BufWriter, Read, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU64, Ordering};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_UNABLE_TO_MOVE_REPLACEMENT_2};
use windows_sys::Win32::Globalization::GetACP;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, MoveFileExW, ReplaceFileW,
};

use crate::file_rename::{FileState, Identity};
use crate::session::FileStamp;

#[path = "codepages.rs"]
mod codepages;
pub use codepages::CODE_PAGES;
pub(crate) const ENCODING_SAMPLE_BYTES: usize = original_encoding_detector::DETECTION_BYTES;
#[path = "html_encoding.rs"]
mod html_encoding;
#[path = "original_encoding_detector.rs"]
mod original_encoding_detector;
#[path = "utf16_reader.rs"]
pub(crate) mod utf16_reader;
#[path = "xml_encoding.rs"]
mod xml_encoding;

const UTF8_BOM: &[u8] = &[0xef, 0xbb, 0xbf];
const UTF16_LE_BOM: &[u8] = &[0xff, 0xfe];
const UTF16_BE_BOM: &[u8] = &[0xfe, 0xff];

// The five undefined Windows-1252 bytes are preserved as their corresponding
// C1 controls so even files containing those bytes can round-trip losslessly.
const WINDOWS1252_C1: [char; 32] = [
    '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{2c6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}',
    '\u{90}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}', '\u{17e}', '\u{178}',
];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum Encoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Utf16LeNoBom,
    Utf16BeNoBom,
    Windows1252,
    Windows949,
    // Capture the concrete Windows ACP when the user selects ANSI so the
    // document can be reopened on another machine without reinterpreting it.
    Ansi(u16),
    CodePage(u16),
}

impl Encoding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8 BOM",
            Self::Utf16Le => "UTF-16 LE BOM",
            Self::Utf16Be => "UTF-16 BE BOM",
            Self::Utf16LeNoBom => "UTF-16 LE",
            Self::Utf16BeNoBom => "UTF-16 BE",
            Self::Windows1252 => "Windows-1252",
            Self::Windows949 => "Korean (CP949)",
            Self::Ansi(_) => "ANSI",
            Self::CodePage(id) => CODE_PAGES
                .iter()
                .find(|page| page.id == id)
                .map_or("Windows code page", |page| page.label),
        }
    }

    pub fn system_ansi() -> Self {
        // SAFETY: GetACP has no arguments and returns a Windows code page identifier.
        Self::Ansi(unsafe { GetACP() } as u16)
    }

    pub fn from_code_page(id: u16) -> Option<Self> {
        match id {
            1252 => Some(Self::Windows1252),
            949 => Some(Self::Windows949),
            65001 => Some(Self::Utf8),
            _ => CODE_PAGES
                .iter()
                .any(|page| page.id == id)
                .then_some(Self::CodePage(id)),
        }
    }

    pub const fn code_page(self) -> Option<u16> {
        match self {
            Self::Windows1252 => Some(1252),
            Self::Windows949 => Some(949),
            Self::Ansi(id) | Self::CodePage(id) => Some(id),
            _ => None,
        }
    }

    pub const fn plugin_id(self) -> isize {
        match self {
            Self::Ansi(_) => 0,
            Self::Windows1252 | Self::Windows949 | Self::CodePage(_) => 4,
            Self::Utf8Bom => 1,
            Self::Utf16Be => 2,
            Self::Utf16Le => 3,
            Self::Utf8 => 4,
            Self::Utf16BeNoBom => 6,
            Self::Utf16LeNoBom => 7,
        }
    }
}

pub fn load(path: &Path) -> io::Result<(String, Encoding)> {
    read_with_ascii(fs::File::open(path)?, Encoding::Utf8, Encoding::Utf8, None)
}

pub fn read_stable(
    path: &Path,
    decode: impl FnOnce(&fs::File) -> io::Result<(String, Encoding)>,
) -> io::Result<(String, Encoding, FileStamp)> {
    let file = fs::File::open(path)?;
    let stamp = FileStamp::from_metadata(&file.metadata()?);
    let (text, encoding) = decode(&file)?;
    if !read_path_matches(path, &file, stamp, false)? {
        return Err(io::Error::other(
            "The file changed while it was being read. Open it again.",
        ));
    }
    Ok((text, encoding, stamp))
}

pub(crate) fn read_path_matches(
    path: &Path,
    file: &fs::File,
    stamp: FileStamp,
    no_follow: bool,
) -> io::Result<bool> {
    let mut options = OpenOptions::new();
    options
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE);
    if no_follow {
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let same_path = match options.open(path) {
        Ok(current) => {
            let identities = Identity::read(file).ok().zip(Identity::read(&current).ok());
            let same_identity = if no_follow {
                identities.is_some_and(|(before, after)| before == after)
            } else {
                identities.is_none_or(|(before, after)| !before.differs_from(after))
            };
            same_identity
                && match current.metadata() {
                    Ok(metadata) => {
                        FileStamp::from_metadata(&metadata) == stamp
                            && (!no_follow
                                || (metadata.is_file()
                                    && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT
                                        == 0))
                    }
                    Err(_) if !no_follow => FileStamp::read(path)? == Some(stamp),
                    Err(error) => return Err(error),
                }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        // Some filesystem providers cannot reopen a metadata-only handle.
        Err(_) if !no_follow => FileStamp::read(path)? == Some(stamp),
        Err(error) => return Err(error),
    };
    Ok(same_path && FileStamp::from_metadata(&file.metadata()?) == stamp)
}

pub fn read_for_editor(
    reader: impl Read,
    path: &Path,
    ascii_as_ansi: bool,
    new_document_encoding: Encoding,
    detect_encoding: bool,
) -> io::Result<(String, Encoding)> {
    let ansi = editor_ansi_encoding();
    let ascii = if ascii_as_ansi { ansi } else { Encoding::Utf8 };
    let empty = if !ascii_as_ansi && new_document_encoding == Encoding::Utf8 {
        Encoding::Utf8
    } else {
        ansi
    };
    let fallback = original_encoding_detector::fallback_code_page().map(|page| {
        if ansi == Encoding::Utf8 {
            Encoding::from_code_page(page).unwrap_or(Encoding::CodePage(page))
        } else {
            Encoding::Ansi(page)
        }
    });
    read_bom_or(reader, |mut bytes, mut reader| {
        reader.read_to_end(&mut bytes)?;
        decode_with_hints(bytes, ascii, empty, Some(path), detect_encoding, fallback)
    })
}

pub(crate) fn editor_ansi_encoding() -> Encoding {
    match Encoding::system_ansi() {
        Encoding::Ansi(65001) => Encoding::Utf8,
        ansi => ansi,
    }
}

fn read_with_ascii(
    reader: impl Read,
    ascii: Encoding,
    empty: Encoding,
    path: Option<&Path>,
) -> io::Result<(String, Encoding)> {
    read_bom_or(reader, |mut bytes, mut reader| {
        reader.read_to_end(&mut bytes)?;
        decode_with_declaration(bytes, ascii, empty, path)
    })
}

fn read_bom_or<R: Read>(
    mut reader: R,
    unmarked: impl FnOnce(Vec<u8>, R) -> io::Result<(String, Encoding)>,
) -> io::Result<(String, Encoding)> {
    let mut bytes = read_prefix(&mut reader, 2)?;
    match bytes.as_slice() {
        UTF16_LE_BOM => return Ok((utf16_reader::decode(reader, true)?, Encoding::Utf16Le)),
        UTF16_BE_BOM => return Ok((utf16_reader::decode(reader, false)?, Encoding::Utf16Be)),
        prefix if prefix == &UTF8_BOM[..2] => {
            (&mut reader).take(1).read_to_end(&mut bytes)?;
            if bytes == UTF8_BOM {
                return Ok((read_utf8(reader)?, Encoding::Utf8Bom));
            }
        }
        _ => {}
    }
    unmarked(bytes, reader)
}

fn read_prefix(reader: impl Read, length: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(length as u64).read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub(crate) fn decode_auto(bytes: Vec<u8>) -> io::Result<(String, Encoding)> {
    decode_auto_with_ascii(bytes, Encoding::Utf8, Encoding::Utf8)
}

pub(crate) fn decode_auto_for_path(bytes: Vec<u8>, path: &Path) -> io::Result<(String, Encoding)> {
    decode_with_declaration(bytes, Encoding::Utf8, Encoding::Utf8, Some(path))
}

fn decode_with_declaration(
    bytes: Vec<u8>,
    ascii: Encoding,
    empty: Encoding,
    path: Option<&Path>,
) -> io::Result<(String, Encoding)> {
    decode_with_hints(bytes, ascii, empty, path, false, None)
}

fn decode_with_hints(
    mut bytes: Vec<u8>,
    ascii: Encoding,
    empty: Encoding,
    path: Option<&Path>,
    detect_encoding: bool,
    fallback: Option<Encoding>,
) -> io::Result<(String, Encoding)> {
    match suggested_encoding(path, &bytes, detect_encoding) {
        Some(Encoding::Utf8) => match String::from_utf8(bytes) {
            Ok(text) => return Ok((text, Encoding::Utf8)),
            Err(error) => bytes = error.into_bytes(),
        },
        Some(encoding) => {
            if let Ok(text) = decode(&bytes, encoding) {
                return Ok((text, encoding));
            }
        }
        None => {}
    }
    decode_auto_with_fallback(bytes, ascii, empty, fallback)
}

fn suggested_encoding(
    path: Option<&Path>,
    bytes: &[u8],
    detect_encoding: bool,
) -> Option<Encoding> {
    path.and_then(|path| {
        xml_encoding::declared(path, bytes).or_else(|| html_encoding::declared(path, bytes))
    })
    .or_else(|| {
        if detect_encoding {
            original_encoding_detector::detect_code_page(bytes).and_then(Encoding::from_code_page)
        } else {
            None
        }
    })
}


// A bounded prefix is enough for the normal declaration, detector and UTF-16 checks.
// `true` means an explicit UTF-8 decision takes precedence over the ASCII preference.
pub(crate) fn probable_unmarked_utf8(
    path: &Path,
    prefix: &[u8],
    length: u64,
    detect_encoding: bool,
) -> Option<bool> {
    match suggested_encoding(Some(path), prefix, detect_encoding) {
        Some(Encoding::Utf8) => Some(true),
        None if !length.is_multiple_of(2) || guess_utf16(prefix).is_none() => Some(false),
        _ => None,
    }
}

/// The legacy encoding that `read_for_editor` would first try for an unmarked file with
/// this prefix, when it is one that `stream_legacy` decodes a block at a time.
pub(crate) fn streamable_legacy_encoding(
    path: &Path,
    prefix: &[u8],
    detect_encoding: bool,
) -> Option<Encoding> {
    let encoding = suggested_encoding(Some(path), prefix, detect_encoding)?;
    encoding
        .code_page()
        .and_then(codepages::decodes_in_blocks)
        .map(|_| encoding)
}

/// Decodes an unmarked file in `encoding` a block at a time, giving `sink` the same text
/// that `decode` gives for the whole file. The outer error is one of reading or of `sink`,
/// the inner one that the file is not in the encoding.
pub(crate) fn stream_legacy(
    input: impl Read,
    encoding: Encoding,
    sink: impl FnMut(&str) -> io::Result<()>,
) -> io::Result<io::Result<()>> {
    let code_page = encoding.code_page().expect("legacy encoding");
    let lead_bytes = codepages::decodes_in_blocks(code_page).expect("streamable code page");
    codepages::decode_blocks(input, code_page, &lead_bytes, sink)
}

fn decode_auto_with_ascii(
    bytes: Vec<u8>,
    ascii: Encoding,
    empty: Encoding,
) -> io::Result<(String, Encoding)> {
    decode_auto_with_fallback(bytes, ascii, empty, None)
}

fn decode_auto_with_fallback(
    bytes: Vec<u8>,
    ascii: Encoding,
    empty: Encoding,
    fallback: Option<Encoding>,
) -> io::Result<(String, Encoding)> {
    for (bom, encoding) in [
        (UTF8_BOM, Encoding::Utf8Bom),
        (UTF16_LE_BOM, Encoding::Utf16Le),
        (UTF16_BE_BOM, Encoding::Utf16Be),
    ] {
        if bytes.starts_with(bom) {
            return decode(&bytes, encoding).map(|text| (text, encoding));
        }
    }
    if let Some(encoding) = guess_utf16(&bytes)
        && let Ok(text) = decode(&bytes, encoding)
    {
        return Ok((text, encoding));
    }
    match String::from_utf8(bytes) {
        Ok(text) => {
            let encoding = if text.is_empty() {
                empty
            } else if ascii != Encoding::Utf8 && text.is_ascii() && !text.contains('\0') {
                ascii
            } else {
                Encoding::Utf8
            };
            Ok((text, encoding))
        }
        Err(error) => {
            let bytes = error.as_bytes();
            if let Some(encoding) = fallback
                && let Ok(text) = decode(bytes, encoding)
            {
                return Ok((text, encoding));
            }
            Ok((decode_windows1252(bytes), Encoding::Windows1252))
        }
    }
}

pub fn read_as(mut reader: impl Read, encoding: Encoding) -> io::Result<String> {
    if matches!(encoding, Encoding::Utf8 | Encoding::Utf8Bom) {
        if encoding == Encoding::Utf8Bom && read_prefix(&mut reader, UTF8_BOM.len())? != UTF8_BOM {
            return Err(expected_bom(encoding));
        }
        return read_utf8(reader);
    }
    let (bom, little_endian) = match encoding {
        Encoding::Utf16Le => (Some(UTF16_LE_BOM), true),
        Encoding::Utf16Be => (Some(UTF16_BE_BOM), false),
        Encoding::Utf16LeNoBom => (None, true),
        Encoding::Utf16BeNoBom => (None, false),
        _ => return codepages::read(reader, encoding.code_page().expect("legacy encoding")),
    };
    if let Some(expected) = bom
        && read_prefix(&mut reader, expected.len())? != expected
    {
        return Err(expected_bom(encoding));
    }
    utf16_reader::decode(reader, little_endian)
}

pub fn read_with_reopen_encoding(
    reader: impl Read,
    encoding: Encoding,
) -> io::Result<(String, Encoding)> {
    let Some(code_page) = encoding.code_page() else {
        return read_as(reader, encoding).map(|text| (text, encoding));
    };
    read_bom_or(reader, |prefix, reader| {
        Ok((
            codepages::read(prefix.as_slice().chain(reader), code_page)?,
            encoding,
        ))
    })
}

fn read_utf8(mut reader: impl Read) -> io::Result<String> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    String::from_utf8(bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.utf8_error()))
}

pub(crate) fn decode(bytes: &[u8], encoding: Encoding) -> io::Result<String> {
    let strip_bom = |bom| {
        bytes
            .strip_prefix(bom)
            .ok_or_else(|| expected_bom(encoding))
    };
    match encoding {
        Encoding::Utf8 => decode_utf8(bytes),
        Encoding::Utf8Bom => decode_utf8(strip_bom(UTF8_BOM)?),
        Encoding::Utf16Le => decode_utf16(strip_bom(UTF16_LE_BOM)?, u16::from_le_bytes),
        Encoding::Utf16Be => decode_utf16(strip_bom(UTF16_BE_BOM)?, u16::from_be_bytes),
        Encoding::Utf16LeNoBom => decode_utf16(bytes, u16::from_le_bytes),
        Encoding::Utf16BeNoBom => decode_utf16(bytes, u16::from_be_bytes),
        Encoding::Windows1252 | Encoding::Ansi(1252) | Encoding::CodePage(1252) => {
            Ok(decode_windows1252(bytes))
        }
        Encoding::Windows949 => codepages::decode(bytes, 949),
        Encoding::Ansi(id) | Encoding::CodePage(id) => codepages::decode(bytes, id),
    }
}

fn expected_bom(encoding: Encoding) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("Expected a {} file", encoding.label()),
    )
}

fn decode_utf8(bytes: &[u8]) -> io::Result<String> {
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn guess_utf16(bytes: &[u8]) -> Option<Encoding> {
    if bytes.len() < 8 || !bytes.len().is_multiple_of(2) {
        return None;
    }
    let (sample, _) = bytes[..bytes.len().min(4096)].as_chunks::<2>();
    // Require an unmistakable run of ASCII text code units, not just a NUL.
    // Files dominated by non-ASCII characters can be reopened explicitly.
    if sample.contains(&[0, 0]) {
        return None;
    }
    for (low, high, encoding) in [
        (0, 1, Encoding::Utf16LeNoBom),
        (1, 0, Encoding::Utf16BeNoBom),
    ] {
        let ascii = sample
            .iter()
            .filter(|pair| {
                pair[high] == 0 && matches!(pair[low], b' '..=b'~' | b'\t' | b'\r' | b'\n')
            })
            .count();
        if ascii >= 4 && ascii * 4 >= sample.len() * 3 {
            return Some(encoding);
        }
    }
    None
}

fn decode_utf16(bytes: &[u8], decode: fn([u8; 2]) -> u16) -> io::Result<String> {
    let (pairs, remainder) = bytes.as_chunks::<2>();
    if !remainder.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "UTF-16 ends with a partial code unit",
        ));
    }

    let units = pairs.iter().copied().map(decode);
    char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "UTF-16 contains an invalid surrogate",
            )
        })
}

fn decode_windows1252(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&byte| match byte {
            0x80..=0x9f => WINDOWS1252_C1[usize::from(byte - 0x80)],
            _ => char::from(byte),
        })
        .collect()
}

fn encode_windows1252(character: char) -> io::Result<u8> {
    match character as u32 {
        value @ (0..=0x7f | 0xa0..=0xff) => Ok(value as u8),
        _ => WINDOWS1252_C1
            .iter()
            .position(|&candidate| candidate == character)
            .map(|index| index as u8 + 0x80)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("Windows-1252 cannot represent U+{:04X}", character as u32),
                )
            }),
    }
}

pub fn save(path: &Path, text: &str, encoding: Encoding) -> io::Result<()> {
    save_approved(path, text, encoding, None)
}

pub fn save_bytes(path: &Path, bytes: &[u8], approval: Option<&SaveTarget>) -> io::Result<()> {
    save_with(path, SaveCheck::from(approval), |file| {
        file.write_all(bytes)
    })
}

/// A receipt identifies the file we published, even if another process replaces
/// its public name immediately afterwards. Transaction rollback must not adopt
/// that other file merely because its contents happen to be identical.
pub(crate) fn save_bytes_with_receipt(
    path: &Path,
    bytes: &[u8],
    approval: Option<&SaveTarget>,
) -> io::Result<SaveTarget> {
    let destination = save_destination(path, true)?;
    let directory = destination.parent().expect("the save path has a parent");
    let mut staging = StagedSave::new(directory, &destination)?;
    let staged_path = staging.directory.join("new");
    let mut writer = OpenOptions::new().write(true).create_new(true).open(&staged_path)?;
    writer.write_all(bytes)?;
    writer.sync_all()?;
    let identity = Identity::read(&writer)?;
    drop(writer);
    let published = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&staged_path)?;
    if Identity::read(&published)? != identity {
        return Err(target_changed());
    }
    // ReplaceFileW needs write sharing for its replacement metadata updates.
    // Bind the receipt to this object rather than reopening the public name.
    let state = FileState::read(&published)?;
    match approval {
        None => staging.commit(&destination, true)?,
        Some(approval) => {
            if destination != approval.destination { return Err(target_changed()); }
            let _guard = approval.lock(path)?;
            if approval.state.is_none() {
                staging.publish_vacant(&destination)?;
            } else {
                staging.commit(&destination, false)?;
            }
        }
    }
    // A metadata read failure must not turn a completed publication into an
    // untracked failed write. The pre-publication snapshot is a conservative
    // fallback: later rollback refuses a metadata mismatch and reports it.
    let state = FileState::read(&published)
        .ok().filter(|after| state.same_content_state(*after)).unwrap_or(state);
    Ok(SaveTarget { destination, state: Some(state) })
}

pub fn save_approved(
    path: &Path,
    text: &str,
    encoding: Encoding,
    approval: Option<&SaveTarget>,
) -> io::Result<()> {
    save_with(path, SaveCheck::from(approval), |file| {
        write_document(file, text, encoding)
    })
}

pub(crate) fn save_with_writer(
    path: &Path,
    approval: Option<&SaveTarget>,
    write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<()> {
    save_with(path, SaveCheck::from(approval), |file| {
        let mut writer = BufWriter::new(file);
        write(&mut writer)?;
        writer.flush()
    })
}

/// Destination state captured before an overwrite confirmation can run.
pub struct SaveTarget {
    destination: PathBuf,
    state: Option<FileState>,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveSnapshot {
    destination: Vec<u16>,
    state: Option<FileState>,
}

impl SaveTarget {
    pub(crate) fn destination(&self) -> &Path {
        &self.destination
    }

    pub(crate) fn snapshot(&self) -> io::Result<Vec<u8>> {
        serde_json::to_vec(&SaveSnapshot {
            destination: self.destination.as_os_str().encode_wide().collect(),
            state: self.state,
        }).map_err(io::Error::other)
    }

    pub(crate) fn from_snapshot(bytes: &[u8]) -> io::Result<Self> {
        let snapshot: SaveSnapshot = serde_json::from_slice(bytes).map_err(io::Error::other)?;
        if snapshot.destination.is_empty() || snapshot.destination.len() > 32_767 || snapshot.destination.contains(&0) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid save snapshot path"));
        }
        Ok(Self {
            destination: std::ffi::OsString::from_wide(&snapshot.destination).into(),
            state: snapshot.state,
        })
    }

    pub fn capture(path: &Path) -> io::Result<Self> {
        let destination = save_destination(path, true)?;
        let state = inspect_target(
            &destination,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        )?
        .map(|(_, state)| state);
        Ok(Self { destination, state })
    }

    pub(crate) fn capture_open(path: &Path, file: &fs::File) -> io::Result<Self> {
        Ok(Self {
            destination: save_destination(path, false)?,
            state: Some(FileState::read(file)?),
        })
    }

    pub(crate) fn matches_open(&self, file: &fs::File) -> io::Result<bool> {
        Ok(self.state == Some(FileState::read(file)?))
    }

    pub fn matches_stamp(&self, stamp: Option<FileStamp>) -> bool {
        match (self.state, stamp) {
            (None, None) => true,
            (Some(state), Some(stamp)) => state.matches_stamp(stamp),
            _ => false,
        }
    }

    pub fn is_vacant(&self) -> bool {
        self.state.is_none()
    }

    pub fn matches_path(&self, path: &Path) -> io::Result<bool> {
        Ok(save_destination(path, true)? == self.destination)
    }

    pub(crate) fn refers_to(&self, path: &Path) -> io::Result<bool> {
        let destination = save_destination(path, true)?;
        if destination
            .as_os_str()
            .eq_ignore_ascii_case(self.destination.as_os_str())
        {
            return Ok(true);
        }
        let Some(state) = self.state else {
            return Ok(false);
        };
        Ok(inspect_target(
            &destination,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        )?
        .is_some_and(|(_, other)| state.same_file(other)))
    }

    pub fn refresh_picker_metadata(&mut self, lock: &fs::File) -> io::Result<()> {
        // The shell can advance NTFS change time as it closes. Only refresh
        // that field on the already verified handle that denies ordinary writes.
        let state = FileState::read(lock)?;
        if !self
            .state
            .is_some_and(|old| old.matches_while_locked(state))
        {
            return Err(target_changed());
        }
        self.state = Some(state);
        Ok(())
    }

    /// Recheck the path and prevent ordinary writes while preparing the save.
    pub fn lock(&self, path: &Path) -> io::Result<Option<fs::File>> {
        if !self.matches_path(path)? {
            return Err(target_changed());
        }
        // ReplaceFileW needs delete sharing on the original. Recheck the name
        // again at commit because a different process can still rename it.
        let target = inspect_target(&self.destination, FILE_SHARE_READ | FILE_SHARE_DELETE)?;
        if target.as_ref().map(|(_, state)| *state) != self.state {
            return Err(target_changed());
        }
        Ok(target.map(|(file, _)| file))
    }
}

fn target_changed() -> io::Error {
    io::Error::other(
        "The file changed while preparing to save. Save it again to review the new version.",
    )
}

fn inspect_target(path: &Path, share: u32) -> io::Result<Option<(fs::File, FileState)>> {
    match OpenOptions::new()
        .read(true)
        .share_mode(share)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
    {
        Ok(file) => {
            let state = FileState::read(&file)?;
            Ok(Some((file, state)))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[derive(Clone, Copy)]
enum SaveCheck<'a> {
    Unchecked,
    Approved(&'a SaveTarget),
}

impl<'a> From<Option<&'a SaveTarget>> for SaveCheck<'a> {
    fn from(value: Option<&'a SaveTarget>) -> Self {
        value.map_or(Self::Unchecked, Self::Approved)
    }
}

fn save_destination(path: &Path, follow_symlink: bool) -> io::Result<PathBuf> {
    // Follow a file symlink so replacing the contents preserves the link itself.
    let target;
    let path = match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() && follow_symlink => {
            target = fs::canonicalize(path)?;
            &target
        }
        Ok(_) => path,
        Err(error) if error.kind() == io::ErrorKind::NotFound => path,
        Err(error) => return Err(error),
    };

    let file_name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Save path has no file name"))?;
    if file_name.encode_wide().any(|unit| unit == u16::from(b':')) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Saving directly to a named stream is unsupported",
        ));
    }
    // Canonical Windows paths allow the native APIs to handle long paths.
    let directory = fs::canonicalize(
        path.parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new(".")),
    )?;
    Ok(directory.join(file_name))
}

fn save_with(
    path: &Path,
    check: SaveCheck<'_>,
    write: impl FnOnce(&mut fs::File) -> io::Result<()>,
) -> io::Result<()> {
    let destination = save_destination(path, true)?;

    let directory = destination.parent().expect("the save path has a parent");
    let mut staging = StagedSave::new(directory, &destination)?;
    let mut staged_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(staging.directory.join("new"))?;
    write(&mut staged_file)?;
    staged_file.sync_all()?;
    drop(staged_file);
    match check {
        SaveCheck::Unchecked => staging.commit(&destination, true),
        SaveCheck::Approved(approval) => {
            if destination != approval.destination {
                return Err(target_changed());
            }
            let _guard = approval.lock(path)?;
            if approval.state.is_none() {
                return staging.publish_vacant(&destination);
            }
            staging.commit(&destination, false)
        }
    }
}

struct StagedSave {
    directory: PathBuf,
    remove_original: bool,
}

impl StagedSave {
    fn new(parent: &Path, destination: &Path) -> io::Result<Self> {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let process_id = std::process::id();
        for _ in 0..128 {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let directory = parent.join(format!(".notex-{process_id}-{id}.tmp"));
            if destination
                .as_os_str()
                .eq_ignore_ascii_case(directory.as_os_str())
            {
                continue;
            }
            match fs::create_dir(&directory) {
                Ok(()) => {
                    return Ok(Self {
                        directory,
                        remove_original: false,
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Unable to create a temporary save directory",
        ))
    }

    fn publish_vacant(&self, destination: &Path) -> io::Result<()> {
        move_without_overwriting(
            &wide_path(&self.directory.join("new")),
            &wide_path(destination),
        )
    }

    fn commit(&mut self, destination: &Path, allow_create: bool) -> io::Result<()> {
        let backup_path = self.directory.join("original");
        let backup = wide_path(&backup_path);
        let staged = wide_path(&self.directory.join("new"));
        let destination = wide_path(destination);

        // Keep a backup during ReplaceFileW in case Windows moves the original
        // but cannot install the replacement. Flags 0 retain the original DACL and streams.
        // SAFETY: All paths are NUL-terminated and live for the duration of the call.
        if unsafe {
            ReplaceFileW(
                destination.as_ptr(),
                staged.as_ptr(),
                backup.as_ptr(),
                0,
                null_mut(),
                null_mut(),
            )
        } != 0
        {
            self.remove_original = true;
            return Ok(());
        }

        let error = io::Error::last_os_error();
        match error.raw_os_error().map(|code| code as u32) {
            Some(ERROR_FILE_NOT_FOUND) if allow_create => {
                move_without_overwriting(&staged, &destination)
            }
            Some(ERROR_UNABLE_TO_MOVE_REPLACEMENT_2) => {
                match move_without_overwriting(&backup, &destination) {
                    Ok(()) => Err(error),
                    Err(restore_error) => Err(io::Error::other(format!(
                        "{error}. Could not restore the original file ({restore_error}). It is saved at {}",
                        backup_path.display()
                    ))),
                }
            }
            _ => Err(error),
        }
    }
}

impl Drop for StagedSave {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.directory.join("new"));
        if self.remove_original {
            // SMB can defer unlinking the replaced file while our verification
            // handle is open. Drop it before deleting the backup directory.
            let _ = fs::remove_file(self.directory.join("original"));
        }
        let _ = fs::remove_dir(&self.directory);
    }
}

fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn move_without_overwriting(source: &[u16], destination: &[u16]) -> io::Result<()> {
    // SAFETY: Both slices hold NUL-terminated paths produced by wide_path.
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn validate_encoding(text: &str, encoding: Encoding) -> io::Result<()> {
    if encoding.code_page().is_some() {
        write_document(&mut io::sink(), text, encoding)?;
    }
    Ok(())
}

pub fn encoded_bytes(text: &str, encoding: Encoding) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    write_document(&mut bytes, text, encoding)?;
    Ok(bytes)
}

pub(crate) fn write_document(destination: &mut (impl Write + ?Sized), text: &str, encoding: Encoding) -> io::Result<()> {
    let mut writer = BufWriter::new(destination);
    match encoding {
        Encoding::Utf8 => writer.write_all(text.as_bytes())?,
        Encoding::Utf8Bom => {
            writer.write_all(UTF8_BOM)?;
            writer.write_all(text.as_bytes())?;
        }
        Encoding::Utf16Le => write_utf16(&mut writer, text, UTF16_LE_BOM, u16::to_le_bytes)?,
        Encoding::Utf16Be => write_utf16(&mut writer, text, UTF16_BE_BOM, u16::to_be_bytes)?,
        Encoding::Utf16LeNoBom => write_utf16(&mut writer, text, &[], u16::to_le_bytes)?,
        Encoding::Utf16BeNoBom => write_utf16(&mut writer, text, &[], u16::to_be_bytes)?,
        Encoding::Windows1252 | Encoding::Ansi(1252) | Encoding::CodePage(1252) => {
            for character in text.chars() {
                writer.write_all(&[encode_windows1252(character)?])?;
            }
        }
        Encoding::Windows949 => codepages::write(&mut writer, text, 949)?,
        Encoding::Ansi(id) | Encoding::CodePage(id) => {
            codepages::write(&mut writer, text, id)?;
        }
    }
    writer.flush()
}

fn write_utf16(
    writer: &mut impl Write,
    text: &str,
    bom: &[u8],
    encode: fn(u16) -> [u8; 2],
) -> io::Result<()> {
    writer.write_all(bom)?;
    for unit in text.encode_utf16() {
        writer.write_all(&encode(unit))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ByteReads<'a>(&'a [u8]);

    impl Read for ByteReads<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let length = buffer.len().min(1);
            self.0.read(&mut buffer[..length])
        }
    }

    #[test]
    fn ascii_preference_keeps_other_detected_encodings() -> io::Result<()> {
        let ansi = Encoding::Ansi(949);
        let decode = |bytes: &[u8]| decode_auto_with_ascii(bytes.to_vec(), ansi, ansi);
        assert_eq!(decode(b"plain text")?, ("plain text".into(), ansi));
        assert_eq!(decode(b"")?, (String::new(), ansi));
        assert_eq!(decode(b"a\0b")?, ("a\0b".into(), Encoding::Utf8));
        assert_eq!(decode("한글".as_bytes())?, ("한글".into(), Encoding::Utf8));
        assert_eq!(
            decode(b"\xef\xbb\xbfplain")?,
            ("plain".into(), Encoding::Utf8Bom)
        );
        assert_eq!(decode(b"\xff\xfep\x00")?, ("p".into(), Encoding::Utf16Le));
        assert_eq!(
            decode(b"p\x00l\x00a\x00i\x00n\x00")?,
            ("plain".into(), Encoding::Utf16LeNoBom)
        );
        assert_eq!(decode(b"\x80")?, ("€".into(), Encoding::Windows1252));
        assert_eq!(decode_auto(b"plain text".to_vec())?.1, Encoding::Utf8);
        Ok(())
    }

    #[test]
    fn remembered_code_page_is_strict_and_yields_to_a_physical_bom() -> io::Result<()> {
        let temporary = std::env::temp_dir();
        let fixture = StagedSave::new(&temporary, &temporary)?;
        let path = fixture.directory.join("source.xml");
        let encoding = Encoding::CodePage(1251);
        let remembered = |encoding| {
            read_stable(&path, |file| read_with_reopen_encoding(file, encoding))
                .map(|(text, actual, _)| (text, actual))
        };
        fs::write(
            &path,
            b"<?xml version='1.0' encoding='windows-1252'?>\n\xcf",
        )?;
        let (text, actual) = remembered(encoding)?;
        assert_eq!(actual, encoding);
        assert!(text.ends_with('П'));
        assert!(
            read_stable(&path, |file| read_for_editor(
                file,
                &path,
                false,
                Encoding::Utf8,
                true
            ))?
            .0
            .ends_with('Ï')
        );

        for marked in [Encoding::Utf8Bom, Encoding::Utf16Le, Encoding::Utf16Be] {
            fs::write(&path, encoded_bytes("한글", marked)?)?;
            assert_eq!(remembered(encoding)?, ("한글".into(), marked));
        }
        fs::write(&path, b"\xef\xbb\xbf\xff")?;
        assert!(remembered(encoding).is_err());
        fs::write(&path, b"\x82")?;
        assert!(remembered(Encoding::CodePage(932)).is_err());
        Ok(())
    }

    #[test]
    fn original_detector_is_optional_and_respects_declared_and_marked_encodings() -> io::Result<()>
    {
        let text = "日本語の文字コードを検出します。東京で文章を読み書きします。\n".repeat(80);
        let japanese = Encoding::CodePage(932);
        let bytes = encoded_bytes(&text, japanese)?;
        let path = Path::new("example.txt");
        let detect = |enabled, fallback| {
            decode_with_hints(
                bytes.clone(),
                Encoding::Utf8,
                Encoding::Utf8,
                Some(path),
                enabled,
                fallback,
            )
        };
        assert_eq!(detect(true, None)?, (text.clone(), japanese));
        assert_eq!(detect(false, None)?.1, Encoding::Windows1252);
        assert_eq!(
            detect(false, Some(Encoding::Ansi(932)))?,
            (text, Encoding::Ansi(932))
        );

        let declaration = b"<?xml version=\"1.0\" encoding=\"windows-1251\"?><root/>";
        let path = Path::new("example.xml");
        let declared = read_for_editor(&declaration[..], path, false, Encoding::Utf8, true)?;
        assert_eq!(declared.1, Encoding::CodePage(1251));

        let text = "日本語\0한글";
        let marked = encoded_bytes(text, Encoding::Utf16Be)?;
        for enabled in [false, true] {
            assert_eq!(
                read_for_editor(&marked[..], path, false, Encoding::Utf8, enabled)?,
                (text.to_owned(), Encoding::Utf16Be)
            );
        }
        Ok(())
    }

    #[test]
    fn remembered_dbcs_keeps_a_lead_in_the_bom_probe_and_short_reads() -> io::Result<()> {
        // The two-byte probe ends on the lead for 日, whose trail is also a lead byte.
        let bytes = b"A\x93\xfa\x93\xfa\0\n";
        let encoding = Encoding::CodePage(932);
        assert_eq!(read_as(ByteReads(bytes), encoding)?, "A日日\0\n");
        assert_eq!(
            read_with_reopen_encoding(ByteReads(bytes), encoding)?,
            ("A日日\0\n".into(), encoding)
        );
        Ok(())
    }

    #[test]
    fn stable_read_rejects_a_same_stamp_path_replacement() -> io::Result<()> {
        let temporary = std::env::temp_dir();
        let fixture = StagedSave::new(&temporary, &temporary)?;
        let path = fixture.directory.join("new");
        let previous = fixture.directory.join("previous");
        let incoming = fixture.directory.join("incoming");
        fs::write(&path, "original")?;
        fs::write(&incoming, "replaced")?;
        let stamp = FileStamp::read(&path)?;
        let modified = fs::metadata(&path)?.modified()?;
        OpenOptions::new()
            .write(true)
            .open(&incoming)?
            .set_modified(modified)?;

        let result = read_stable(&path, |file| {
            fs::rename(&path, &previous)?;
            fs::rename(&incoming, &path)?;
            assert!(FileStamp::read(&path)? == stamp);
            let text = read_as(file, Encoding::Utf8)?;
            assert_eq!(text, "original");
            Ok((text, Encoding::Utf8))
        });
        assert_eq!(
            result.err().unwrap().to_string(),
            "The file changed while it was being read. Open it again."
        );
        assert_eq!(fs::read(&path)?, b"replaced");
        assert_eq!(fs::read(&previous)?, b"original");
        fs::remove_file(previous)?;
        Ok(())
    }

    #[test]
    fn stream_detection_matches_in_memory_decoding() -> io::Result<()> {
        let ansi = Encoding::Ansi(949);
        for encoding in [Encoding::Utf16Le, Encoding::Utf16Be, Encoding::Utf8Bom] {
            let text = "🦀\r\n한글\r\n";
            let mut bytes = Vec::new();
            write_document(&mut bytes, text, encoding)?;
            assert_eq!(
                read_with_ascii(bytes.as_slice(), ansi, ansi, None)?,
                (text.to_owned(), encoding)
            );
        }
        for bytes in [
            b"".as_slice(),
            b"a",
            b"plain text",
            b"p\x00l\x00a\x00i\x00n\x00",
            b"\x80",
        ] {
            assert_eq!(
                read_with_ascii(bytes, ansi, ansi, None)?,
                decode_auto_with_ascii(bytes.to_vec(), ansi, ansi)?
            );
        }
        assert_eq!(
            read_with_ascii(&b"\xff\xfe\x00"[..], ansi, ansi, None)
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidData
        );
        Ok(())
    }

    #[test]
    fn strict_utf8_uses_one_bom_and_handles_split_sequences() -> io::Result<()> {
        let text = "\u{feff}🦀\r\n한글\n\0";
        let marked = [UTF8_BOM, text.as_bytes()].concat();
        assert_eq!(
            read_with_ascii(
                ByteReads(&marked),
                Encoding::Ansi(949),
                Encoding::Utf8,
                None
            )?,
            (text.to_owned(), Encoding::Utf8Bom)
        );
        assert_eq!(read_utf8(ByteReads(&marked))?.as_bytes(), marked);

        for bytes in [
            &b""[..],
            b"\xef",
            b"\xef\xbb",
            b"\xef\xbbA",
            b"\xef\xbb\xbe",
            UTF8_BOM,
        ] {
            let expected = decode_auto(bytes.to_vec())?;
            let actual = read_with_ascii(ByteReads(bytes), Encoding::Utf8, Encoding::Utf8, None)?;
            assert_eq!(actual, expected);
        }

        for payload in [
            &b"line\r\n\xf0\x9f\xa6"[..],
            b"line\r\n\xed\xa0\x80",
            b"line\r\n\xc0\x80",
            b"line\r\n\xf0\x9f\xa6A",
        ] {
            let marked = [UTF8_BOM, payload].concat();
            let expected = std::str::from_utf8(payload).unwrap_err();
            for error in [
                read_utf8(ByteReads(payload)).unwrap_err(),
                read_with_ascii(ByteReads(&marked), Encoding::Utf8, Encoding::Utf8, None)
                    .unwrap_err(),
            ] {
                assert_eq!(error.kind(), io::ErrorKind::InvalidData);
                assert_eq!(
                    error.get_ref().and_then(|cause| cause.downcast_ref()),
                    Some(&expected)
                );
            }
        }
        Ok(())
    }

    #[test]
    fn failed_legacy_encoding_does_not_replace_saved_file() -> io::Result<()> {
        let temporary = std::env::temp_dir();
        let fixture = StagedSave::new(&temporary, &temporary)?;
        let path = fixture.directory.join("new");
        fs::write(&path, b"previous bytes\r\n")?;
        let text = format!("{}🦀", "x".repeat(256 * 1024));
        let encoding = Encoding::CodePage(28604);
        assert_eq!(
            validate_encoding(&text, encoding).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            save(&path, &text, encoding).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(fs::read(path)?, b"previous bytes\r\n");
        assert_eq!(fs::read_dir(&fixture.directory)?.count(), 1);
        Ok(())
    }

    #[test]
    fn xml_declarations_select_reversible_encoding_without_overriding_bom() -> io::Result<()> {
        let path = Path::new("example.xml");
        for (label, value, raw, encoding) in [
            (
                "windows-1251",
                "Привет",
                &b"\xcf\xf0\xe8\xe2\xe5\xf2"[..],
                Encoding::CodePage(1251),
            ),
            ("Shift_JIS", "あ", &b"\x82\xa0"[..], Encoding::CodePage(932)),
        ] {
            let declaration = format!("<?xml version='1.0' encoding='{label}'?>\r\n");
            let text = format!("{declaration}<doc>{value}</doc>\n");
            let bytes = [declaration.as_bytes(), b"<doc>", raw, b"</doc>\n"].concat();
            let editor = read_with_ascii(
                ByteReads(&bytes),
                Encoding::Ansi(949),
                Encoding::Utf8,
                Some(path),
            )?;
            assert_eq!(editor, (text.clone(), encoding));
            assert_eq!(decode_auto_for_path(bytes.clone(), path)?, editor);
            assert_eq!(
                decode_auto_for_path(bytes.clone(), Path::new("example.txt"))?,
                decode_auto(bytes.clone())?
            );
            let mut saved = Vec::new();
            write_document(&mut saved, &editor.0, editor.1)?;
            assert_eq!(saved, bytes);

            let marked = [UTF8_BOM, text.as_bytes()].concat();
            assert_eq!(
                decode_auto_for_path(marked, path)?,
                (text, Encoding::Utf8Bom)
            );
        }
        let invalid = b"<?xml version='1.0' encoding='Shift_JIS'?>\x82".to_vec();
        assert_eq!(
            decode_auto_for_path(invalid.clone(), path)?,
            decode_auto(invalid)?
        );
        Ok(())
    }

    #[test]
    fn raw_save_preserves_exact_bytes_and_rejects_a_stale_target() -> io::Result<()> {
        let temporary = std::env::temp_dir();
        let fixture = StagedSave::new(&temporary, &temporary)?;
        let path = fixture.directory.join("new");
        let initial = b"\xff\xfe\0\x80\r\n\0\xd8";
        save_bytes(&path, initial, None)?;
        assert_eq!(fs::read(&path)?, initial);
        let original = SaveTarget::capture(&path)?;

        let replacement = b"\x81\0\xef\xbb\xbf";
        save_bytes(&path, replacement, Some(&original))?;
        assert_eq!(fs::read(&path)?, replacement);
        assert_eq!(
            save_bytes(&path, b"stale", Some(&original))
                .unwrap_err()
                .to_string(),
            target_changed().to_string()
        );
        assert_eq!(fs::read(&path)?, replacement);

        let named_stream = path.with_file_name("new:fixture");
        assert_eq!(
            save_bytes(&named_stream, b"no", None).unwrap_err().kind(),
            io::ErrorKind::Unsupported
        );
        save_bytes(&path, b"", None)?;
        assert!(fs::read(&path)?.is_empty());
        assert_eq!(fs::read_dir(&fixture.directory)?.count(), 1);
        Ok(())
    }

    #[test]
    fn approved_save_checks_identity_and_never_overwrites_a_new_target() -> io::Result<()> {
        let temporary = std::env::temp_dir();
        let fixture = StagedSave::new(&temporary, &temporary)?;
        let path = fixture.directory.join("new");
        let vacant = SaveTarget::capture(&path)?;
        assert!(vacant.matches_stamp(None));
        let changed = save_with(&path, SaveCheck::Approved(&vacant), |file| {
            file.write_all(b"staged text")?;
            fs::write(&path, b"competing file")
        });
        assert_eq!(
            changed.unwrap_err().to_string(),
            target_changed().to_string()
        );
        assert_eq!(fs::read(&path)?, b"competing file");

        let original = SaveTarget::capture(&path)?;
        let stamp = FileStamp::read(&path)?;
        assert!(original.matches_stamp(stamp));
        let renamed = fixture.directory.join("previous");
        let modified = fs::metadata(&path)?.modified()?;
        fs::rename(&path, &renamed)?;
        fs::write(&path, b"newer contents")?;
        OpenOptions::new()
            .write(true)
            .open(&path)?
            .set_modified(modified)?;
        assert!(FileStamp::read(&path)? == stamp);
        assert_eq!(
            original.lock(&path).unwrap_err().to_string(),
            target_changed().to_string()
        );
        assert_eq!(fs::read(&path)?, b"newer contents");
        assert_eq!(fs::read(&renamed)?, b"competing file");
        fs::remove_file(renamed)?;
        Ok(())
    }

    #[test]
    fn search_approval_keeps_the_identity_of_the_handle_that_was_read() -> io::Result<()> {
        let temporary = std::env::temp_dir();
        let fixture = StagedSave::new(&temporary, &temporary)?;
        let path = fixture.directory.join("new");
        let previous = fixture.directory.join("previous");
        fs::write(&path, b"older match")?;
        let file = fs::File::open(&path)?;
        let metadata = file.metadata()?;
        let stamp = FileStamp::from_metadata(&metadata);
        let approval = SaveTarget::capture_open(&path, &file)?;
        assert!(approval.matches_open(&file)?);
        assert!(approval.matches_stamp(Some(stamp)));
        fs::rename(&path, &previous)?;
        fs::write(&path, b"other match")?;
        OpenOptions::new()
            .write(true)
            .open(&path)?
            .set_modified(metadata.modified()?)?;
        assert!(FileStamp::read(&path)? == Some(stamp));

        assert!(!read_path_matches(&path, &file, stamp, true)?);
        assert!(save_approved(&path, "stale search", Encoding::Utf8, Some(&approval)).is_err());
        assert_eq!(fs::read(&path)?, b"other match");
        assert_eq!(fs::read(&previous)?, b"older match");
        drop(file);
        fs::remove_file(previous)?;
        Ok(())
    }

    #[test]
    fn approved_save_locks_writes_and_handles_vacant_or_missing_names() -> io::Result<()> {
        let temporary = std::env::temp_dir();
        let fixture = StagedSave::new(&temporary, &temporary)?;
        let path = fixture.directory.join("new");
        let vacant = SaveTarget::capture(&path)?;
        save_approved(&path, "created", Encoding::Utf8, Some(&vacant))?;
        let original = SaveTarget::capture(&path)?;
        let lock = original.lock(&path)?;
        assert!(fs::write(&path, b"concurrent write").is_err());
        drop(lock);
        save_approved(&path, "saved", Encoding::Utf8, Some(&original))?;
        assert_eq!(fs::read(&path)?, b"saved");

        let original = SaveTarget::capture(&path)?;
        let missing = save_with(&path, SaveCheck::Approved(&original), |file| {
            file.write_all(b"staged text")?;
            fs::remove_file(&path)
        });
        assert_eq!(
            missing.unwrap_err().to_string(),
            target_changed().to_string()
        );
        assert!(!path.exists());
        assert_eq!(fs::read_dir(&fixture.directory)?.count(), 0);
        Ok(())
    }

    #[test]
    fn staged_write_failure_keeps_previous_target_and_removes_stage() -> io::Result<()> {
        let temporary = std::env::temp_dir();
        let fixture = StagedSave::new(&temporary, &temporary)?;
        let path = fixture.directory.join("new");
        fs::write(&path, b"original\xff\0")?;
        let failed = save_with(&path, SaveCheck::Unchecked, |file| {
            file.write_all(b"partial staged bytes")?;
            Err(io::Error::other("injected writer error"))
        });
        assert_eq!(failed.unwrap_err().to_string(), "injected writer error");
        assert_eq!(fs::read(&path)?, b"original\xff\0");

        let locked = OpenOptions::new().read(true).share_mode(0).open(&path)?;
        assert!(save_bytes(&path, b"cannot replace locked file", None).is_err());
        drop(locked);
        assert_eq!(fs::read(&path)?, b"original\xff\0");
        assert_eq!(fs::read_dir(&fixture.directory)?.count(), 1);
        Ok(())
    }

    #[test]
    fn in_memory_encoding_matches_file_bom_and_codepage_rules() -> io::Result<()> {
        let text = "한\0\r\n";
        assert_eq!(encoded_bytes(text, Encoding::Utf8)?, text.as_bytes());
        assert_eq!(encoded_bytes(text, Encoding::Ansi(65001))?, text.as_bytes());
        assert_eq!(
            encoded_bytes(text, Encoding::Utf8Bom)?,
            [UTF8_BOM, text.as_bytes()].concat()
        );
        assert_eq!(
            encoded_bytes(text, Encoding::Utf16Le)?,
            b"\xff\xfe\x5c\xd5\0\0\r\0\n\0"
        );
        assert_eq!(
            encoded_bytes(text, Encoding::Utf16BeNoBom)?,
            b"\xd5\x5c\0\0\0\r\0\n"
        );
        assert_eq!(
            encoded_bytes(text, Encoding::Windows949)?,
            b"\xc7\xd1\0\r\n"
        );
        assert_eq!(
            encoded_bytes("🦀", Encoding::Windows949)
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
        Ok(())
    }

    #[test]
    fn html_legacy_charset_selects_reversible_encoding_and_keeps_bom_priority() -> io::Result<()> {
        let path = Path::new("example.html");
        for (label, value, raw, encoding) in [
            (
                "windows-1251",
                "Привет",
                &b"\xcf\xf0\xe8\xe2\xe5\xf2"[..],
                Encoding::CodePage(1251),
            ),
            ("Shift_JIS", "あ", &b"\x82\xa0"[..], Encoding::CodePage(932)),
        ] {
            let head = format!(
                "<head><meta content='text/html; charset={label}' http-equiv=Content-Type></head>\r\n<body>"
            );
            let text = format!("{head}{value}</body>\n");
            let bytes = [head.as_bytes(), raw, b"</body>\n"].concat();
            let editor = read_with_ascii(
                ByteReads(&bytes),
                Encoding::Ansi(949),
                Encoding::Utf8,
                Some(path),
            )?;
            assert_eq!(editor, (text.clone(), encoding));
            assert_eq!(decode_auto_for_path(bytes.clone(), path)?, editor);
            assert_eq!(encoded_bytes(&editor.0, editor.1)?, bytes);
            let marked = [UTF8_BOM, text.as_bytes()].concat();
            assert_eq!(
                decode_auto_for_path(marked, path)?,
                (text, Encoding::Utf8Bom)
            );
        }
        let invalid =
            b"<meta http-equiv='content-type' content='text/html; charset=Shift_JIS'>\x82".to_vec();
        assert_eq!(
            decode_auto_for_path(invalid.clone(), path)?,
            decode_auto(invalid)?
        );
        Ok(())
    }
}
