use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::{self, Metadata, OpenOptions};
use std::io::{self, BufReader, Read, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::atomic::{AtomicU64, Ordering};

use quick_xml::events::attributes::Attribute;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, Event};
use quick_xml::{Reader, Writer, XmlVersion};
use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_LOCK_VIOLATION, ERROR_NOT_READY, ERROR_SHARING_VIOLATION,
};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_SHARE_READ, GetDriveTypeW, GetFileInformationByHandle, GetFinalPathNameByHandleW,
    GetShortPathNameW,
};

use crate::document::{self, Encoding};
use crate::editor::{Editor, ViewState};
use crate::hash_tools::sha256;
use crate::plugin_encoding::Mode as PluginEncoding;
use crate::session::{
    EncodingProvenance, Entry, FileStamp, MAX_BYTES, MAX_WORKSPACE_EXPANSIONS, Pane, RawRecovery,
    RecoveryWriter, Snapshot, valid_untitled_name,
};

#[path = "session_recovery_mirror.rs"]
mod recovery_mirror;
pub(crate) use recovery_mirror::write as write_recovery_mirror;
pub(crate) use recovery_mirror::read as read_recovery_mirror;

pub(crate) const MAX_FILE_RECORDS: usize = 10_000;
const MAX_XML_DEPTH: usize = 128;
const MAX_PATH_UNITS: usize = 32_767;
const UTF8_BOM: &[u8] = b"\xef\xbb\xbf";
const UTF16_LE_BOM: &[u8] = b"\xff\xfe";
const UTF16_BE_BOM: &[u8] = b"\xfe\xff";

pub fn read(path: &Path) -> io::Result<Snapshot> {
    read_with_profile(path, false)
}

pub(crate) fn read_startup(path: &Path) -> io::Result<Snapshot> {
    read_with_profile(path, true)
}

fn read_with_profile(path: &Path, startup: bool) -> io::Result<Snapshot> {
    let (path, file) = open_source(path)?;
    let stamp = FileStamp::from_metadata(&file.metadata()?);
    read_open_source(path, BufReader::new(file), stamp, startup)
}

pub(crate) fn read_open_source(
    path: PathBuf,
    reader: BufReader<fs::File>,
    stamp: FileStamp,
    startup: bool,
) -> io::Result<Snapshot> {
    let mut source = parse_source(&path, reader, stamp)?;
    let directory = path.parent().expect("a local file has a directory");
    if startup {
        source.cloud_backup_root = cloud_backup_root(directory);
    }
    build_snapshot(source, directory)
}

/// Legacy plugin queries inspect records without loading documents or backups.
pub fn file_names(path: &Path) -> io::Result<Vec<String>> {
    let (path, file) = open_source(path)?;
    let stamp = FileStamp::from_metadata(&file.metadata()?);
    let source = parse_source(&path, BufReader::new(file), stamp)?;
    Ok(source
        .files
        .into_iter()
        .flatten()
        .filter_map(|file| file.filename)
        .collect())
}

pub(crate) fn open_source(path: &Path) -> io::Result<(PathBuf, fs::File)> {
    let path = local_absolute(&std::path::absolute(path)?, None)?;
    let path = existing_file(&path)?.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "The session XML file was not found.",
        )
    })?;
    let file = open_backup(&path)?;
    Ok((path, file))
}

fn parse_source(
    path: &Path,
    mut reader: BufReader<fs::File>,
    stamp: FileStamp,
) -> io::Result<LegacySession> {
    let metadata = reader.get_ref().metadata()?;
    if !metadata.is_file()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || final_local_name(reader.get_ref())? != path
    {
        return Err(denied_path());
    }
    let bytes = read_bounded_reader(&mut reader, &metadata, MAX_BYTES)?;
    if local_metadata(path)?.is_none()
        || !document::read_path_matches(path, reader.get_ref(), stamp, true)?
    {
        return Err(io::Error::other(
            "The session changed while it was being read. Open it again.",
        ));
    }
    let xml = document::decode(&bytes, bom_encoding(&bytes).unwrap_or(Encoding::Utf8))?;
    if xml.len() as u64 > MAX_BYTES {
        return Err(recovery_limit());
    }
    parse(&xml)
}

#[derive(Default)]
struct LegacySession {
    active: Pane,
    notex_display_coordinates: bool,
    split_ratio: Option<u16>,
    split_direction: crate::split_layout::Direction,
    selected: [usize; 2],
    files: [Vec<LegacyFile>; 2],
    folders: Vec<LegacyFolder>,
    file_browser: bool,
    cloud_backup_root: Option<PathBuf>,
    managed_recovery: bool,
}

struct LegacyFolder {
    folder: String,
    expanded: Vec<String>,
}

struct LegacyFile {
    filename: Option<String>,
    backup: Option<String>,
    raw: Option<RawReference>,
    view: ViewState,
    encoding: Option<Encoding>,
    encoding_provenance: EncodingProvenance,
    language: Option<String>,
    timestamp: Option<u64>,
    bookmarks: Vec<usize>,
    folds: Vec<usize>,
    read_only: bool,
    rtl: bool,
    pinned: bool,
    tab_color: Option<u8>,
    eol_mode: Option<u8>,
    renamed_untitled: bool,
    anonymous_untitled: bool,
}

impl LegacyFile {
    fn read(node: &BytesStart<'_>, notex_display_coordinates: bool) -> io::Result<Self> {
        let low = filetime_word(node, "originalFileLastModifTimestamp")?;
        let high = filetime_word(node, "originalFileLastModifTimestampHigh")?;
        let timestamp = (u64::from(high) << 32) | u64::from(low);
        let encoding = attribute(node, "notexEncoding")?
            .as_deref()
            .and_then(parse_encoding_label)
            .or(number::<i32>(node, "encoding")?
                .and_then(|value| u16::try_from(value).ok())
                .and_then(|code_page| {
                    if code_page == 0 {
                        Some(Encoding::system_ansi())
                    } else {
                        Encoding::from_code_page(code_page)
                    }
                }));
        let backup = attribute(node, "backupFilePath")?.or(attribute(node,"notexCloneBackup")?);
        let raw = RawReference::read(node)?;
        if backup.is_some() && raw.is_some() {
            return Err(invalid_xml("raw recovery conflicts with a text backup"));
        }
        let first_line = number(node, "firstVisibleLine")?.unwrap_or(0);
        let document_coordinates =
            !notex_display_coordinates || yes(node, "notexViewportDocumentLine")?;
        Ok(Self {
            filename: raw_attribute(node, "filename")?,
            backup,
            raw,
            view: ViewState {
                anchor: number(node, "startPos")?.unwrap_or(0),
                caret: number(node, "endPos")?.unwrap_or(0),
                selection_mode: number::<u8>(node, "selMode")?
                    .filter(|mode| *mode <= 3)
                    .unwrap_or(0),
                first_line,
                first_document_line: document_coordinates.then_some(first_line),
                wrap_offset: number(node, "offset")?.unwrap_or(0),
                wrap_count: number(node, "wrapCount")?.unwrap_or(0),
                scroll_width: number(node, "scrollWidth")?,
                x_offset: number(node, "xOffset")?.unwrap_or(0),
            },
            encoding,
            encoding_provenance: EncodingProvenance {
                reopen: attribute(node, "notexReopenEncoding")?
                    .as_deref()
                    .and_then(parse_encoding_label),
                pending_conversion: yes(node, "notexPendingEncodingConversion")?,
            },
            language: attribute(node, "lang")?,
            timestamp: (timestamp != 0).then_some(timestamp),
            bookmarks: Vec::new(),
            folds: Vec::new(),
            read_only: yes(node, "userReadOnly")?,
            rtl: yes(node, "RTL")?,
            pinned: yes(node, "tabPinned")?,
            tab_color: number::<u8>(node, "tabColourId")?
                .filter(|&color| color < crate::tab_colors::COUNT),
            eol_mode: number::<u8>(node, "notexEol")?.filter(|&mode| mode <= 2),
            renamed_untitled: yes(node, "untitleTabRenamed")?,
            anonymous_untitled: yes(node, "notexUntitled")?,
        })
    }
}

#[derive(Eq, PartialEq)]
struct RawReference {
    name: String,
    mode: PluginEncoding,
    size: u64,
    sha256: Option<String>,
}

impl RawReference {
    fn read(node: &BytesStart<'_>) -> io::Result<Option<Self>> {
        let values = (
            raw_attribute(node, "notexRawBackup")?,
            raw_attribute(node, "notexRawMode")?,
            raw_attribute(node, "notexRawSize")?,
            raw_attribute(node, "notexRawSha256")?,
        );
        let (name, mode, size, sha256) = match values {
            (None, None, None, None) => return Ok(None),
            (Some(name), Some(mode), Some(size), sha256) => (name, mode, size, sha256),
            _ => return Err(invalid_xml("incomplete raw recovery reference")),
        };
        for attribute in node.attributes() {
            attribute.map_err(invalid_xml)?;
        }
        if !valid_raw_name(&name) {
            return Err(invalid_xml("unsafe raw recovery filename"));
        }
        let mode = mode
            .parse()
            .ok()
            .and_then(PluginEncoding::from_id)
            .ok_or_else(|| invalid_xml("unknown raw recovery mode"))?;
        let size = size
            .parse::<u64>()
            .ok()
            .filter(|&size| size <= MAX_BYTES)
            .ok_or_else(|| invalid_xml("invalid raw recovery size"))?;
        let sha256 = sha256
            .map(|digest| {
                if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return Err(invalid_xml("invalid raw recovery SHA-256"));
                }
                Ok(digest.to_ascii_lowercase())
            })
            .transpose()?;
        Ok(Some(Self {
            name,
            mode,
            size,
            sha256,
        }))
    }
}

fn valid_raw_name(name: &str) -> bool {
    name.len() <= 100
        && name
            .strip_prefix("notex-session-")
            .and_then(|name| name.strip_suffix(".raw"))
            .is_some_and(|name| {
                name.split('-').count() == 4
                    && name.split('-').all(|field| {
                        !field.is_empty() && field.bytes().all(|byte| byte.is_ascii_digit())
                    })
            })
}

#[derive(Clone, Copy)]
enum Scope {
    Root,
    Session,
    View(Pane),
    File(Pane),
    FileBrowser,
    WorkspaceRoot,
    Ignored,
}

#[derive(Default)]
struct Parser {
    source: LegacySession,
    seen_root: bool,
    seen_session: bool,
    seen_views: [bool; 2],
    workspace_expansions: usize,
}

