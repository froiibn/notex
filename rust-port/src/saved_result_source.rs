use std::fs::OpenOptions;
use std::io::{self, Read};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
};

use crate::document::Encoding;
use crate::session::FileStamp;

const MAX_TEXT_BYTES: usize = 16 * 1024 * 1024;
const MAX_DISK_BYTES: u64 = 2 * MAX_TEXT_BYTES as u64 + 2;

#[derive(Clone, Copy)]
pub(crate) struct SavedSource {
    pub(crate) stamp: FileStamp,
    pub(crate) encoding: Encoding,
}

impl SavedSource {
    pub(crate) fn bounded(self, text_bytes: usize) -> bool {
        text_bytes <= MAX_TEXT_BYTES && self.stamp.length() <= MAX_DISK_BYTES
    }
}

pub(crate) struct Snapshot {
    pub(crate) source: SavedSource,
    digest: String,
}

impl Snapshot {
    pub(crate) fn capture(source: SavedSource, bytes: &[u8]) -> Option<Self> {
        if !source.bounded(bytes.len()) {
            return None;
        }
        Some(Self {
            source,
            digest: crate::hash_tools::sha256(bytes).ok()?,
        })
    }

    pub(crate) fn matches(&self, stamp: Option<FileStamp>, bytes: &[u8]) -> bool {
        stamp == Some(self.source.stamp)
            && self.source.bounded(bytes.len())
            && crate::hash_tools::sha256(bytes).is_ok_and(|digest| digest == self.digest)
    }

    pub(crate) fn read_exact(&self, path: &Path) -> io::Result<Option<String>> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)?;
        let metadata = file.metadata()?;
        let expected = self.source.stamp;
        if !metadata.is_file()
            || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || FileStamp::from_metadata(&metadata) != expected
        {
            return Ok(None);
        }
        let mut reader = (&file).take(expected.length() + 1);
        let mut bytes = Vec::with_capacity(expected.length() as usize);
        reader.read_to_end(&mut bytes)?;
        if bytes.len() as u64 != expected.length() {
            return Ok(None);
        }
        let text = crate::document::decode(&bytes, self.source.encoding)?;
        if self.matches(Some(expected), text.as_bytes())
            && crate::document::read_path_matches(path, &file, expected, true)?
        {
            Ok(Some(text))
        } else {
            Ok(None)
        }
    }

    pub(crate) fn storage_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.digest.capacity() + std::mem::size_of::<[usize; 2]>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_stamp_alone_cannot_reopen_changed_contents() {
        let stamp = FileStamp::from_metadata(&std::fs::metadata(std::env::temp_dir()).unwrap());
        let source = SavedSource {
            stamp,
            encoding: Encoding::Utf8,
        };
        let text = "가나다 🧪 key";
        let snapshot = Snapshot::capture(source, text.as_bytes()).unwrap();
        assert!(snapshot.matches(Some(stamp), text.as_bytes()));
        assert!(!snapshot.matches(Some(stamp), "가나다 🧪 XXX".as_bytes()));
        assert!(!snapshot.matches(None, text.as_bytes()));
        assert!(!source.bounded(MAX_TEXT_BYTES + 1));
    }
}
