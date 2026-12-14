//! Expectations recorded from scripts that the original C++ had answered the same.
//!
//! Until 0.1.17 these scripts ran on the port and on the original Scintilla and Lexilla,
//! compiled unchanged, and every value had to agree bit for bit. The C++ is gone, and what
//! is left of it is in `expected/*.txt`: a line for each script, or for a group of small
//! ones, with its name, the number of values and a digest of them all. The scripts and
//! their seeds are the same as then.
//!
//! When a test fails, the port no longer does what the original did. Only where that is
//! intended, record again with `NOTEX_RECORD_EXPECTATIONS=1` and say why in the commit.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::sci::elapsed_period::set_clock;
use crate::sci::surface::{platform, set_platform, Platform};

/// What a script answered, as a running FNV-1a hash of 64-bit words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Digest {
    hash: u64,
    count: usize,
}

impl Default for Digest {
    fn default() -> Self {
        Self { hash: 0xCBF2_9CE4_8422_2325, count: 0 }
    }
}

impl Digest {
    pub(super) fn word(&mut self, word: u64) {
        self.hash = (self.hash ^ word).wrapping_mul(0x0000_0100_0000_01B3);
        self.hash ^= self.hash >> 29;
        self.count += 1;
    }

    pub(super) fn int(&mut self, value: i64) {
        self.word(value as u64);
    }

    pub(super) fn ints(&mut self, values: &[i64]) {
        self.word(values.len() as u64);
        values.iter().for_each(|&value| self.int(value));
    }

    /// A real, bit for bit. Processors make different numbers that are none.
    pub(super) fn real(&mut self, value: f64) {
        self.word(if value.is_nan() { f64::NAN.to_bits() } else { value.to_bits() });
    }

    pub(super) fn reals(&mut self, values: &[f64]) {
        self.word(values.len() as u64);
        values.iter().for_each(|&value| self.real(value));
    }

    pub(super) fn bytes(&mut self, bytes: &[u8]) {
        self.word(bytes.len() as u64);
        for chunk in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.word(u64::from_le_bytes(word));
        }
    }

    /// Bytes or none.
    pub(super) fn text(&mut self, text: Option<&[u8]>) {
        self.word(u64::from(text.is_some()));
        if let Some(text) = text {
            self.bytes(text);
        }
    }

    /// Any of the values that the ports return.
    pub(super) fn add(&mut self, value: impl Answer) {
        value.add_to(self);
    }

    pub(super) fn count(&self) -> usize {
        self.count
    }
}

/// A value that can be part of what a script answered.
pub(super) trait Answer {
    fn add_to(self, digest: &mut Digest);
}

macro_rules! answer_as_int {
    ($($kind:ty),*) => {
        $(impl Answer for $kind {
            fn add_to(self, digest: &mut Digest) {
                digest.int(self as i64);
            }
        })*
    };
}
answer_as_int!(bool, i32, i64, isize, usize);

impl Answer for &[u8] {
    fn add_to(self, digest: &mut Digest) {
        digest.bytes(self);
    }
}

impl Answer for Option<&[u8]> {
    fn add_to(self, digest: &mut Digest) {
        digest.text(self);
    }
}

impl<A: Answer, B: Answer, C: Answer> Answer for (A, B, C) {
    fn add_to(self, digest: &mut Digest) {
        self.0.add_to(digest);
        self.1.add_to(digest);
        self.2.add_to(digest);
    }
}

/// The expectations of one test. Every script is checked before the test fails, so that a
/// run on another processor or compiler shows all that differ there.
pub(super) struct Recorded {
    name: &'static str,
    expected: BTreeMap<String, (String, usize)>,
    recording: Option<Vec<String>>,
    /// Scripts that share a line, and those of the line that is being made.
    group: usize,
    open: Option<(String, usize, Digest)>,
    checked: usize,
    values: usize,
    wrong: Vec<String>,
    /// Put back for the tests that show real windows.
    platform: Arc<dyn Platform>,
}

impl Recorded {
    pub(super) fn new(name: &'static str) -> Self {
        let recording = std::env::var_os("NOTEX_RECORD_EXPECTATIONS").map(|_| Vec::new());
        let mut expected = BTreeMap::new();
        if recording.is_none() {
            let path = Self::path(name);
            let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            for line in text.lines().filter(|line| !line.is_empty()) {
                let mut fields = line.rsplitn(3, ' ');
                let (hash, count, key) = (fields.next().unwrap(), fields.next().unwrap(), fields.next().unwrap());
                expected.insert(key.to_owned(), (hash.to_owned(), count.parse().unwrap()));
            }
        }
        Self { name, expected, recording, group: 1, open: None, checked: 0, values: 0, wrong: Vec::new(), platform: platform() }
    }

    fn path(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/engine/expected").join(format!("{name}.txt"))
    }

    /// For thousands of small scripts: one line for every `group` of them, with the name of
    /// the first.
    pub(super) fn in_groups(name: &'static str, group: usize) -> Self {
        let mut recorded = Self::new(name);
        recorded.group = group;
        recorded
    }

    /// Compares a script with what is recorded for it. Returns the number of values.
    pub(super) fn check(&mut self, key: &str, digest: &Digest) -> usize {
        self.checked += 1;
        self.values += digest.count;
        let (_, scripts, all) = self.open.get_or_insert_with(|| (key.to_owned(), 0, Digest { hash: digest.hash, count: 0 }));
        if *scripts > 0 {
            all.word(digest.hash);
            all.count -= 1;
        }
        all.count += digest.count;
        *scripts += 1;
        if *scripts == self.group {
            self.close_group();
        }
        digest.count
    }

    /// How many scripts were checked.
    pub(super) fn scripts(&self) -> usize {
        self.checked
    }

    fn close_group(&mut self) {
        let Some((key, _, Digest { hash, count })) = self.open.take() else { return };
        let hash = format!("{hash:016x}");
        if let Some(lines) = &mut self.recording {
            lines.push(format!("{key} {count} {hash}"));
        } else {
            match self.expected.remove(&key) {
                Some((expected, values)) if expected == hash && values == count => {}
                Some((_, values)) => self.wrong.push(format!("{key}: {count} values, the original gave {values}")),
                None => self.wrong.push(format!("{key}: not recorded")),
            }
        }
    }

    pub(super) fn check_reals(&mut self, key: &str, values: &[f64]) -> usize {
        let mut digest = Digest::default();
        digest.reals(values);
        self.check(key, &digest)
    }

    /// Writes the recording, or fails with everything that differed.
    pub(super) fn finish(mut self) {
        self.close_group();
        if let Some(lines) = &self.recording {
            std::fs::write(Self::path(self.name), lines.join("\n") + "\n").unwrap();
            return;
        }
        self.wrong.extend(self.expected.keys().map(|key| format!("{key}: recorded but not run")));
        eprintln!("{}: {} scripts with {} values as recorded", self.name, self.checked, self.values);
        let shown = self.wrong.len().min(100);
        assert!(self.wrong.is_empty(), "{}: {} of {} differ from the original:\n{}", self.name, self.wrong.len(), self.checked, self.wrong[..shown].join("\n"));
    }
}

impl Drop for Recorded {
    fn drop(&mut self) {
        set_platform(self.platform.clone());
        set_clock(None);
    }
}