fn parse(xml: &str) -> io::Result<LegacySession> {
    let mut reader = Reader::from_str(xml);
    let mut parser = Parser::default();
    let mut scopes = Vec::new();
    loop {
        match reader.read_event().map_err(invalid_xml)? {
            Event::Start(node) => {
                if scopes.len() >= MAX_XML_DEPTH {
                    return Err(invalid_xml("too many nested elements"));
                }
                scopes.push(parser.enter(scopes.last().copied(), &node)?);
            }
            Event::Empty(node) => {
                parser.enter(scopes.last().copied(), &node)?;
            }
            Event::End(_) => {
                scopes.pop();
            }
            Event::Text(text)
                if scopes.is_empty()
                    && text
                        .as_ref()
                        .bytes()
                        .any(|byte| !byte.is_ascii_whitespace()) =>
            {
                return Err(invalid_xml("text outside the document root"));
            }
            Event::DocType(_) => {
                return Err(invalid_xml("document type declarations are unsupported"));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !parser.seen_session || !scopes.is_empty() {
        return Err(invalid_xml(
            "expected a complete NotepadPlus/Session element",
        ));
    }
    Ok(parser.source)
}

impl Parser {
    fn enter(&mut self, parent: Option<Scope>, node: &BytesStart<'_>) -> io::Result<Scope> {
        match (parent, node.name().as_ref()) {
            (None, "NotepadPlus") if !self.seen_root => {
                self.seen_root = true;
                self.source.managed_recovery =
                    attribute(node, "notexRecoveryMirror")?.is_some_and(|version| version == "1");
                Ok(Scope::Root)
            }
            (None, _) => Err(invalid_xml("expected one NotepadPlus root")),
            (Some(Scope::Root), "Session") if !self.seen_session => {
                self.seen_session = true;
                // Older notex XML used display-line coordinates without a file marker.
                self.source.notex_display_coordinates = node
                    .try_get_attribute("notexSplitRatio")
                    .map_err(invalid_xml)?
                    .is_some();
                self.source.split_ratio = number(node, "notexSplitRatio")?;
                self.source.split_direction = crate::split_layout::Direction::from_id(
                    attribute(node, "notexSplitDirection")?
                        .as_deref()
                        .unwrap_or_default(),
                );
                if number::<usize>(node, "activeView")? == Some(1) {
                    self.source.active = Pane::Secondary;
                }
                Ok(Scope::Session)
            }
            (Some(Scope::Root), "Session") => Err(invalid_xml("duplicate Session element")),
            (Some(Scope::Session), "mainView") => self.view(node, Pane::Primary),
            (Some(Scope::Session), "subView") => self.view(node, Pane::Secondary),
            (Some(Scope::View(pane)), "File") => {
                if self.source.files.iter().map(Vec::len).sum::<usize>() >= MAX_FILE_RECORDS {
                    return Err(invalid_xml("more than 10,000 file records"));
                }
                self.source.files[pane as usize].push(LegacyFile::read(
                    node,
                    self.source.notex_display_coordinates,
                )?);
                Ok(Scope::File(pane))
            }
            (Some(Scope::File(pane)), tag @ ("Mark" | "Fold")) => {
                if let Some(line) = number(node, "line")? {
                    let file = self.source.files[pane as usize]
                        .last_mut()
                        .expect("inside File");
                    let lines = if tag == "Mark" {
                        &mut file.bookmarks
                    } else {
                        &mut file.folds
                    };
                    lines.push(line);
                }
                Ok(Scope::Ignored)
            }
            (Some(Scope::Session), "FileBrowser") => {
                self.source.file_browser = true;
                Ok(Scope::FileBrowser)
            }
            (Some(Scope::FileBrowser), "root") => {
                if let Some(folder) = attribute(node, "foldername")? {
                    self.source.folders.push(LegacyFolder {
                        folder,
                        expanded: Vec::new(),
                    });
                    return Ok(Scope::WorkspaceRoot);
                }
                Ok(Scope::Ignored)
            }
            (Some(Scope::WorkspaceRoot), "expanded")
                if self.workspace_expansions < MAX_WORKSPACE_EXPANSIONS =>
            {
                if let Some(path) = attribute(node, "path")? {
                    self.source
                        .folders
                        .last_mut()
                        .expect("inside workspace root")
                        .expanded
                        .push(path);
                    self.workspace_expansions += 1;
                }
                Ok(Scope::Ignored)
            }
            _ => Ok(Scope::Ignored),
        }
    }

    fn view(&mut self, node: &BytesStart<'_>, pane: Pane) -> io::Result<Scope> {
        if self.seen_views[pane as usize] {
            return Err(invalid_xml("duplicate view element"));
        }
        self.seen_views[pane as usize] = true;
        self.source.selected[pane as usize] = number(node, "activeIndex")?.unwrap_or(0);
        Ok(Scope::View(pane))
    }
}

fn attribute(node: &BytesStart<'_>, name: &str) -> io::Result<Option<String>> {
    Ok(raw_attribute(node, name)?.filter(|value| !value.is_empty()))
}

fn raw_attribute(node: &BytesStart<'_>, name: &str) -> io::Result<Option<String>> {
    node.try_get_attribute(name)
        .map_err(invalid_xml)?
        .map(
            |attribute| match attribute.normalized_value(XmlVersion::Explicit1_0) {
                Ok(value) => Ok(value.into_owned()),
                Err(error) => {
                    let value = legacy_surrogate_references(&attribute.value)
                        .ok_or_else(|| invalid_xml(error))?;
                    Attribute {
                        key: attribute.key,
                        value: Cow::Owned(value),
                    }
                    .normalized_value(XmlVersion::Explicit1_0)
                    .map(|value| value.into_owned())
                    .map_err(invalid_xml)
                }
            },
        )
        .transpose()
}

// Older hosts wrote supplementary Windows path characters as adjacent
// hexadecimal references to UTF-16 units. Repair exact surrogate pairs in
// attribute values only. The XML parser still rejects isolated references.
fn legacy_surrogate_references(raw: &str) -> Option<String> {
    let mut result = None;
    let mut copied = 0;
    for (start, _) in raw.match_indices("&#x") {
        if start < copied {
            continue;
        }
        let pair = &raw[start..];
        if pair.get(7..11) != Some(";&#x") || pair.get(15..16) != Some(";") {
            continue;
        }
        let Some(high) = pair
            .get(3..7)
            .and_then(|hex| u16::from_str_radix(hex, 16).ok())
        else {
            continue;
        };
        let Some(low) = pair
            .get(11..15)
            .and_then(|hex| u16::from_str_radix(hex, 16).ok())
        else {
            continue;
        };
        if !(0xD800..=0xDBFF).contains(&high) || !(0xDC00..=0xDFFF).contains(&low) {
            continue;
        }
        let output = result.get_or_insert_with(|| String::with_capacity(raw.len()));
        output.push_str(&raw[copied..start]);
        output.extend(char::decode_utf16([high, low]).flatten());
        copied = start + 16;
    }
    result.map(|mut output| {
        output.push_str(&raw[copied..]);
        output
    })
}

fn number<T: std::str::FromStr>(node: &BytesStart<'_>, name: &str) -> io::Result<Option<T>> {
    Ok(attribute(node, name)?.and_then(|value| value.trim().parse().ok()))
}

fn filetime_word(node: &BytesStart<'_>, name: &str) -> io::Result<u32> {
    // Older hosts serialized the two DWORD fields as signed decimal integers.
    Ok(attribute(node, name)?
        .and_then(|value| {
            let value = value.trim();
            value
                .parse::<u32>()
                .or_else(|_| value.parse::<i32>().map(|bits| bits as u32))
                .ok()
        })
        .unwrap_or(0))
}

fn yes(node: &BytesStart<'_>, name: &str) -> io::Result<bool> {
    Ok(attribute(node, name)?.is_some_and(|value| value.eq_ignore_ascii_case("yes")))
}

fn invalid_xml(reason: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("Invalid session XML: {reason}."),
    )
}

fn denied_path() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Session paths must refer to ordinary local files or folders.",
    )
}

pub(crate) fn local_absolute(path: &Path, relative_to: Option<&Path>) -> io::Result<PathBuf> {
    if path
        .components()
        .any(|component| component == Component::ParentDir)
    {
        return Err(denied_path());
    }
    let joined;
    let path = if path.is_absolute() {
        path
    } else {
        if path.has_root() || matches!(path.components().next(), Some(Component::Prefix(_))) {
            return Err(denied_path());
        }
        joined = relative_to.ok_or_else(denied_path)?.join(path);
        &joined
    };
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return Err(denied_path());
    };
    let drive = match prefix.kind() {
        Prefix::Disk(drive) | Prefix::VerbatimDisk(drive) => drive.to_ascii_uppercase(),
        _ => return Err(denied_path()),
    };
    if components.next() != Some(Component::RootDir) {
        return Err(denied_path());
    }
    let mut local = PathBuf::from(format!("{}:\\", char::from(drive)));
    for component in components {
        match component {
            Component::Normal(name) if name.to_str().is_some_and(safe_name) => local.push(name),
            Component::CurDir => {}
            _ => return Err(denied_path()),
        }
    }
    Ok(local)
}

