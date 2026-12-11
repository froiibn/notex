use std::borrow::Cow;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use quick_xml::{
    Reader, Writer, XmlVersion,
    escape::resolve_xml_entity,
    events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event, attributes::Attribute},
    name::QName,
};

const FILE_LIMIT: u64 = 4 * 1024 * 1024;
const DEPTH_LIMIT: usize = 32;
const APPROVAL_FILE: &str = "shortcuts-approval.json";
const APPROVAL_LIMIT: u64 = 64 * 1024;
const APPROVAL_VERSION: u8 = 2;

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub(crate) struct LegacyOrigin {
    path: PathBuf,
    digest: String,
}

#[derive(serde::Deserialize, serde::Serialize)]
struct ApprovalReceipt {
    version: u8,
    origin: LegacyOrigin,
}

impl LegacyOrigin {
    pub(crate) fn same_source(&self, other: &Self) -> bool {
        self.path == other.path
    }

    pub(crate) fn require(&self, profile: &Path) -> io::Result<()> {
        self.require_review(profile, false)
    }

    pub(crate) fn require_for_launch(&self, profile: &Path) -> io::Result<()> {
        self.require_review(profile, true)
    }

    fn require_review(&self, profile: &Path, external_launch: bool) -> io::Result<()> {
        let denied = || {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Legacy shortcuts.xml is unapproved or has changed. Use Run > Validate shortcuts.xml, then restart NoteX if the file changed.",
            )
        };
        let approval = File::open(profile.join(APPROVAL_FILE)).map_err(|_| denied())?;
        let mut bytes = Vec::new();
        approval.take(APPROVAL_LIMIT + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > APPROVAL_LIMIT {
            return Err(denied());
        }
        let approved = serde_json::from_slice::<ApprovalReceipt>(&bytes)
            .is_ok_and(|receipt| receipt.version == APPROVAL_VERSION && receipt.origin == *self)
            || (!external_launch
                && serde_json::from_slice::<Self>(&bytes).ok().as_ref() == Some(self));
        if !approved {
            return Err(denied());
        }
        let current = read_legacy_source(profile).map_err(|_| denied())?;
        if current.as_ref().map(|(origin, _)| origin) != Some(self) {
            return Err(denied());
        }
        Ok(())
    }
}

pub(crate) struct LegacySnapshot {
    pub(crate) origin: LegacyOrigin,
    xml: String,
}

impl LegacySnapshot {
    pub(crate) fn open(profile: &Path) -> io::Result<Option<Self>> {
        read_legacy_source(profile)?
            .map(|(origin, bytes)| {
                let (xml, _) = crate::document::decode_auto(bytes)?;
                Ok(Self { origin, xml })
            })
            .transpose()
    }

