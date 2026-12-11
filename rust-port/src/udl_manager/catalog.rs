use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
};

use crate::document::{self, Encoding};
use crate::session::FileStamp;

use super::xml::{MAX_BYTES, load_legacy, merge};

const BUNDLED_MARKDOWN: &[(&str, &str)] = &[
    ("Markdown (preinstalled)", include_str!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/PowerEditor/bin/userDefineLangs/markdown._preinstalled.udl.xml"))),
    ("Markdown (preinstalled dark mode)", include_str!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/PowerEditor/bin/userDefineLangs/markdown._preinstalled_DM.udl.xml"))),
];

const FILENAME: &str = "user-languages.json";
const LEGACY_FILE: &str = "userDefineLang.xml";
const LEGACY_DIRECTORY: &str = "userDefineLangs";
// JSON may encode each input byte using six bytes, plus list framing.
const MAX_STORED_BYTES: u64 = (MAX_BYTES * 6 + 1024) as u64;

pub struct Catalog {
    directory: PathBuf,
    stamp: Option<FileStamp>,
}

impl Catalog {
    pub fn open(directory: &Path) -> io::Result<(Self, Option<Vec<String>>)> {
        let path = directory.join(FILENAME);
        let stamp = FileStamp::read(&path)?;
        let sources = if stamp.is_some() {
            let mut bytes = Vec::new();
            File::open(&path)?
                .take(MAX_STORED_BYTES + 1)
                .read_to_end(&mut bytes)?;
            if bytes.len() as u64 > MAX_STORED_BYTES {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "The user language catalog exceeds its size limit",
                ));
            }
            if FileStamp::read(&path)? != stamp {
                return Err(changed());
            }
            Some(serde_json::from_slice(&bytes)?)
        } else {
            legacy_sources(directory)
        };
        Ok((
            Self {
                directory: directory.to_owned(),
                stamp,
            },
            sources,
        ))
    }

    pub fn save(&mut self, sources: &[String]) -> io::Result<()> {
        let path = self.directory.join(FILENAME);
        fs::create_dir_all(&self.directory)?;
        let _lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(self.directory.join("user-languages.lock"))?;
        if FileStamp::read(&path)? != self.stamp {
            return Err(changed());
        }
        let data = serde_json::to_string(sources)?;
        document::save(&path, &data, Encoding::Utf8)?;
        self.stamp = FileStamp::read(&path)?;
        Ok(())
    }
}

fn legacy_sources(profile: &Path) -> Option<Vec<String>> {
    let directory = profile.join(LEGACY_DIRECTORY);
    let files = if fs::symlink_metadata(&directory).is_ok_and(|metadata| {
        metadata.is_dir() && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
    }) {
        let mut files: Vec<_> = fs::read_dir(directory)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
            })
            .collect();
        files.sort_unstable_by_key(|path| crate::instance::path_units(path.as_os_str()));
        files
    } else {
        Vec::new()
    };
    let mut entries = Vec::new();
    for path in std::iter::once(profile.join(LEGACY_FILE)).chain(files) {
        if let Ok(xml) = read_source(&path, true) {
            load_legacy(&mut entries, &xml);
        }
    }
    // Ship the original light/dark definitions on initial profile migration.
    // An existing user Markdown association takes priority. Once a JSON
    // catalog exists it is authoritative, including explicit deletions.
    let custom_markdown = entries.iter().any(|entry| entry.extensions().is_ok_and(|extensions|
        extensions.split_whitespace().any(|extension| extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown"))));
    if !custom_markdown {
        for &(name, xml) in BUNDLED_MARKDOWN {
            if !entries.iter().any(|entry| entry.name == name) {
                // A full user catalog may have no space for bundled defaults.
                // Never lose existing languages or fail startup in that case.
                let _ = merge(&mut entries, xml, true);
            }
        }
    }
    (!entries.is_empty()).then(|| entries.into_iter().map(|entry| entry.xml).collect())
}

pub(super) fn read_source(path: &Path, no_follow: bool) -> io::Result<String> {
    let mut options = OpenOptions::new();
    options.read(true);
    if no_follow {
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.len() > MAX_BYTES as u64
        || no_follow && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Not a supported language XML file",
        ));
    }
    let stamp = FileStamp::from_metadata(&metadata);
    let mut bytes = Vec::new();
    (&file).take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BYTES || !document::read_path_matches(path, &file, stamp, no_follow)? {
        return Err(changed());
    }
    document::decode_auto(bytes).map(|(xml, _)| xml)
}

fn changed() -> io::Error {
    io::Error::other(
        "The user language catalog changed in another window. Restart this window to edit the current catalog.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::UserLanguage;

    #[test]
    fn original_markdown_defaults_preserve_user_associations_and_catalog_deletions() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("notex-default-markdown-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root)?;
        let result = (|| -> io::Result<()> {
            let (mut catalog, sources) = Catalog::open(&root)?;
            let sources = sources.expect("bundled Markdown defaults");
            assert_eq!(sources.len(), 2);
            assert!(sources.iter().all(|source| source.contains("Markdown-plus-plus")));
            let languages = sources.iter().map(|source| UserLanguage::from_xml(source))
                .collect::<io::Result<Vec<_>>>()?.into_iter().flatten().collect::<Vec<_>>();
            assert_eq!(UserLanguage::for_path(&languages, Path::new("notes.md"), false).map(UserLanguage::name), Some("Markdown (preinstalled)"));
            assert_eq!(UserLanguage::for_path(&languages, Path::new("notes.md"), true).map(UserLanguage::name), Some("Markdown (preinstalled dark mode)"));
            catalog.save(&[])?;
            assert!(Catalog::open(&root)?.1.expect("explicit empty catalog").is_empty());
            fs::remove_file(root.join(FILENAME))?;
            fs::write(root.join(LEGACY_FILE), r#"<NotepadPlus><UserLang name="My Markdown" ext="md" udlVersion="2.1"/></NotepadPlus>"#)?;
            let sources = Catalog::open(&root)?.1.expect("user definition");
            assert_eq!(sources.len(), 1);
            assert!(sources[0].contains("My Markdown"));
            Ok(())
        })();
        fs::remove_dir_all(root)?;
        result
    }
}