fn safe_name(name: &str) -> bool {
    if name.is_empty()
        || name.ends_with([' ', '.'])
        || name
            .chars()
            .any(|ch| ch <= '\u{1f}' || "<>:\"|?*".contains(ch))
    {
        return false;
    }
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) && !base
        .strip_prefix("COM")
        .or_else(|| base.strip_prefix("LPT"))
        .is_some_and(|suffix| {
            matches!(
                suffix,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

pub(crate) fn local_metadata(path: &Path) -> io::Result<Option<Metadata>> {
    let root = path
        .ancestors()
        .filter(|ancestor| ancestor.has_root())
        .last()
        .ok_or_else(denied_path)?;
    let wide: Vec<_> = root.as_os_str().encode_wide().chain([0]).collect();
    // DRIVE_REMOVABLE, DRIVE_FIXED, DRIVE_CDROM and DRIVE_RAMDISK. A mapped
    // drive letter is not sufficient proof that a path is local.
    if !matches!(unsafe { GetDriveTypeW(wide.as_ptr()) }, 2 | 3 | 5 | 6) {
        return Err(denied_path());
    }
    let ancestors: Vec<_> = path
        .ancestors()
        .filter(|ancestor| ancestor.has_root())
        .collect();
    let mut metadata = None;
    // Inspect each component before visiting its children. This prevents a
    // junction, symlink or volume mount from redirecting a checked path.
    for ancestor in ancestors.into_iter().rev() {
        match fs::symlink_metadata(ancestor) {
            Ok(info) if info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 => {
                metadata = Some(info)
            }
            Ok(_) => return Err(denied_path()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        }
    }
    Ok(metadata)
}

fn existing_file(path: &Path) -> io::Result<Option<PathBuf>> {
    match local_metadata(path)? {
        Some(metadata) if metadata.is_file() => {
            Ok(Some(local_absolute(&fs::canonicalize(path)?, None)?))
        }
        _ => Ok(None),
    }
}

pub(crate) fn existing_local_file(path: &Path) -> Option<PathBuf> {
    let path = local_absolute(path, None).ok()?;
    existing_file(&path).ok().flatten()
}

pub(crate) fn placeholder_metadata(path: &Path) -> io::Result<Option<Metadata>> {
    if path
        .as_os_str()
        .encode_wide()
        .take(MAX_PATH_UNITS + 1)
        .count()
        > MAX_PATH_UNITS
    {
        return Err(denied_path());
    }
    let path = local_absolute(path, None)?;
    if path.file_name().is_none() {
        return Err(denied_path());
    }
    let metadata = local_metadata(&path)?;
    if metadata
        .as_ref()
        .is_some_and(|metadata| !metadata.is_file())
    {
        return Err(denied_path());
    }
    Ok(metadata)
}

pub(crate) fn document_unavailable(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound
        || error.raw_os_error().is_some_and(|code| {
            matches!(
                code as u32,
                ERROR_ACCESS_DENIED
                    | ERROR_NOT_READY
                    | ERROR_SHARING_VIOLATION
                    | ERROR_LOCK_VIOLATION
            )
        })
}

pub(crate) fn can_keep_unavailable(path: &Path) -> bool {
    match placeholder_metadata(path) {
        Ok(_) => true,
        Err(error) => document_unavailable(&error),
    }
}

fn existing_directory(path: &Path) -> io::Result<Option<PathBuf>> {
    match local_metadata(path)? {
        Some(metadata) if metadata.is_dir() => {
            Ok(Some(local_absolute(&fs::canonicalize(path)?, None)?))
        }
        _ => Ok(None),
    }
}

fn read_bounded(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    read_bounded_file(path, open_backup(path)?, limit)
}

fn open_backup(path: &Path) -> io::Result<fs::File> {
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

fn read_bounded_file(path: &Path, file: fs::File, limit: u64) -> io::Result<Vec<u8>> {
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || final_local_name(&file)? != path
    {
        return Err(denied_path());
    }
    let stamp = FileStamp::from_metadata(&metadata);
    let bytes = read_bounded_reader(&file, &metadata, limit)?;
    if local_metadata(path)?.is_none() || !document::read_path_matches(path, &file, stamp, true)? {
        return Err(io::Error::other(
            "The recovery backup changed while it was being read. Open the session again.",
        ));
    }
    Ok(bytes)
}

fn read_bounded_reader(reader: impl Read, metadata: &Metadata, limit: u64) -> io::Result<Vec<u8>> {
    if metadata.len() > limit {
        return Err(recovery_limit());
    }
    let mut bytes = Vec::new();
    reader.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(recovery_limit());
    }
    Ok(bytes)
}

fn recovery_limit() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Session data exceeds the 64 MiB recovery limit.",
    )
}

fn backup_roots(directory: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for candidate in std::iter::once(directory.join("backup")).chain(
        std::env::var_os("APPDATA")
            .map(|appdata| PathBuf::from(appdata).join("Notepad++").join("backup")),
    ) {
        if let Ok(candidate) = local_absolute(&candidate, None)
            && let Ok(Some(root)) = existing_directory(&candidate)
            && !roots.contains(&root)
        {
            roots.push(root);
        }
    }
    roots
}

fn cloud_backup_root(directory: &Path) -> Option<PathBuf> {
    // Startup has already selected this profile. A named XML import must
    // never use a nearby choice file to authorize a different backup root.
    let choice = existing_file(&directory.join("cloud").join("choice")).ok()??;
    let bytes = read_bounded(&choice, (MAX_PATH_UNITS * 4) as u64).ok()?;
    let configured = Path::new(std::str::from_utf8(&bytes).ok()?);
    let configured = local_absolute(configured, None).ok()?;
    existing_directory(&configured.join("backup")).ok()?
}

fn original_backup_name(name: &std::ffi::OsStr) -> bool {
    let Some((filename, stamp)) = name.to_str().and_then(|name| name.rsplit_once('@')) else {
        return false;
    };
    !filename.is_empty()
        && stamp.len() == 17
        && stamp.bytes().enumerate().all(|(index, byte)| match index {
            4 | 7 => byte == b'-',
            10 => byte == b'_',
            _ => byte.is_ascii_digit(),
        })
}

/// The 8.3 spelling of an existing path. It equals the path where the volume
/// keeps no short names.
fn short_spelling(path: &Path) -> Option<PathBuf> {
    let units: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut short = vec![0u16; MAX_PATH_UNITS + 1];
    let length = unsafe {
        GetShortPathNameW(units.as_ptr(), short.as_mut_ptr(), short.len() as u32)
    } as usize;
    (1..short.len())
        .contains(&length)
        .then(|| PathBuf::from(OsString::from_wide(&short[..length])))
}

/// Whether the path is spelled below the root, by the long or the 8.3 name of
/// each folder. Only the root is looked up, never the path.
fn spelled_below(root: &Path, path: &Path) -> bool {
    use crate::workspace::{relative_parts, same_name};
    if relative_parts(root, path).is_some_and(|parts| !parts.is_empty()) {
        return true;
    }
    if !path.as_os_str().encode_wide().any(|unit| unit == u16::from(b'~')) {
        return false;
    }
    let Some(short) = short_spelling(root) else {
        return false;
    };
    let mut names = path.components().map(Component::as_os_str);
    root.components()
        .zip(short.components())
        .all(|(long, short)| {
            names.next().is_some_and(|name| {
                same_name(long.as_os_str(), name) || same_name(short.as_os_str(), name)
            })
        })
        && names.next().is_some()
}

fn backup_path(
    roots: &[PathBuf],
    cloud: Option<&Path>,
    directory: &Path,
    value: &str,
) -> Option<PathBuf> {
    let requested = local_absolute(Path::new(value), Some(directory)).ok()?;
    let name = requested.file_name()?;
    let verified = |candidate: &Path, root: &Path| {
        existing_file(candidate)
            .ok()
            .flatten()
            .filter(|canonical| canonical.starts_with(root))
    };
    // Check the referenced path against every approved root before trying
    // same-name backups from a different root.
    let exact = roots
        .iter()
        .map(PathBuf::as_path)
        .chain(cloud.filter(|_| original_backup_name(name)))
        .filter(|root| spelled_below(root, &requested))
        .find_map(|root| verified(&requested, root));
    exact.or_else(|| {
        // A previous installation's path is never probed outside the roots.
        roots
            .iter()
            .find_map(|root| verified(&root.join(name), root))
    })
}

fn bom_encoding(bytes: &[u8]) -> Option<Encoding> {
    [
        (UTF8_BOM, Encoding::Utf8Bom),
        (UTF16_LE_BOM, Encoding::Utf16Le),
        (UTF16_BE_BOM, Encoding::Utf16Be),
    ]
    .into_iter()
    .find_map(|(bom, encoding)| bytes.starts_with(bom).then_some(encoding))
}

fn encoding_label(encoding: Encoding) -> std::borrow::Cow<'static, str> {
    match encoding {
        Encoding::Utf8 => "utf8",
        Encoding::Utf8Bom => "utf8-bom",
        Encoding::Utf16Le => "utf16le-bom",
        Encoding::Utf16Be => "utf16be-bom",
        Encoding::Utf16LeNoBom => "utf16le",
        Encoding::Utf16BeNoBom => "utf16be",
        Encoding::Windows1252 => "windows-1252",
        Encoding::Windows949 => "windows-949",
        Encoding::Ansi(id) => return format!("ansi-{id}").into(),
        Encoding::CodePage(id) => return format!("code-page-{id}").into(),
    }
    .into()
}

fn parse_encoding_label(label: &str) -> Option<Encoding> {
    if let Some(id) = label.strip_prefix("ansi-") {
        return id.parse().ok().filter(|&id| id != 0).map(Encoding::Ansi);
    }
    if let Some(id) = label.strip_prefix("code-page-") {
        return id.parse().ok().and_then(Encoding::from_code_page);
    }
    [
        Encoding::Utf8,
        Encoding::Utf8Bom,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
        Encoding::Utf16LeNoBom,
        Encoding::Utf16BeNoBom,
        Encoding::Windows1252,
        Encoding::Windows949,
    ]
    .into_iter()
    .find(|&encoding| encoding_label(encoding) == label)
}

fn read_recovery(
    path: &Path,
    encoding: Option<Encoding>,
    total: &mut u64,
) -> io::Result<(String, Encoding)> {
    let bytes = read_bounded(path, MAX_BYTES - *total)?;
    let (text, detected) = match bom_encoding(&bytes).or(encoding) {
        Some(encoding) => (document::decode(&bytes, encoding)?, encoding),
        None => document::decode_auto(bytes)?,
    };
    *total = total.saturating_add(text.len() as u64);
    if *total > MAX_BYTES {
        return Err(recovery_limit());
    }
    // Managed or fallback recovery text can use UTF-8 BOM as its transport,
    // independently of the document's next-save encoding in the session.
    Ok((text, encoding.unwrap_or(detected)))
}

fn raw_backup_path(directory: &Path, raw: &RawReference) -> io::Result<PathBuf> {
    let missing = || invalid_xml("raw recovery sidecar is missing");
    let root = existing_directory(&directory.join("backup"))?.ok_or_else(missing)?;
    let path = existing_file(&root.join(&raw.name))?.ok_or_else(missing)?;
    if path.parent() != Some(root.as_path()) {
        return Err(denied_path());
    }
    Ok(path)
}

fn read_raw_recovery(path: &Path, raw: &RawReference, total: &mut u64) -> io::Result<RawRecovery> {
    if raw.size > MAX_BYTES - *total {
        return Err(recovery_limit());
    }
    let file = open_backup(path)?;
    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut information) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if information.nNumberOfLinks != 1
        || information.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
    {
        return Err(denied_path());
    }
    let size = (u64::from(information.nFileSizeHigh) << 32) | u64::from(information.nFileSizeLow);
    if size != raw.size {
        return Err(invalid_xml(
            "raw recovery sidecar size does not match the session",
        ));
    }
    let bytes = read_bounded_file(path, file, raw.size)?;
    if bytes.len() as u64 != raw.size {
        return Err(invalid_xml(
            "raw recovery sidecar size does not match the session",
        ));
    }
    if let Some(expected) = &raw.sha256
        && sha256(&bytes)? != *expected
    {
        return Err(invalid_xml(
            "raw recovery sidecar SHA-256 does not match the session",
        ));
    }
    *total += raw.size;
    Ok(RawRecovery {
        mode: raw.mode,
        bytes,
    })
}

fn final_local_name(file: &fs::File) -> io::Result<PathBuf> {
    let mut name = vec![0u16; MAX_PATH_UNITS + 1];
    let length = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            name.as_mut_ptr(),
            name.len() as u32,
            0,
        )
    };
    if length == 0 {
        return Err(io::Error::last_os_error());
    }
    if length as usize >= name.len() {
        return Err(denied_path());
    }
    local_absolute(
        Path::new(&OsString::from_wide(&name[..length as usize])),
        None,
    )
}

#[derive(Hash, Eq, PartialEq)]
enum DocumentKey {
    File(PathBuf),
    Backup(PathBuf),
    Untitled(String),
}

struct DocumentPath {
    path: PathBuf,
    metadata: Option<Metadata>,
}

fn document_path(file: &LegacyFile, directory: &Path) -> Option<DocumentPath> {
    if file.renamed_untitled || file.anonymous_untitled {
        return None;
    }
    let name = Path::new(file.filename.as_deref()?);
    let mut path = local_absolute(name, Some(directory)).ok()?;
    let metadata = match placeholder_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if document_unavailable(&error) => None,
        Err(_) => return None,
    };
    if metadata.is_some() {
        path = local_absolute(&fs::canonicalize(path).ok()?, None).ok()?;
    } else if !name.is_absolute() && name.components().count() == 1 {
        // Unsaved tabs use localized labels such as "new 1" rather than paths.
        return None;
    }
    Some(DocumentPath { path, metadata })
}

fn entry_stamp(
    document: Option<&DocumentPath>,
    file: &LegacyFile,
    recovering: bool,
) -> Option<FileStamp> {
    let document = document?;
    let last_write = document.metadata.as_ref()?.last_write_time();
    if recovering && file.timestamp != Some(last_write) {
        // A mismatched or unknown timestamp means a later save should ask
        // before overwriting an existing original file with recovered text.
        return None;
    }
    if !recovering && file.encoding.is_none() {
        return None; // Let the ordinary opener detect the disk encoding.
    }
    FileStamp::read(&document.path)
        .ok()
        .flatten()
        .filter(|stamp| stamp.last_write() == last_write)
}

fn language_selection(name: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(name) = name.map(str::trim).filter(|name| !name.is_empty()) else {
        return (None, None);
    };
    if name.eq_ignore_ascii_case("Normal Text") {
        return (Some("normal".to_owned()), None);
    }
    if let Some((id, _)) = Editor::supported_languages()
        .find(|(id, label)| name.eq_ignore_ascii_case(id) || name.eq_ignore_ascii_case(label))
    {
        return (Some(id.to_owned()), None);
    }
    let user = name
        .strip_prefix("User Defined language file - ")
        .unwrap_or(name);
    (None, Some(user.to_owned()))
}