    pub(crate) fn read<T>(
        &self,
        read: impl FnOnce(&Element<'_>) -> io::Result<T>,
    ) -> io::Result<T> {
        read(&parse(&self.xml)?).map_err(|error| invalid(format!("Invalid shortcuts.xml: {error}")))
    }

    pub(crate) fn description(&self) -> String {
        format!(
            "Source: {}\nSHA-256: {}",
            self.origin.path.display(),
            self.origin.digest
        )
    }

    pub(crate) fn approve(&self, profile: &Path) -> io::Result<()> {
        let current = read_legacy_source(profile)?;
        if current.as_ref().map(|(origin, _)| origin) != Some(&self.origin) {
            return Err(io::Error::other(
                "shortcuts.xml changed during review. Validate it again.",
            ));
        }
        let approval = serde_json::to_string(&ApprovalReceipt {
            version: APPROVAL_VERSION,
            origin: self.origin.clone(),
        })?;
        crate::document::save(
            &profile.join(APPROVAL_FILE),
            &approval,
            crate::document::Encoding::Utf8,
        )
    }
}

fn read_legacy_source(profile: &Path) -> io::Result<Option<(LegacyOrigin, Vec<u8>)>> {
    let requested = profile.join("shortcuts.xml");
    let path = match fs::canonicalize(&requested) {
        Ok(path) => path,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let file = File::open(&path)?;
    let stamp = crate::session::FileStamp::from_metadata(&file.metadata()?);
    let mut bytes = Vec::new();
    (&file).take(FILE_LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > FILE_LIMIT {
        return Err(invalid("shortcuts.xml exceeds the profile XML size limit"));
    }
    if !crate::document::read_path_matches(&requested, &file, stamp, false)? {
        return Err(io::Error::other(
            "shortcuts.xml changed while it was being read.",
        ));
    }
    let digest = crate::hash_tools::sha256(&bytes)?;
    Ok(Some((LegacyOrigin { path, digest }, bytes)))
}

pub struct Element<'a> {
    start: BytesStart<'a>,
    children: Vec<Element<'a>>,
    pub text: String,
}

impl<'a> Element<'a> {
    fn new(start: BytesStart<'a>) -> Self {
        Self {
            start,
            children: Vec::new(),
            text: String::new(),
        }
    }

    pub fn children<'b>(&'b self, name: &'b str) -> impl Iterator<Item = &'b Self> {
        self.children
            .iter()
            .filter(move |element| element.start.name().as_ref() == name)
    }

    pub fn attribute(&self, name: &str) -> io::Result<Option<String>> {
        self.start
            .try_get_attribute(name)
            .map_err(invalid)?
            .map(|value| {
                value
                    .normalized_value(XmlVersion::Explicit1_0)
                    .map(|value| value.into_owned())
                    .map_err(invalid)
            })
            .transpose()
    }

    pub fn number<T: std::str::FromStr>(&self, name: &str) -> io::Result<Option<T>> {
        Ok(self
            .attribute(name)?
            .and_then(|value| value.trim().parse().ok()))
    }
}

pub fn read<T: Default>(
    profile: &Path,
    read: impl FnOnce(&Element<'_>) -> io::Result<T>,
) -> io::Result<T> {
    read_profile(profile, "shortcuts.xml", read)
}

pub(crate) fn read_profile<T: Default>(
    profile: &Path,
    filename: &str,
    read: impl FnOnce(&Element<'_>) -> io::Result<T>,
) -> io::Result<T> {
    let file = match File::open(profile.join(filename)) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(FILE_LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > FILE_LIMIT {
        return Err(invalid(format!(
            "{filename} exceeds the profile XML size limit"
        )));
    }
    let (xml, _) = crate::document::decode_auto(bytes)?;
    let root = parse(&xml).map_err(|error| invalid(format!("Invalid {filename}: {error}")))?;
    read(&root).map_err(|error| invalid(format!("Invalid {filename}: {error}")))
}

fn parse(xml: &str) -> io::Result<Element<'_>> {
    let mut reader = Reader::from_str(xml);
    let mut stack = Vec::<Element<'_>>::new();
    let mut root = None;
    loop {
        let node = match reader.read_event().map_err(invalid)? {
            Event::Start(start) => {
                if stack.len() == DEPTH_LIMIT {
                    return Err(invalid("Too many nested elements"));
                }
                stack.push(Element::new(start));
                continue;
            }
            Event::Empty(start) => Element::new(start),
            Event::End(_) => stack
                .pop()
                .ok_or_else(|| invalid("Unexpected closing element"))?,
            Event::Text(value) => {
                let value = value.xml10_content();
                if let Some(element) = stack.last_mut() {
                    element.text.push_str(&value);
                } else if !value.trim().is_empty() {
                    return Err(invalid("Text outside the XML document"));
                }
                continue;
            }
            Event::CData(value) => {
                let element = stack
                    .last_mut()
                    .ok_or_else(|| invalid("CDATA outside the XML document"))?;
                element.text.push_str(&value.xml10_content());
                continue;
            }
            Event::GeneralRef(reference) => {
                let element = stack
                    .last_mut()
                    .ok_or_else(|| invalid("Reference outside the XML document"))?;
                if let Some(character) = reference.resolve_char_ref().map_err(invalid)? {
                    element.text.push(character);
                } else {
                    let entity = resolve_xml_entity(reference.as_ref())
                        .ok_or_else(|| invalid("Unsupported XML reference"))?;
                    element.text.push_str(entity);
                }
                continue;
            }
            Event::DocType(_) => return Err(invalid("Unsupported document type declaration")),
            Event::Eof => break,
            _ => continue,
        };
        if let Some(parent) = stack.last_mut() {
            parent.children.push(node);
        } else if root.is_none() && node.start.name().as_ref() == "NotepadPlus" {
            root = Some(node);
        } else {
            return Err(invalid("Expected a single NotepadPlus root element"));
        }
    }
    root.filter(|_| stack.is_empty())
        .ok_or_else(|| invalid("Incomplete XML document"))
}

pub(crate) type LegacyWriter<'a> = Writer<LimitedWriter<'a>>;

pub(crate) struct LimitedWriter<'a> {
    destination: &'a mut dyn Write,
    remaining: u64,
}

impl Write for LimitedWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() as u64 > self.remaining {
            return Err(invalid(
                "Shortcuts XML exceeds the 4 MiB profile size limit",
            ));
        }
        let written = self.destination.write(bytes)?;
        self.remaining -= written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.destination.flush()
    }
}

pub(crate) fn export(
    path: &Path,
    approval: &crate::document::SaveTarget,
    run: &crate::run_commands::RunCommands,
    mapper: Option<&crate::shortcut_mapper::Mapper>,
    legacy_id: impl Fn(u16) -> Option<u16>,
) -> io::Result<()> {
    crate::document::save_with_writer(path, Some(approval), |destination| {
        let mut writer = Writer::new_with_indent(
            LimitedWriter {
                destination,
                remaining: FILE_LIMIT,
            },
            b' ',
            4,
        );
        writer.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;
        writer.write_event(Event::Start(BytesStart::new("NotepadPlus")))?;
        crate::macros::write_legacy(&mut writer)?;
        run.write_legacy(&mut writer)?;
        let had_source = if let Some(profile) = crate::identity::profile_dir() {
            read(&profile, |source| {
                write_key_sections(&mut writer, Some(source), mapper, &legacy_id)?;
                Ok(true)
            })?
        } else {
            false
        };
        if !had_source {
            write_key_sections(&mut writer, None, mapper, &legacy_id)?;
        }
        writer.write_event(Event::End(BytesEnd::new("NotepadPlus")))
    })
}

fn write_key_sections(
    writer: &mut LegacyWriter<'_>,
    source: Option<&Element<'_>>,
    mapper: Option<&crate::shortcut_mapper::Mapper>,
    legacy_id: impl Fn(u16) -> Option<u16>,
) -> io::Result<()> {
    crate::shortcut_mapper::write_legacy(writer, source, mapper, legacy_id)?;
    writer.write_event(Event::Start(BytesStart::new("ScintillaKeys")))?;
    for key in source
        .into_iter()
        .flat_map(|source| source.children("ScintillaKeys"))
        .flat_map(|section| section.children("ScintKey"))
    {
        let mut node = BytesStart::new("ScintKey");
        copy_attributes(
            &mut node,
            key,
            &["ScintID", "menuCmdID", "Ctrl", "Alt", "Shift", "Key"],
        )?;
        writer.write_event(Event::Start(node))?;
        for next in key.children("NextKey") {
            let mut node = BytesStart::new("NextKey");
            copy_attributes(&mut node, next, &["Ctrl", "Alt", "Shift", "Key"])?;
            writer.write_event(Event::Empty(node))?;
        }
        writer.write_event(Event::End(BytesEnd::new("ScintKey")))?;
    }
    writer.write_event(Event::End(BytesEnd::new("ScintillaKeys")))
}

fn copy_attributes(
    node: &mut BytesStart<'_>,
    source: &Element<'_>,
    fields: &[&str],
) -> io::Result<()> {
    for &name in fields {
        if let Some(value) = source.attribute(name)? {
            put_attribute(node, name, &value)?;
        }
    }
    Ok(())
}

pub(crate) fn put_attribute(node: &mut BytesStart<'_>, key: &str, value: &str) -> io::Result<()> {
    node.push_attribute(Attribute {
        key: QName(key),
        value: escape_legacy(value, true)?,
    });
    Ok(())
}

pub(crate) fn text(value: &str) -> io::Result<BytesText<'_>> {
    Ok(BytesText::from_escaped(escape_legacy(value, false)?))
}

