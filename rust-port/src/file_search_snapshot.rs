use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use crate::session::FileStamp;

pub(super) struct OpenPaths(HashMap<Vec<u16>, usize>);

impl OpenPaths {
    pub(super) fn new(paths: Vec<(PathBuf, usize)>, mut cancelled: impl FnMut() -> bool) -> Self {
        let mut index = HashMap::new();
        for (path, id) in paths {
            if cancelled() {
                break;
            }
            index
                .entry(crate::instance::path_units(path.as_os_str()))
                .or_insert(id);
            // Only canonicalize validated local aliases on the worker.
            if let Some(canonical) = crate::session_xml::existing_local_file(&path) {
                index
                    .entry(crate::instance::path_units(canonical.as_os_str()))
                    .or_insert(id);
            }
        }
        Self(index)
    }

    pub(super) fn buffer(&self, path: &Path) -> Option<usize> {
        if self.0.is_empty() {
            return None;
        }
        self.0
            .get(&crate::instance::path_units(path.as_os_str()))
            .copied()
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Origin {
    Disk(FileStamp),
    Open(usize),
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct Snapshot {
    origin: Origin,
    content: u64,
}

impl Snapshot {
    pub(super) fn capture(stamp: FileStamp, bytes: &[u8]) -> Self {
        Self {
            origin: Origin::Disk(stamp),
            content: content_hash(bytes),
        }
    }

    pub(super) fn capture_open(buffer: usize, bytes: &[u8]) -> Self {
        Self {
            origin: Origin::Open(buffer),
            content: content_hash(bytes),
        }
    }

    pub(super) fn disk_stamp(self) -> Option<FileStamp> {
        match self.origin {
            Origin::Disk(stamp) => Some(stamp),
            Origin::Open(_) => None,
        }
    }

    pub(super) fn buffer(self) -> Option<usize> {
        match self.origin {
            Origin::Disk(_) => None,
            Origin::Open(buffer) => Some(buffer),
        }
    }

    pub(super) fn matches(self, stamp: FileStamp, bytes: &[u8]) -> bool {
        self.disk_stamp() == Some(stamp) && self.matches_bytes(bytes)
    }

    pub(super) fn matches_open(self, buffer: usize, bytes: &[u8]) -> bool {
        self.buffer() == Some(buffer) && self.matches_bytes(bytes)
    }

    pub(super) fn matches_bytes(self, bytes: &[u8]) -> bool {
        self.content == content_hash(bytes)
    }
}

fn content_hash(bytes: &[u8]) -> u64 {
    let mut hash = DefaultHasher::new();
    bytes.hash(&mut hash);
    hash.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_origin_is_bound_to_buffer_and_exact_contents() {
        let original = "편집 중 🧪".as_bytes();
        let snapshot = Snapshot::capture_open(9, original);
        assert_eq!(snapshot.buffer(), Some(9));
        assert!(snapshot.disk_stamp().is_none());
        assert!(snapshot.matches_open(9, original));
        assert!(!snapshot.matches_open(10, original));
        assert!(!snapshot.matches_open(9, "편집 후 🧪".as_bytes()));
    }
}
