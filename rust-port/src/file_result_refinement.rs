use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::snapshot::Snapshot;

pub(super) struct Source {
    pub(super) path: PathBuf,
    pub(super) snapshot: Snapshot,
    pub(super) lines: Option<HashSet<usize>>,
}

pub(super) fn sources<'a>(
    hits: impl IntoIterator<Item = (&'a Path, Snapshot, usize)>,
    only_found_lines: bool,
) -> Vec<Source> {
    let mut indices = HashMap::new();
    let mut sources = Vec::<Source>::new();
    for (path, snapshot, line) in hits {
        let index = *indices.entry(path).or_insert_with(|| {
            let index = sources.len();
            sources.push(Source {
                path: path.to_owned(),
                snapshot,
                lines: only_found_lines.then(HashSet::new),
            });
            index
        });
        let source = &mut sources[index];
        if source.snapshot == snapshot
            && let Some(lines) = &mut source.lines
        {
            lines.insert(line);
        }
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::FileStamp;

    fn stamp(last_write: u64) -> FileStamp {
        serde_json::from_value(serde_json::json!({"last_write": last_write, "length": 3})).unwrap()
    }

    #[test]
    fn snapshots_require_the_stamp_and_exact_decoded_contents() {
        let snapshot = Snapshot::capture(stamp(1), b"foo");
        assert!(snapshot.matches(stamp(1), b"foo"));
        assert!(!snapshot.matches(stamp(1), b"bar"));
        assert!(!snapshot.matches(stamp(2), b"foo"));
    }

    #[test]
    fn source_paths_and_found_lines_are_stable_and_deduplicated() {
        let a = Path::new(r"E:\b.txt");
        let b = Path::new(r"E:\a.txt");
        let snapshot = Snapshot::capture(stamp(1), b"foo");
        let newer = Snapshot::capture(stamp(2), b"foo");
        let hits = [
            (a, snapshot, 1),
            (b, snapshot, 2),
            (a, snapshot, 1),
            (a, snapshot, 3),
            (a, newer, 7),
        ];
        let scoped = sources(hits, true);
        assert_eq!(scoped.len(), 2);
        assert_eq!(scoped[0].path, a);
        assert_eq!(scoped[1].path, b);
        assert_eq!(scoped[0].lines, Some(HashSet::from([1, 3])));
        assert_eq!(scoped[1].lines, Some(HashSet::from([2])));
        assert!(
            sources(hits, false)
                .iter()
                .all(|source| source.lines.is_none())
        );
    }
}