fn escape_legacy(value: &str, attribute: bool) -> io::Result<Cow<'_, str>> {
    if value.chars().any(|ch| {
        (ch < '\u{20}' && !matches!(ch, '\t' | '\r' | '\n'))
            || matches!(ch, '\u{FFFE}' | '\u{FFFF}')
    }) {
        return Err(invalid(
            "A shortcut contains text that XML 1.0 cannot represent",
        ));
    }
    let escaped = quick_xml::escape::escape(value);
    let reference = |ch: char| !ch.is_ascii() || (attribute && matches!(ch, '\t' | '\r' | '\n'));
    if !escaped.chars().any(reference) {
        return Ok(escaped);
    }
    let mut output = String::with_capacity(escaped.len());
    for ch in escaped.chars() {
        if reference(ch) {
            write!(output, "&#x{:X};", u32::from(ch)).expect("String writes are infallible");
        } else {
            output.push(ch);
        }
    }
    Ok(Cow::Owned(output))
}

fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previous_approval_still_allows_local_steps_but_needs_review_for_launches() -> io::Result<()>
    {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let profile =
            std::env::temp_dir().join(format!("notex-review-{}-{nonce}", std::process::id()));
        fs::create_dir(&profile)?;
        let source = profile.join("shortcuts.xml");
        let receipt = profile.join(APPROVAL_FILE);
        fs::write(&source, b"<NotepadPlus/>")?;
        let snapshot = LegacySnapshot::open(&profile)?.expect("test source exists");
        fs::write(&receipt, serde_json::to_vec(&snapshot.origin)?)?;
        snapshot.origin.require(&profile)?;
        assert_eq!(
            snapshot
                .origin
                .require_for_launch(&profile)
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
        snapshot.approve(&profile)?;
        snapshot.origin.require(&profile)?;
        snapshot.origin.require_for_launch(&profile)?;
        fs::write(&source, b"<NotepadPlus />")?;
        assert!(snapshot.origin.require_for_launch(&profile).is_err());
        fs::remove_file(receipt)?;
        fs::remove_file(source)?;
        fs::remove_dir(profile)?;
        Ok(())
    }
}