fn build_snapshot(source: LegacySession, directory: &Path) -> io::Result<Snapshot> {
    let roots = backup_roots(directory);
    let mut ids: HashMap<DocumentKey, (usize, Option<RawReference>, Option<PathBuf>)> =
        HashMap::new();
    let mut raw_sidecars = HashSet::new();
    let mut entries: Vec<Entry> = Vec::new();
    let mut positions = [Vec::new(), Vec::new()];
    let mut recovered_bytes = 0;
    for (pane, files) in Pane::ALL.into_iter().zip(source.files) {
        for file in files {
            let document = document_path(&file, directory);
            let untitled_name = file
                .filename
                .as_deref()
                .filter(|name| file.renamed_untitled && valid_untitled_name(name));
            let untitled_number = file
                .filename
                .as_deref()
                .filter(|_| document.is_none() && !file.renamed_untitled)
                .and_then(|name| {
                    crate::localization::locales().iter().find_map(|locale| {
                        name.strip_prefix(locale.untitled_prefix)?
                            .parse::<u32>()
                            .ok()
                            .filter(|&number| number > 0)
                    })
                });
            let backup = file.backup.as_deref().and_then(|value| {
                backup_path(
                    &roots,
                    source.cloud_backup_root.as_deref(),
                    directory,
                    value,
                )
            });
            let raw_path = file
                .raw
                .as_ref()
                .map(|raw| raw_backup_path(directory, raw))
                .transpose()?;
            let key = if let Some(document) = &document {
                DocumentKey::File(document.path.clone())
            } else if let Some(path) = raw_path.as_ref().or(backup.as_ref()) {
                DocumentKey::Backup(path.clone())
            } else if let Some(name) = untitled_name
                && file.backup.is_none()
            {
                DocumentKey::Untitled(name.to_owned())
            } else {
                positions[pane as usize].push(None);
                continue;
            };
            let (language, user_language) = language_selection(file.language.as_deref());
            let index = if let Some((index, existing_raw, existing_backup)) = ids.get_mut(&key) {
                let index = *index;
                if *existing_raw != file.raw {
                    return Err(invalid_xml(
                        "conflicting raw recovery references for one document",
                    ));
                }
                if let (Some(previous), Some(current)) = (existing_backup.as_ref(), backup.as_ref())
                    && previous != current
                {
                    return Err(invalid_xml(
                        "conflicting text recovery references for one document",
                    ));
                }
                let entry: &mut Entry = &mut entries[index];
                entry.encoding_provenance.reopen = entry
                    .encoding_provenance
                    .reopen
                    .or(file.encoding_provenance.reopen);
                entry.encoding_provenance.pending_conversion |=
                    file.encoding_provenance.pending_conversion;
                if entry.pane != pane && entry.other_view.is_none() {
                    entry.other_view = Some(file.view);
                }
                if entry.recovery.is_none()
                    && let Some(path) = backup.as_deref()
                {
                    let (text, encoding) =
                        read_recovery(path, file.encoding, &mut recovered_bytes)?;
                    entry.recovery = Some(text);
                    entry.encoding = encoding;
                    entry.stamp = entry_stamp(document.as_ref(), &file, true);
                    *existing_backup = backup;
                } else if entry.recovery.is_none()
                    && entry.raw_recovery.is_none()
                    && entry.stamp.is_none()
                    && let Some(encoding) = file.encoding
                {
                    entry.encoding = encoding;
                    entry.stamp = entry_stamp(document.as_ref(), &file, false);
                }
                if entry.language.is_none() && entry.user_language.is_none() {
                    entry.language = language;
                    entry.user_language = user_language;
                }
                entry.bookmarks.extend(file.bookmarks);
                entry.folded_lines[pane as usize].extend(file.folds);
                entry.pinned |= file.pinned;
                entry.tab_color = entry.tab_color.or(file.tab_color);
                entry.eol_mode = entry.eol_mode.or(file.eol_mode);
                entry.read_only |= file.read_only;
                entry.rtl |= file.rtl;
                index
            } else {
                if raw_path
                    .as_ref()
                    .is_some_and(|path| !raw_sidecars.insert(path.clone()))
                {
                    return Err(invalid_xml(
                        "one raw recovery sidecar refers to multiple documents",
                    ));
                }
                let raw_recovery = file
                    .raw
                    .as_ref()
                    .zip(raw_path.as_deref())
                    .map(|(raw, path)| read_raw_recovery(path, raw, &mut recovered_bytes))
                    .transpose()?;
                let (recovery, encoding) = if let Some(path) = backup.as_deref() {
                    let (text, encoding) =
                        read_recovery(path, file.encoding, &mut recovered_bytes)?;
                    (Some(text), encoding)
                } else {
                    (None, file.encoding.unwrap_or_default())
                };
                let index = entries.len();
                let stamp = entry_stamp(
                    document.as_ref(),
                    &file,
                    recovery.is_some() || raw_recovery.is_some(),
                );
                let mut folded_lines = [Vec::new(), Vec::new()];
                folded_lines[pane as usize] = file.folds;
                entries.push(Entry {
                    path: document
                        .map(|document| document.path.as_os_str().encode_wide().collect()),
                    untitled_name: untitled_name.map(str::to_owned),
                    untitled_number,
                    tab_color: file.tab_color,
                    eol_mode: file.eol_mode,
                    recovery,
                    raw_recovery,
                    encoding,
                    encoding_provenance: file.encoding_provenance,
                    view: file.view,
                    stamp,
                    language,
                    pane,
                    other_view: None,
                    user_language,
                    bookmarks: file.bookmarks,
                    folded_lines,
                    protected: None,
                    read_only: file.read_only,
                    rtl: file.rtl,
                    preview: false,
                    pinned: file.pinned,
                });
                ids.insert(key, (index, file.raw, backup));
                index
            };
            positions[pane as usize].push(Some(index));
        }
    }
    for entry in &mut entries {
        entry.bookmarks.sort_unstable();
        entry.bookmarks.dedup();
        for lines in &mut entry.folded_lines {
            lines.sort_unstable();
            lines.dedup();
        }
    }
    let order = merge_order(entries.len(), &positions);
    let mut new_index = vec![0; entries.len()];
    let mut slots: Vec<_> = entries.into_iter().map(Some).collect();
    let entries = order
        .into_iter()
        .enumerate()
        .map(|(index, old)| {
            new_index[old] = index;
            slots[old].take().expect("each index occurs once")
        })
        .collect();
    let selected = Pane::ALL.map(|pane| {
        let positions = &positions[pane as usize];
        positions
            .get(source.selected[pane as usize])
            .copied()
            .flatten()
            .or_else(|| positions.iter().flatten().copied().next())
            .map(|old| new_index[old])
    });
    let active_pane = if selected[source.active as usize].is_some() {
        source.active
    } else {
        source.active.other()
    };
    let mut snapshot = Snapshot::new(selected[active_pane as usize].unwrap_or(0), entries);
    snapshot.selected = selected;
    snapshot.tab_order = Pane::ALL.map(|pane| {
        let mut seen = std::collections::HashSet::new();
        positions[pane as usize]
            .iter()
            .flatten()
            .map(|&old| new_index[old])
            .filter(|&index| seen.insert(index))
            .collect()
    });
    snapshot.active_pane = selected[active_pane as usize].map(|_| active_pane);
    snapshot.split_ratio = source
        .split_ratio
        .map_or_else(crate::session::default_split_ratio, |ratio| {
            ratio.clamp(150, 850)
        });
    snapshot.split_direction = source.split_direction;
    for folder in source.folders {
        let Some(root) = local_absolute(Path::new(&folder.folder), Some(directory))
            .ok()
            .and_then(|path| existing_directory(&path).ok().flatten())
        else {
            continue;
        };
        let expanded = folder
            .expanded
            .iter()
            .filter_map(|value| {
                let path = local_absolute(Path::new(value), None).ok()?;
                let units: Vec<_> = path
                    .as_os_str()
                    .encode_wide()
                    .take(MAX_PATH_UNITS + 1)
                    .collect();
                (units.len() <= MAX_PATH_UNITS
                    && crate::workspace::relative_parts(&root, &path).is_some())
                .then_some(units)
            })
            .collect();
        snapshot
            .workspace_roots
            .push(root.as_os_str().encode_wide().collect());
        snapshot.workspace_expanded.push(expanded);
    }
    snapshot.workspace_visible = source.file_browser && !snapshot.workspace_roots.is_empty();
    Ok(snapshot)
}

fn merge_order(count: usize, views: &[Vec<Option<usize>>; 2]) -> Vec<usize> {
    // Use the relative order from both views where it fits a single tab list.
    // A contradictory ordering of the same clones falls back to primary order.
    let mut successors = vec![Vec::new(); count];
    let mut incoming = vec![0usize; count];
    for view in views {
        let mut seen = HashSet::new();
        let mut previous: Option<usize> = None;
        for index in view
            .iter()
            .flatten()
            .copied()
            .filter(|&index| seen.insert(index))
        {
            if let Some(previous) = previous
                && !successors[previous].contains(&index)
            {
                successors[previous].push(index);
                incoming[index] += 1;
            }
            previous = Some(index);
        }
    }
    let mut ready: BinaryHeap<_> = incoming
        .iter()
        .enumerate()
        .filter_map(|(index, &count)| (count == 0).then_some(Reverse(index)))
        .collect();
    let mut result = Vec::with_capacity(count);
    while let Some(Reverse(index)) = ready.pop() {
        result.push(index);
        for &next in &successors[index] {
            incoming[next] -= 1;
            if incoming[next] == 0 {
                ready.push(Reverse(next));
            }
        }
    }
    if result.len() == count {
        result
    } else {
        (0..count).collect()
    }
}

pub fn write(path: &Path, snapshot: &Snapshot) -> io::Result<()> {
    write_approved(path, snapshot, None)
}

pub(crate) fn write_approved(
    path: &Path,
    snapshot: &Snapshot,
    approval: Option<&document::SaveTarget>,
) -> io::Result<()> {
    write_export(path, snapshot, approval, false)
}

fn write_export(
    path: &Path,
    snapshot: &Snapshot,
    approval: Option<&document::SaveTarget>,
    managed: bool,
) -> io::Result<()> {
    write_export_with_dialect(path, snapshot, approval, managed, false)
}

pub(crate) fn write_legacy_approved(
    path: &Path,
    snapshot: &Snapshot,
    approval: Option<&document::SaveTarget>,
) -> io::Result<()> {
    write_export_with_dialect(path, snapshot, approval, false, true)
}

fn write_export_with_dialect(
    path: &Path,
    snapshot: &Snapshot,
    approval: Option<&document::SaveTarget>,
    managed: bool,
    legacy_utf16: bool,
) -> io::Result<()> {
    let requested = local_absolute(&std::path::absolute(path)?, None)?;
    let filename = requested.file_name().ok_or_else(denied_path)?;
    let directory =
        existing_directory(requested.parent().ok_or_else(denied_path)?)?.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "The session destination folder was not found.",
            )
        })?;
    let destination = directory.join(filename);
    if local_metadata(&destination)?.is_some_and(|metadata| !metadata.is_file()) {
        return Err(denied_path());
    }
    let target_lock = approval
        .map(|target| target.lock(&destination))
        .transpose()?;
    let record_count = snapshot
        .tabs
        .iter()
        .map(|entry| 1 + usize::from(entry.other_view.is_some()))
        .sum::<usize>();
    if record_count > MAX_FILE_RECORDS {
        return Err(invalid_xml("more than 10,000 file records"));
    }
    let mut backup_bytes = 0u64;
    let mut copies = ExportCopies::default();
    let mut records = Vec::with_capacity(snapshot.tabs.len());
    for (index, entry) in snapshot.tabs.iter().enumerate() {
        let untitled_name = entry
            .untitled_name
            .as_deref()
            .filter(|name| entry.path.is_none() && valid_untitled_name(name));
        let filename = if let Some(path) = &entry.path {
            let path = String::from_utf16(path).map_err(invalid_xml)?;
            local_absolute(Path::new(&path), None)
                .ok()
                .and_then(|path| path.to_str().map(str::to_owned))
                .unwrap_or(path)
        } else if let Some(name) = untitled_name {
            name.to_owned()
        } else {
            format!(
                "new {}",
                entry
                    .untitled_number
                    .map_or(index + 1, |number| number as usize)
            )
        };
        let mut backup_encoding=entry.encoding;
        let (backup, raw) = if let Some(raw) = &entry.raw_recovery {
            if entry.recovery.is_some() {
                return Err(invalid_xml("raw recovery conflicts with a text backup"));
            }
            let size = raw.bytes.len() as u64;
            count_backup_bytes(&mut backup_bytes, size)?;
            let sha256 = sha256(&raw.bytes)?;
            let name = copies.write(&directory, index, &raw.bytes, true)?;
            (
                String::new(),
                Some(RawReference {
                    name,
                    mode: raw.mode,
                    size,
                    sha256: Some(sha256),
                }),
            )
        } else {
            let recovery = entry.recovery.as_deref().or_else(|| {
                (!managed && entry.path.is_none() && untitled_name.is_none()).then_some("")
            });
            let backup = if let Some(text) = recovery {
                backup_encoding=if managed {Encoding::Utf8Bom}else{entry.encoding};
                let bytes=match document::encoded_bytes(text,backup_encoding) {
                    Ok(bytes)=>bytes,
                    Err(error) if error.kind()==io::ErrorKind::InvalidInput=>{
                        // A draft can contain characters outside its next-save
                        // code page. Preserve those edits without lossy fallback.
                        backup_encoding=Encoding::Utf8Bom;
                        document::encoded_bytes(text,backup_encoding)?
                    }
                    Err(error)=>return Err(error),
                };
                count_backup_bytes(&mut backup_bytes,bytes.len() as u64)?;
                copies.write(&directory,index,&bytes,false)?
            } else {
                String::new()
            };
            (backup, None)
        };
        records.push(ExportFile {
            first_backup_only: !managed && entry.other_view.is_some() && entry.recovery.is_some()
                && entry.path.is_some() && existing_local_file(Path::new(&filename)).is_some(),
            filename,
            backup,
            raw,
            renamed_untitled: untitled_name.is_some(),
            backup_encoding,
        });
    }
    drop(target_lock);
    document::save_with_writer(&destination, approval, |file| {
        write_xml(
            snapshot,
            &records,
            managed,
            legacy_utf16,
            RecoveryWriter::new(file, MAX_BYTES, recovery_limit),
        )
    })?;
    copies.committed = true;
    Ok(())
}

struct ExportFile {
    filename: String,
    backup: String,
    raw: Option<RawReference>,
    renamed_untitled: bool,
    backup_encoding: Encoding,
    first_backup_only: bool,
}

fn count_backup_bytes(total: &mut u64, size: u64) -> io::Result<()> {
    *total = total.saturating_add(size);
    if *total > MAX_BYTES {
        return Err(recovery_limit());
    }
    Ok(())
}

#[derive(Default)]
struct ExportCopies {
    root: Option<PathBuf>,
    files: Vec<PathBuf>,
    committed: bool,
}

impl ExportCopies {
    fn write(
        &mut self,
        directory: &Path,
        index: usize,
        bytes: &[u8],
        raw: bool,
    ) -> io::Result<String> {
        if self.root.is_none() {
            let root = directory.join("backup");
            if local_metadata(&root)?.is_none() {
                match fs::create_dir(&root) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(error),
                }
            }
            self.root = Some(existing_directory(&root)?.ok_or_else(denied_path)?);
        }
        let root = self.root.as_ref().expect("verified backup directory");
        static NEXT_COPY: AtomicU64 = AtomicU64::new(0);
        let pid = std::process::id();
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        for _ in 0..128 {
            let next = NEXT_COPY.fetch_add(1, Ordering::Relaxed);
            let extension = if raw { "raw" } else { "bak" };
            let name = format!("notex-session-{pid}-{time}-{next}-{index}.{extension}");
            let path = root.join(&name);
            let mut file = match OpenOptions::new()
                .write(true)
                .create_new(true)
                .share_mode(0)
                .open(&path)
            {
                Ok(file) => file,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            };
            self.files.push(path.clone());
            // The caller supplies the complete transport encoding and BOM.
            file.write_all(bytes)?;
            file.sync_all()?;
            if raw {
                return Ok(name);
            }
            return path
                .into_os_string()
                .into_string()
                .map_err(|_| invalid_xml("backup path is not Unicode"));
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Could not allocate a session backup filename.",
        ))
    }
}

impl Drop for ExportCopies {
    fn drop(&mut self) {
        if !self.committed {
            for path in &self.files {
                let _ = fs::remove_file(path);
            }
        }
    }
}

fn legacy_attribute<'a>(key: &'a str, value: &'a str, legacy_utf16: bool) -> Attribute<'a> {
    let mut attribute = Attribute::from((key, value));
    if !attribute.value.is_ascii() {
        // Default to scalar references for the current UTF-8 host. The explicit
        // old-host export uses UTF-16 pairs; our private mirror never opts in.
        let mut escaped = String::with_capacity(attribute.value.len());
        for character in attribute.value.chars() {
            if character.is_ascii() {
                escaped.push(character);
            } else if legacy_utf16 {
                for unit in character.encode_utf16(&mut [0; 2]) {
                    write!(escaped, "&#x{unit:X};").expect("String writes are infallible");
                }
            } else {
                write!(escaped, "&#x{:X};", u32::from(character))
                    .expect("String writes are infallible");
            }
        }
        attribute.value = Cow::Owned(escaped);
    }
    attribute
}

fn write_xml(
    snapshot: &Snapshot,
    records: &[ExportFile],
    managed: bool,
    legacy_utf16: bool,
    output: impl Write,
) -> io::Result<()> {
    let mut writer = Writer::new_with_indent(output, b' ', 4);
    writer.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;
    let mut root = BytesStart::new("NotepadPlus");
    if managed {
        root.push_attribute(("notexRecoveryMirror", "1"));
    }
    writer.write_event(Event::Start(root))?;
    let active_pane = snapshot
        .active_pane
        .or_else(|| snapshot.tabs.get(snapshot.active).map(|entry| entry.pane))
        .unwrap_or_default();
    let mut session = BytesStart::new("Session");
    session.push_attribute(("notexSplitRatio", snapshot.split_ratio.to_string().as_str()));
    session.push_attribute(("notexSplitDirection", snapshot.split_direction.id()));
    session.push_attribute((
        "activeView",
        if active_pane == Pane::Primary {
            "0"
        } else {
            "1"
        },
    ));
    writer.write_event(Event::Start(session))?;
    for (pane, tag) in [(Pane::Primary, "mainView"), (Pane::Secondary, "subView")] {
        let mut files: Vec<_> = snapshot
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| {
                if managed
                    && entry.path.is_none()
                    && entry.recovery.is_none()
                    && entry.raw_recovery.is_none()
                {
                    return None;
                }
                let view = if entry.pane == pane {
                    Some(entry.view)
                } else {
                    entry.other_view
                }?;
                Some((index, entry, view))
            })
            .collect();
        let mut rank = vec![usize::MAX; snapshot.tabs.len()];
        for (position, &index) in snapshot.tab_order[pane as usize].iter().enumerate() {
            if let Some(rank) = rank.get_mut(index) {
                *rank = (*rank).min(position);
            }
        }
        files.sort_by_key(|(index, _, _)| rank[*index]);
        let selected = snapshot.selected[pane as usize]
            .or_else(|| (active_pane == pane).then_some(snapshot.active));
        let active_index = files
            .iter()
            .position(|(index, _, _)| Some(*index) == selected)
            .unwrap_or(0)
            .to_string();
        let mut view = BytesStart::new(tag);
        view.push_attribute(("activeIndex", active_index.as_str()));
        writer.write_event(Event::Start(view))?;
        for (index, entry, view) in files {
            write_file_entry(&mut writer, entry, pane, view, &records[index], legacy_utf16)?;
        }
        writer.write_event(Event::End(BytesEnd::new(tag)))?;
    }
    if snapshot.workspace_visible || !snapshot.workspace_roots.is_empty() {
        writer.write_event(Event::Start(BytesStart::new("FileBrowser")))?;
        let mut remaining = MAX_WORKSPACE_EXPANSIONS;
        for (index, path) in snapshot.workspace_roots.iter().enumerate() {
            let folder = String::from_utf16(path).map_err(invalid_xml)?;
            let mut root = BytesStart::new("root");
            root.push_attribute(legacy_attribute("foldername", &folder, legacy_utf16));
            let expanded = snapshot
                .workspace_expanded
                .get(index)
                .map_or(&[][..], Vec::as_slice);
            let count = expanded.len().min(remaining);
            remaining -= count;
            if count == 0 {
                writer.write_event(Event::Empty(root))?;
                continue;
            }
            writer.write_event(Event::Start(root))?;
            for path in &expanded[..count] {
                if let Ok(path) = String::from_utf16(path)
                    && crate::workspace::relative_parts(Path::new(&folder), Path::new(&path))
                        .is_some()
                {
                    let mut expanded = BytesStart::new("expanded");
                    expanded.push_attribute(legacy_attribute("path", &path, legacy_utf16));
                    writer.write_event(Event::Empty(expanded))?;
                }
            }
            writer.write_event(Event::End(BytesEnd::new("root")))?;
        }
        writer.write_event(Event::End(BytesEnd::new("FileBrowser")))?;
    }
    writer.write_event(Event::End(BytesEnd::new("Session")))?;
    writer.write_event(Event::End(BytesEnd::new("NotepadPlus")))?;
    Ok(())
}

fn write_file_entry(
    writer: &mut Writer<impl Write>,
    entry: &Entry,
    pane: Pane,
    view: ViewState,
    file: &ExportFile,
    legacy_utf16: bool,
) -> io::Result<()> {
    let mut node = BytesStart::new("File");
    let language = entry
        .user_language
        .as_deref()
        .or_else(|| {
            let id = entry.language.as_deref()?;
            if id == "normal" {
                Some("Normal Text")
            } else {
                Editor::supported_languages()
                    .find_map(|(candidate, label)| (candidate == id).then_some(label))
                    .or(Some(id))
            }
        })
        .unwrap_or_default();
    let codepage = file.backup_encoding
        .code_page().or((file.backup_encoding==Encoding::Utf8).then_some(65001))
        .map_or_else(|| "-1".to_owned(), |id| id.to_string());
    let stamp = entry.stamp.map_or(0, FileStamp::last_write);
    // Older hosts reopen independent dirty buffers if both views name a backup.
    // Let their second view clone the first. Keep our full reference as well,
    // so a source removed after export cannot lose a recovered view.
    let clone_backup=file.first_backup_only && pane==Pane::Secondary;
    for (key, value) in [
        ("filename", file.filename.as_str()),
        ("backupFilePath", if clone_backup {""} else {file.backup.as_str()}),
        ("lang", language),
        ("encoding", codepage.as_str()),
        ("userReadOnly", if entry.read_only { "yes" } else { "no" }),
        ("RTL", if entry.rtl { "yes" } else { "no" }),
        ("tabPinned", if entry.pinned { "yes" } else { "no" }),
    ] {
        node.push_attribute(legacy_attribute(key, value, legacy_utf16));
    }
    if clone_backup {node.push_attribute(legacy_attribute("notexCloneBackup",&file.backup,legacy_utf16));}
    if entry.stamp.is_some()
        || entry.recovery.is_some()
        || file.raw.is_some()
        || entry.encoding != Encoding::Utf8
        || entry.encoding_provenance.pending_conversion
    {
        let label = encoding_label(entry.encoding);
        node.push_attribute(("notexEncoding", label.as_ref()));
    }
    if let Some(reopen) = entry.encoding_provenance.reopen {
        let label = encoding_label(reopen);
        node.push_attribute(("notexReopenEncoding", label.as_ref()));
    }
    if entry.encoding_provenance.pending_conversion {
        node.push_attribute(("notexPendingEncodingConversion", "yes"));
    }
    if let Some(raw) = &file.raw {
        node.push_attribute(("notexRawBackup", raw.name.as_str()));
        node.push_attribute(("notexRawMode", (raw.mode as u8).to_string().as_str()));
        node.push_attribute(("notexRawSize", raw.size.to_string().as_str()));
        if let Some(digest) = &raw.sha256 {
            node.push_attribute(("notexRawSha256", digest.as_str()));
        }
    }
    if let Some(color) = entry
        .tab_color
        .filter(|&color| color < crate::tab_colors::COUNT)
    {
        node.push_attribute(("tabColourId", color.to_string().as_str()));
    }
    if let Some(mode) = entry.eol_mode.filter(|&mode| mode <= 2) {
        node.push_attribute(("notexEol", mode.to_string().as_str()));
    }
    if file.renamed_untitled {
        node.push_attribute(("untitleTabRenamed", "yes"));
    } else if entry.path.is_none() {
        node.push_attribute(("notexUntitled", "yes"));
    }
    if view.first_document_line.is_some() {
        node.push_attribute(("notexViewportDocumentLine", "yes"));
    }
    if let Some(width) = view.scroll_width {
        node.push_attribute(("scrollWidth", width.to_string().as_str()));
    }
    for (key, value) in [
        ("startPos", view.anchor as u64),
        ("endPos", view.caret as u64),
        ("selMode", u64::from(view.selection_mode)),
        (
            "firstVisibleLine",
            view.first_document_line.unwrap_or(view.first_line) as u64,
        ),
        ("xOffset", view.x_offset as u64),
        ("offset", view.wrap_offset as u64),
        ("wrapCount", view.wrap_count as u64),
        (
            "originalFileLastModifTimestamp",
            stamp & u64::from(u32::MAX),
        ),
        ("originalFileLastModifTimestampHigh", stamp >> 32),
    ] {
        node.push_attribute((key, value.to_string().as_str()));
    }
    let folds = &entry.folded_lines[pane as usize];
    if entry.bookmarks.is_empty() && folds.is_empty() {
        return writer.write_event(Event::Empty(node));
    }
    writer.write_event(Event::Start(node))?;
    for (tag, lines) in [("Mark", &entry.bookmarks), ("Fold", folds)] {
        for &line in lines {
            let mut child = BytesStart::new(tag);
            child.push_attribute(("line", line.to_string().as_str()));
            writer.write_event(Event::Empty(child))?;
        }
    }
    writer.write_event(Event::End(BytesEnd::new("File")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_missing_local_clone_metadata_and_skips_unsafe_paths() -> io::Result<()> {
        let directory = std::path::absolute(std::env::temp_dir())?;
        let name = format!(r"notex-absent-{}\sample.txt", std::process::id());
        let snapshot = build_snapshot(
            parse(&format!(
                r#"<NotepadPlus><Session activeView="1">
                    <mainView activeIndex="0">
                        <File filename="{name}" startPos="3" endPos="7" encoding="949"
                            tabPinned="yes" tabColourId="2">
                            <Mark line="4"/><Fold line="2"/>
                        </File>
                        <File filename="\\server\share\sample.txt"/>
                        <File filename="missing.txt:stream"/>
                        <File filename="new 1"/>
                    </mainView>
                    <subView activeIndex="0">
                        <File filename="{name}" startPos="8" endPos="13">
                            <Mark line="9"/><Fold line="5"/>
                        </File>
                    </subView>
                </Session></NotepadPlus>"#,
            ))?,
            &directory,
        )?;
        assert_eq!(snapshot.tabs.len(), 1);
        assert_eq!(snapshot.selected, [Some(0), Some(0)]);
        assert!(snapshot.active_pane == Some(Pane::Secondary));
        let entry = &snapshot.tabs[0];
        let expected: Vec<_> = directory.join(name).as_os_str().encode_wide().collect();
        assert_eq!(entry.path.as_deref(), Some(expected.as_slice()));
        assert_eq!(entry.recovery, None);
        assert_eq!(entry.encoding, Encoding::Windows949);
        assert_eq!(entry.view.caret, 7);
        assert_eq!(entry.other_view.map(|view| view.caret), Some(13));
        assert_eq!(entry.bookmarks, vec![4, 9]);
        assert_eq!(entry.folded_lines, [vec![2], vec![5]]);
        assert_eq!(entry.tab_color, Some(2));
        assert!(entry.pinned);
        Ok(())
    }

    struct RawFixture(PathBuf);

    impl RawFixture {
        fn create() -> io::Result<Self> {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let directory = std::env::temp_dir();
            loop {
                let root = directory.join(format!(
                    "notex-raw-session-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed),
                ));
                match fs::create_dir(&root) {
                    Ok(()) => return Ok(Self(root)),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(error) => return Err(error),
                }
            }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for RawFixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.path("legacy-recovery"));
            let _ = fs::remove_file(self.path("cloud/choice"));
            let _ = fs::remove_dir(self.path("cloud"));
            let backup = self.path("backup");
            if let Ok(files) = fs::read_dir(&backup) {
                for file in files.flatten() {
                    let _ = fs::remove_file(file.path());
                }
            }
            let _ = fs::remove_dir(backup);
            for name in ["session.xml", "session.json", "source.bin", "source.xml"] {
                let _ = fs::remove_file(self.path(name));
            }
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn automatic_mirror_keeps_two_generations_and_retires_discarded_edits() -> io::Result<()> {
        let fixture = RawFixture::create()?;
        let original = fixture.path("session.xml");
        let source = fixture.path("source.bin");
        fs::write(&original, b"imported original")?;
        fs::write(&source, b"saved")?;
        let entry = raw_entry(Some(&source), None);
        let mut snapshot = Snapshot::new(0, vec![entry]);
        snapshot.tabs[0].raw_recovery = None;
        write_recovery_mirror(&fixture.0, &snapshot)?;
        assert!(!fixture.path("legacy-recovery").exists());

        let current = fixture.path("legacy-recovery/session.xml");
        let previous = fixture.path("legacy-recovery/session.xml.inCaseOfCorruption.bak");
        let backups = fixture.path("legacy-recovery/backup");
        for draft in ["first draft", "한글 second draft", "third draft"] {
            snapshot.tabs[0].recovery = Some(draft.to_owned());
            write_recovery_mirror(&fixture.0, &snapshot)?;
            let restored = read(&current)?;
            assert_eq!(restored.tabs[0].recovery.as_deref(), Some(draft));
            assert!(restored.tabs[0].other_view.is_some());
        }
        assert_eq!(
            read(&previous)?.tabs[0].recovery.as_deref(),
            Some("한글 second draft")
        );
        assert_eq!(fs::read_dir(&backups)?.count(), 2);
        let unrelated = backups.join("user-owned.txt");
        fs::write(&unrelated, b"keep")?;

        snapshot.tabs[0].recovery = None;
        write_recovery_mirror(&fixture.0, &snapshot)?;
        assert!(read(&current)?.tabs[0].recovery.is_none());
        assert!(read(&previous)?.tabs[0].recovery.is_none());
        assert_eq!(fs::read_dir(&backups)?.count(), 1);
        assert_eq!(fs::read(&unrelated)?, b"keep");
        assert_eq!(fs::read(&original)?, b"imported original");
        assert_eq!(fs::read(&source)?, b"saved");
        Ok(())
    }

    #[test]
    fn automatic_mirror_refuses_unowned_directories_and_manifests() -> io::Result<()> {
        let fixture = RawFixture::create()?;
        let directory = fixture.path("legacy-recovery");
        fs::create_dir(&directory)?;
        let path = directory.join("session.xml");
        let xml = b"<NotepadPlus><Session><mainView/></Session></NotepadPlus>";
        fs::write(&path, xml)?;
        let snapshot = Snapshot::new(0, vec![raw_entry(None, None)]);
        assert!(write_recovery_mirror(&fixture.0, &snapshot).is_err());
        assert_eq!(fs::read(&path)?, xml);
        assert_eq!(fs::read_dir(&directory)?.count(), 1);
        Ok(())
    }

    #[test]
    fn legacy_text_recovery_rejects_the_wrong_file_handle() -> io::Result<()> {
        let fixture = RawFixture::create()?;
        let source = fixture.path("source.xml");
        let other = fixture.path("source.bin");
        fs::write(&source, b"text")?;
        fs::write(&other, b"copy")?;
        let path = existing_file(&source)?.expect("ordinary fixture file");
        assert_eq!(read_bounded(&path, 4)?, b"text");
        assert_eq!(
            read_bounded_file(&path, open_backup(&other)?, 4)
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
        Ok(())
    }

    #[test]
    fn legacy_clones_require_consistent_text_recovery() -> io::Result<()> {
        let fixture = RawFixture::create()?;
        fs::write(fixture.path("source.bin"), b"saved")?;
        let root = fixture.path("backup");
        fs::create_dir(&root)?;
        fs::write(root.join("first.bak"), b"draft")?;
        fs::write(root.join("second.bak"), b"other")?;
        let xml = |first: &str, second: &str| {
            format!(
                r#"<NotepadPlus><Session><mainView><File filename="source.bin" {first}/></mainView><subView><File filename="source.bin" {second}/></subView></Session></NotepadPlus>"#
            )
        };
        let first = r#"backupFilePath="backup\first.bak" "#;
        let second = r#"backupFilePath="backup\second.bak" "#;
        for (main, sub) in [(first, first), ("", first), (first, "")] {
            let snapshot = build_snapshot(parse(&xml(main, sub))?, &fixture.0)?;
            assert_eq!(snapshot.tabs.len(), 1);
            assert_eq!(snapshot.tabs[0].recovery.as_deref(), Some("draft"));
            assert!(snapshot.tabs[0].other_view.is_some());
        }
        let result = build_snapshot(parse(&xml(first, second))?, &fixture.0);
        let error = result
            .err()
            .expect("conflicting drafts cannot be selected silently");
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("conflicting text recovery"));
        Ok(())
    }

    #[test]
    fn named_sessions_preserve_xml_write_exclusion_and_json_provider_fallback() -> io::Result<()> {
        let fixture = RawFixture::create()?;
        let xml = fixture.path("session.xml");
        let json = fixture.path("session.json");
        let snapshot = Snapshot::new(0, Vec::new());
        snapshot.write_named(&xml, false, None)?;
        snapshot.write_named(&json, false, None)?;
        let _xml_writer = OpenOptions::new().write(true).open(&xml)?;
        let _json_writer = OpenOptions::new().write(true).open(&json)?;
        assert_eq!(
            Snapshot::read_named(&xml)
                .err()
                .and_then(|error| error.raw_os_error()),
            Some(ERROR_SHARING_VIOLATION as i32),
        );
        assert!(Snapshot::read_named(&json)?.tabs.is_empty());
        Ok(())
    }

    #[test]
    fn sniffed_xml_source_refuses_a_replacement_path() -> io::Result<()> {
        use std::io::BufRead;

        let fixture = RawFixture::create()?;
        let original = fixture.path("source.xml");
        let snapshot = Snapshot::new(0, Vec::new());
        snapshot.write_named(&original, false, None)?;
        let original = existing_file(&original)?.expect("fixture is local");
        let file = fs::File::open(&original)?;
        let stamp = FileStamp::from_metadata(&file.metadata()?);
        let mut source = BufReader::new(file);
        assert!(source.fill_buf()?.starts_with(b"<?xml"));
        fs::rename(&original, fixture.path("source.bin"))?;
        snapshot.write_named(&original, false, None)?;
        assert!(read_open_source(original, source, stamp, false).is_err());
        Ok(())
    }

    fn raw_entry(path: Option<&Path>, stamp: Option<FileStamp>) -> Entry {
        Entry {
            path: path.map(|path| path.as_os_str().encode_wide().collect()),
            untitled_name: None,
            untitled_number: None,
            tab_color: None,
            eol_mode: Some(2),
            recovery: None,
            raw_recovery: Some(RawRecovery {
                mode: PluginEncoding::Utf16Le,
                bytes: b"\xff\xfe\0\xff\0\xd8".to_vec(),
            }),
            encoding: Encoding::Utf16Le,
            encoding_provenance: Default::default(),
            view: ViewState::default(),
            stamp,
            language: None,
            pane: Pane::Primary,
            other_view: Some(ViewState {
                caret: 3,
                ..ViewState::default()
            }),
            user_language: None,
            pinned: false,
            read_only: false,
            rtl: false,
            preview: false,
            bookmarks: Vec::new(),
            folded_lines: Default::default(),
            protected: None,
        }
    }

    #[test]
    fn named_text_backups_keep_encoding_and_lossless_unrepresentable_drafts() -> io::Result<()> {
        let fixture=RawFixture::create()?;
        let original=fixture.path("source.txt");fs::write(&original,b"saved")?;
        for encoding in [Encoding::Utf8,Encoding::Utf8Bom,Encoding::Utf16Be,Encoding::Windows949] {
            let mut entry=raw_entry(Some(&original),FileStamp::read(&original)?);
            entry.raw_recovery=None;entry.encoding=encoding;entry.recovery=Some("한글\0edited".into());
            let xml=fixture.path("export.xml");write(&xml,&Snapshot::new(0,vec![entry]))?;
            let source=parse(&fs::read_to_string(&xml)?)?;
            let backup=PathBuf::from(source.files[0][0].backup.as_ref().unwrap());
            assert!(source.files[1][0].backup.is_some());
            assert!(fs::read_to_string(&xml)?.contains("notexCloneBackup="));
            assert_eq!(fs::read(backup)?,document::encoded_bytes("한글\0edited",encoding)?);
            let restored=read(&xml)?;assert_eq!(restored.tabs[0].encoding,encoding);
            assert_eq!(restored.tabs[0].recovery.as_deref(),Some("한글\0edited"));
        }
        let mut entry=raw_entry(Some(&original),FileStamp::read(&original)?);
        entry.raw_recovery=None;entry.encoding=Encoding::Windows949;entry.recovery=Some("🙂 draft".into());
        let xml=fixture.path("fallback.xml");write(&xml,&Snapshot::new(0,vec![entry]))?;
        let source=parse(&fs::read_to_string(&xml)?)?;
        let backup=PathBuf::from(source.files[0][0].backup.as_ref().unwrap());
        assert_eq!(fs::read(backup)?,document::encoded_bytes("🙂 draft",Encoding::Utf8Bom)?);
        let restored=read(&xml)?;assert_eq!(restored.tabs[0].encoding,Encoding::Windows949);
        assert_eq!(restored.tabs[0].recovery.as_deref(),Some("🙂 draft"));
        assert_eq!(fs::read(&original)?,b"saved");
        fs::remove_file(original)?;
        let restored=read(&xml)?;
        assert_eq!(restored.tabs[0].recovery.as_deref(),Some("🙂 draft"));
        assert!(restored.tabs[0].other_view.is_some());Ok(())
    }

    #[test]
    fn marked_mirror_recovers_corrupt_json_and_previous_checkpoint_without_rewriting_sources() -> io::Result<()> {
        let fixture=RawFixture::create()?;
        let mut entry=raw_entry(None,None);entry.raw_recovery=None;
        entry.recovery=Some("한글\0recovered".into());entry.encoding=Encoding::Windows949;
        let snapshot=Snapshot::new(0,vec![entry]);
        write_recovery_mirror(&fixture.0,&snapshot)?;
        write_recovery_mirror(&fixture.0,&snapshot)?;
        let json=fixture.path("session.json");
        Snapshot::new(0,Vec::new()).write_named(&json,false,None)?;
        let lock=OpenOptions::new().read(true).write(true).create_new(true).open(fixture.path("session.lock"))?;
        let session=crate::session::Session::for_test(json.clone(),lock);
        assert!(session.read()?.unwrap().tabs.is_empty());
        {let _locked=OpenOptions::new().read(true).share_mode(0).open(&json)?;assert!(session.read().is_err());}
        let mut future=serde_json::to_value(Snapshot::new(0,Vec::new()))?;
        future["version"]=serde_json::json!(99);
        let future=serde_json::to_vec(&future)?;fs::write(&json,&future)?;
        assert_eq!(session.read().err().unwrap().kind(),io::ErrorKind::Unsupported);
        assert_eq!(fs::read(&json)?,future);
        fs::write(&json,b"{corrupt")?;
        let mirror=fixture.path("legacy-recovery/session.xml");
        fs::write(&mirror,b"<corrupt")?;
        let recovered=session.read()?.expect("marked previous checkpoint");
        assert_eq!(recovered.tabs[0].recovery.as_deref(),Some("한글\0recovered"));
        assert_eq!(recovered.tabs[0].encoding,Encoding::Windows949);
        assert!(recovered.tabs[0].other_view.is_some());
        assert_eq!(fs::read(&json)?,b"{corrupt");assert_eq!(fs::read(&mirror)?,b"<corrupt");
        fs::remove_file(&json)?;assert_eq!(session.read()?.unwrap().tabs.len(),1);
        fs::write(fixture.path("legacy-recovery/notex-recovery.marker"),b"foreign owner")?;
        assert!(session.read().is_err());
        drop(session);fs::remove_file(fixture.path("session.lock"))?;
        Ok(())
    }

    fn test_xml(attributes: &str) -> String {
        format!(
            r#"<NotepadPlus><Session><mainView><File filename="source.bin" {attributes}/></mainView></Session></NotepadPlus>"#
        )
    }

    #[test]
    fn explicit_legacy_export_preserves_emoji_clones_drafts_and_write_guards() -> io::Result<()> {
        let fixture = RawFixture::create()?;
        let source = fixture.path("한글 🦀 & source.txt");
        fs::write(&source, b"saved")?;
        // A restored tab names its file without 8.3 names, which TEMP may contain.
        let source = existing_local_file(&source).unwrap();
        let mut entry = raw_entry(Some(&source), FileStamp::read(&source)?);
        entry.raw_recovery = None;
        entry.encoding = Encoding::Utf8;
        entry.recovery = Some("draft 한글 🦀\0".into());
        entry.other_view = Some(ViewState::default());
        entry.bookmarks = vec![0];
        let snapshot = Snapshot::new(0, vec![entry]);
        let modern = fixture.path("modern.xml");
        let legacy = fixture.path("legacy.xml");
        write(&modern, &snapshot)?;
        write_legacy_approved(&legacy, &snapshot, None)?;
        assert!(fs::read_to_string(&modern)?.contains("&#x1F980;"));
        assert!(fs::read_to_string(&legacy)?.contains("&#xD83E;&#xDD80;"));
        for path in [&modern, &legacy] {
            let restored = Snapshot::read_named(path)?;
            assert_eq!(restored.tabs.len(), 1);
            assert_eq!(restored.tabs[0].path, snapshot.tabs[0].path);
            assert_eq!(restored.tabs[0].recovery, snapshot.tabs[0].recovery);
            assert!(restored.tabs[0].other_view.is_some());
            assert_eq!(restored.tabs[0].bookmarks, vec![0]);
        }
        let bytes = fs::read(&legacy)?;
        let approval = document::SaveTarget::capture(&legacy)?;
        let _lock = OpenOptions::new().write(true).share_mode(0).open(&legacy)?;
        assert!(write_legacy_approved(&legacy, &snapshot, Some(&approval)).is_err());
        drop(_lock);
        assert_eq!(fs::read(&legacy)?, bytes);
        assert_eq!(fs::read(&source)?, b"saved");
        Ok(())
    }

    #[test]
    fn legacy_attribute_escapes_unicode_scalars_without_double_escaping() -> io::Result<()> {
        let filename = "a&한😀.txt";
        let mut node = BytesStart::new("File");
        node.push_attribute(legacy_attribute("filename", filename, false));
        assert!(node.contains("a&amp;&#xD55C;&#x1F600;.txt"));
        assert_eq!(raw_attribute(&node, "filename")?.as_deref(), Some(filename));
        let mut legacy = BytesStart::new("File");
        legacy.push_attribute(legacy_attribute("filename", filename, true));
        assert!(legacy.contains("a&amp;&#xD55C;&#xD83D;&#xDE00;.txt"));
        assert_eq!(raw_attribute(&legacy, "filename")?.as_deref(), Some(filename));
        Ok(())
    }

    #[test]
    fn original_surrogate_pairs_decode_only_when_adjacent_and_valid() -> io::Result<()> {
        let load = |filename| {
            parse(&format!(
                r#"<NotepadPlus><Session><mainView><File filename="{filename}"/></mainView></Session></NotepadPlus>"#
            ))
        };
        let snapshot = load("A&amp;B-&#xD83D;&#xDE00;-&#xD800;&#xDC00;.txt")?;
        assert_eq!(
            snapshot.files[0][0].filename.as_deref(),
            Some("A&B-😀-𐀀.txt")
        );
        for invalid in [
            "&#xD83D;",
            "&#xDE00;",
            "&#xDE00;&#xD83D;",
            "&#xD83D; &#xDE00;",
            "&#xD83D;&#xDE00;&#xDE00;",
            "&#xD83D;&#xDE00;&unknown;",
        ] {
            assert!(load(invalid).is_err(), "{invalid}");
        }
        let escaped = load("&amp;#xD83D;&amp;#xDE00;")?;
        assert_eq!(
            escaped.files[0][0].filename.as_deref(),
            Some("&#xD83D;&#xDE00;")
        );
        Ok(())
    }

    #[test]
    fn legacy_signed_and_unsigned_filetime_words_preserve_bits() -> io::Result<()> {
        let signed = parse(&test_xml(
            r#"originalFileLastModifTimestamp="-1892551587" originalFileLastModifTimestampHigh="31289586""#,
        ))?;
        let unsigned = parse(&test_xml(
            r#"originalFileLastModifTimestamp="2402415709" originalFileLastModifTimestampHigh="31289586""#,
        ))?;
        let expected = (31_289_586u64 << 32) | 2_402_415_709;
        assert_eq!(signed.files[0][0].timestamp, Some(expected));
        assert_eq!(unsigned.files[0][0].timestamp, Some(expected));
        Ok(())
    }

    #[test]
    fn xml_and_json_preserve_reopen_source_and_pending_output_separately() -> io::Result<()> {
        let fixture = RawFixture::create()?;
        let source = fixture.path("source.xml");
        fs::write(&source, b"\xcf")?;
        let mut entry = raw_entry(Some(&source), FileStamp::read(&source)?);
        entry.raw_recovery = None;
        entry.recovery = Some("П".to_owned());
        entry.encoding = Encoding::Utf8Bom;
        entry.encoding_provenance = EncodingProvenance {
            reopen: Some(Encoding::CodePage(1251)),
            pending_conversion: true,
        };
        let snapshot = Snapshot::new(0, vec![entry]);
        for filename in ["session.xml", "session.json"] {
            let path = fixture.path(filename);
            snapshot.write_named(&path, false, None)?;
            let restored = Snapshot::read_named(&path)?;
            assert_eq!(restored.tabs.len(), 1);
            let entry = &restored.tabs[0];
            assert_eq!(entry.encoding, Encoding::Utf8Bom);
            assert_eq!(
                entry.encoding_provenance.reopen,
                Some(Encoding::CodePage(1251))
            );
            assert!(entry.encoding_provenance.pending_conversion);
            assert_eq!(entry.recovery.as_deref(), Some("П"));
            assert_eq!(entry.other_view.map(|view| view.caret), Some(3));
        }

        let original = parse(&test_xml("encoding=\"1251\""))?;
        let mut provenance = original.files[0][0].encoding_provenance;
        assert_eq!(provenance.reopen, None);
        assert!(!provenance.pending_conversion);
        provenance.pending_conversion = true;
        provenance.commit_conversion(Encoding::CodePage(1251));
        assert_eq!(provenance.reopen, Some(Encoding::CodePage(1251)));
        assert!(!provenance.pending_conversion);
        provenance.pending_conversion = true;
        provenance.commit_conversion(Encoding::Utf8Bom);
        assert_eq!(provenance.reopen, None);
        Ok(())
    }

    #[test]
    fn raw_session_round_trips_bytes_and_clears_stale_stamp() -> io::Result<()> {
        let fixture = RawFixture::create()?;
        let source = fixture.path("source.bin");
        let path = fixture.path("session.xml");
        fs::write(&source, b"previous disk bytes")?;
        let stamp = FileStamp::read(&source)?;
        let snapshot = Snapshot::new(0, vec![raw_entry(Some(&source), stamp)]);
        write(&path, &snapshot)?;

        let xml = fs::read_to_string(&path)?;
        assert!(xml.contains("notexRawMode=\"3\""));
        assert!(xml.contains("backupFilePath=\"\""));
        const DIGEST: &str = "fd83a678a64440f5eb8f0d2a96068034a790c17cfc3d2708d9516f50c4959300";
        let sha_attribute = format!(" notexRawSha256=\"{DIGEST}\"");
        assert_eq!(xml.matches(&sha_attribute).count(), 2);
        let mut sidecars = fs::read_dir(fixture.path("backup"))?;
        let sidecar = sidecars.next().unwrap()?.path();
        assert_eq!(fs::read(&sidecar)?, b"\xff\xfe\0\xff\0\xd8");
        assert!(sidecars.next().is_none());

        let restored = read(&path)?;
        let entry = &restored.tabs[0];
        assert_eq!(restored.tabs.len(), 1);
        assert!(entry.stamp == stamp);
        assert!(entry.recovery.is_none());
        assert_eq!(entry.other_view.map(|view| view.caret), Some(3));
        let raw = entry.raw_recovery.as_ref().unwrap();
        assert_eq!(raw.mode, PluginEncoding::Utf16Le);
        assert_eq!(raw.bytes, b"\xff\xfe\0\xff\0\xd8");

        fs::write(&sidecar, b"\xff\xfe\0\xff\0\xd9")?;
        let error = read(&path)
            .err()
            .expect("same-size modification should fail");
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("SHA-256"));
        fs::write(&sidecar, &raw.bytes)?;
        fs::write(&path, xml.replacen(DIGEST, &DIGEST.to_ascii_uppercase(), 1))?;
        assert_eq!(read(&path)?.tabs.len(), 1);
        fs::write(&path, xml.replace(&sha_attribute, ""))?;
        assert_eq!(
            read(&path)?.tabs[0].raw_recovery.as_ref().unwrap().bytes,
            raw.bytes
        );
        fs::write(&path, xml)?;

        let file = OpenOptions::new().write(true).open(&source)?;
        file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(60))?;
        assert!(read(&path)?.tabs[0].stamp.is_none());
        assert_eq!(fs::read(&source)?, b"previous disk bytes");
        fs::remove_file(sidecar)?;
        assert!(read(&path).is_err());
        assert_eq!(file_names(&path)?.len(), 2);
        Ok(())
    }

    #[test]
    fn raw_untitled_clones_keep_an_empty_sidecar() -> io::Result<()> {
        let fixture = RawFixture::create()?;
        let path = fixture.path("session.xml");
        let mut entry = raw_entry(None, None);
        entry.untitled_name = Some("Binary draft".to_owned());
        let raw = entry.raw_recovery.as_mut().unwrap();
        raw.mode = PluginEncoding::Ansi;
        raw.bytes.clear();
        write(&path, &Snapshot::new(0, vec![entry]))?;
        assert!(fs::read_to_string(&path)?.contains(
            "notexRawSha256=\"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\""
        ));
        let restored = read(&path)?;
        assert_eq!(restored.tabs.len(), 1);
        let entry = &restored.tabs[0];
        assert!(entry.path.is_none());
        assert_eq!(entry.untitled_name.as_deref(), Some("Binary draft"));
        assert_eq!(entry.other_view.map(|view| view.caret), Some(3));
        let raw = entry.raw_recovery.as_ref().unwrap();
        assert_eq!(raw.mode, PluginEncoding::Ansi);
        assert!(raw.bytes.is_empty());
        assert!(entry.recovery.is_none());
        Ok(())
    }

    #[test]
    fn rejects_malformed_raw_references_and_conflicting_clones() -> io::Result<()> {
        let fixture = RawFixture::create()?;
        let source = fixture.path("source.bin");
        fs::write(&source, b"existing")?;
        let root = fixture.path("backup");
        fs::create_dir(&root)?;
        let basename = "notex-session-1-2-3-4.raw";
        let sidecar = root.join(basename);
        fs::write(&sidecar, b"\xff\0")?;
        let attributes = format!("notexRawBackup=\"{basename}\" notexRawMode=\"0\"");
        let mut spent = MAX_BYTES - 1;
        let raw = RawReference {
            name: basename.to_owned(),
            mode: PluginEncoding::Ansi,
            size: 2,
            sha256: None,
        };
        assert!(read_raw_recovery(&sidecar, &raw, &mut spent).is_err());
        for malformed in [
            "notexRawMode=\"0\"".to_owned(),
            format!("notexRawSha256=\"{}\"", "a".repeat(64)),
            format!("{attributes} notexRawSize=\"\""),
            format!("{attributes} notexRawSize=\"2\" notexRawSize=\"3\""),
            format!("{attributes} notexRawSize=\"2\" backupFilePath=\"text.bak\""),
            format!("notexRawBackup=\"..\\{basename}\" notexRawMode=\"0\" notexRawSize=\"2\""),
            format!("notexRawBackup=\"{basename}:other\" notexRawMode=\"0\" notexRawSize=\"2\""),
            format!("notexRawBackup=\"{basename}\" notexRawMode=\"8\" notexRawSize=\"2\""),
        ] {
            assert!(parse(&test_xml(&malformed)).is_err(), "{malformed}");
        }
        for malformed in [
            String::new(),
            "a".repeat(63),
            "a".repeat(65),
            "g".repeat(64),
        ] {
            let attributes =
                format!("{attributes} notexRawSize=\"2\" notexRawSha256=\"{malformed}\"");
            assert!(parse(&test_xml(&attributes)).is_err(), "{malformed}");
        }
        let digest = "a".repeat(64);
        let duplicate_digest = format!(
            "{attributes} notexRawSize=\"2\" notexRawSha256=\"{digest}\" notexRawSha256=\"{digest}\""
        );
        assert!(parse(&test_xml(&duplicate_digest)).is_err());
        let size_mismatch = parse(&test_xml(&format!("{attributes} notexRawSize=\"1\"")))?;
        assert!(build_snapshot(size_mismatch, &fixture.0).is_err());

        let conflict = format!(
            r#"<NotepadPlus><Session>
          <mainView><File filename="source.bin" {attributes} notexRawSize="2"/></mainView>
          <subView><File filename="source.bin"/></subView>
        </Session></NotepadPlus>"#
        );
        assert!(build_snapshot(parse(&conflict)?, &fixture.0).is_err());
        let duplicate = format!(
            r#"<NotepadPlus><Session><mainView>
            <File filename="source.bin" {attributes} notexRawSize="2"/>
            <File filename="missing\other.bin" {attributes} notexRawSize="2"/>
        </mainView></Session></NotepadPlus>"#
        );
        assert!(build_snapshot(parse(&duplicate)?, &fixture.0).is_err());

        let link = root.join("notex-session-1-2-3-5.raw");
        fs::hard_link(&sidecar, &link)?;
        let linked = parse(&test_xml(
            "notexRawBackup=\"notex-session-1-2-3-5.raw\" notexRawMode=\"0\" notexRawSize=\"2\"",
        ))?;
        assert!(build_snapshot(linked, &fixture.0).is_err());
        Ok(())
    }

    #[test]
    fn exact_approved_backup_precedes_relocated_basename() -> io::Result<()> {
        let adjacent = RawFixture::create()?;
        let roaming = RawFixture::create()?;
        let adjacent_root = adjacent.path("backup");
        let roaming_root = roaming.path("backup");
        fs::create_dir(&adjacent_root)?;
        fs::create_dir(&roaming_root)?;
        let roots = [
            existing_directory(&adjacent_root)?.unwrap(),
            existing_directory(&roaming_root)?.unwrap(),
        ];
        let name = "문서.txt@2026-11-10_181700";
        let nearby = roots[0].join(name);
        let original = roots[1].join(name);
        fs::write(&nearby, b"old copy")?;
        fs::write(&original, b"referenced copy")?;
        let resolve = |path: &Path| backup_path(&roots, None, &adjacent.0, path.to_str().unwrap());
        assert_eq!(resolve(&original), Some(original.clone()));
        // The same file by its short name is not the older copy in another root.
        let short = short_spelling(&roots[1]).unwrap().join(name);
        assert_eq!(resolve(&short), Some(original.clone()));
        assert_eq!(resolve(&nearby), Some(nearby.clone()));
        assert_eq!(
            resolve(&Path::new("backup").join(name)),
            Some(nearby.clone())
        );
        assert_eq!(
            resolve(&adjacent.path("old-install").join(name)),
            Some(nearby.clone())
        );
        let outside = adjacent.path("source.bin");
        fs::write(&outside, b"not a recovery copy")?;
        assert!(resolve(&outside).is_none());
        fs::remove_file(nearby)?;
        assert_eq!(resolve(&Path::new("backup").join(name)), Some(original));
        Ok(())
    }

    #[test]
    fn only_startup_uses_exact_original_cloud_backups() -> io::Result<()> {
        let profile = RawFixture::create()?;
        let cloud = RawFixture::create()?;
        fs::create_dir(profile.path("cloud"))?;
        fs::create_dir(cloud.path("backup"))?;
        fs::write(profile.path("cloud/choice"), cloud.0.to_str().unwrap())?;
        fs::write(profile.path("source.bin"), b"saved")?;
        let name = "source.bin@2026-11-10_181700";
        let sidecar = cloud.path("backup").join(name);
        fs::write(&sidecar, b"unsaved")?;
        let xml = profile.path("session.xml");
        let write_xml = |path: &Path| {
            fs::write(
                &xml,
                format!(
                    r#"<NotepadPlus><Session><mainView><File filename="source.bin" backupFilePath="{}"/></mainView></Session></NotepadPlus>"#,
                    quick_xml::escape::escape(path.to_str().unwrap())
                ),
            )
        };
        write_xml(&sidecar)?;
        assert_eq!(
            read_startup(&xml)?.tabs[0].recovery.as_deref(),
            Some("unsaved")
        );
        assert!(read(&xml)?.tabs[0].recovery.is_none());
        write_xml(&short_spelling(&cloud.path("backup")).unwrap().join(name))?;
        assert_eq!(
            read_startup(&xml)?.tabs[0].recovery.as_deref(),
            Some("unsaved")
        );
        assert!(read(&xml)?.tabs[0].recovery.is_none());
        write_xml(&profile.path("previous").join(name))?;
        assert!(read_startup(&xml)?.tabs[0].recovery.is_none());
        let unrelated = cloud.path("backup/unrelated.txt");
        fs::write(&unrelated, b"unrelated")?;
        write_xml(&unrelated)?;
        assert!(read_startup(&xml)?.tabs[0].recovery.is_none());
        Ok(())
    }

    #[test]
    fn raw_export_conflict_leaves_previous_session_and_cleans_new_copies() -> io::Result<()> {
        let fixture = RawFixture::create()?;
        let path = fixture.path("session.xml");
        fs::write(&path, b"previous session bytes")?;
        let first = raw_entry(None, None);
        let mut conflicting = raw_entry(None, None);
        conflicting.recovery = Some("unexpected text".into());
        assert!(write(&path, &Snapshot::new(0, vec![first, conflicting])).is_err());
        assert_eq!(fs::read(path)?, b"previous session bytes");
        assert_eq!(fs::read_dir(fixture.path("backup"))?.count(), 0);
        let path = fixture.path("session.xml");
        let guard = OpenOptions::new().read(true).share_mode(0).open(&path)?;
        assert!(write(&path, &Snapshot::new(0, vec![raw_entry(None, None)])).is_err());
        drop(guard);
        assert_eq!(fs::read(path)?, b"previous session bytes");
        assert_eq!(fs::read_dir(fixture.path("backup"))?.count(), 0);
        Ok(())
    }
}
