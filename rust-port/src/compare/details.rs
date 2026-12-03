use std::{
    collections::HashMap,
    io,
    ops::Range,
    time::{Duration, Instant},
};

use similar::{Algorithm, DiffOp, DiffTag, capture_diff_slices_deadline};

const LINE_SIMILARITY_PERCENT: usize = 60;

pub(super) struct Details {
    pub ops: Vec<DiffOp>,
    pub moves: [Vec<(usize, usize)>; 2],
    pub modified: [Vec<usize>; 2],
    pub inline: [Vec<Range<usize>>; 2],
}

pub(super) fn diff(algorithm: Algorithm, old: &[u8], new: &[u8]) -> io::Result<Details> {
    let lines = [lines(old), lines(new)];
    let deadline = Instant::now() + Duration::from_secs(3);
    let ops = capture_diff_slices_deadline(algorithm, &lines[0], &lines[1], Some(deadline));
    if Instant::now() >= deadline {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "Comparison timed out",
        ));
    }

    let [old_moves, new_moves] = [0, 1].map(|side| unique_changed_lines(&lines[side], &ops, side));
    let mut moves = [Vec::new(), Vec::new()];
    for (text, from) in old_moves {
        if let Some(&to) = new_moves.get(text)
            && from != to
        {
            moves[0].push((from, to));
            moves[1].push((to, from));
        }
    }
    for side in &mut moves {
        side.sort_unstable();
    }
    let mut details = Details {
        ops,
        moves,
        modified: Default::default(),
        inline: Default::default(),
    };
    line_changes(&mut details, &lines);
    Ok(details)
}

fn unique_changed_lines<'a>(
    lines: &[&'a [u8]],
    ops: &[DiffOp],
    side: usize,
) -> HashMap<&'a [u8], usize> {
    let mut candidates = HashMap::new();
    for op in ops.iter().filter(|op| op.tag() != DiffTag::Equal) {
        for row in range(op, side) {
            let text = body(lines[row]);
            if !text.iter().all(u8::is_ascii_whitespace) {
                candidates.insert(text, row);
            }
        }
    }
    for (row, text) in lines.iter().enumerate() {
        let text = body(text);
        if candidates
            .get(text)
            .is_some_and(|&candidate| candidate != row)
        {
            candidates.remove(text);
        }
    }
    candidates
}

fn line_changes(details: &mut Details, lines: &[Vec<&[u8]>; 2]) {
    let starts = lines.each_ref().map(|lines| {
        lines
            .iter()
            .scan(0, |offset, line| {
                let start = *offset;
                *offset += line.len();
                Some(start)
            })
            .collect::<Vec<_>>()
    });
    let deadline = Instant::now() + Duration::from_millis(800);
    for op in details.ops.iter().filter(|op| op.tag() == DiffTag::Replace) {
        for (old, new) in op.old_range().zip(op.new_range()) {
            let rows = [old, new];
            if (0..2).any(|side| {
                details.moves[side]
                    .binary_search_by_key(&rows[side], |entry| entry.0)
                    .is_ok()
            }) {
                continue;
            }
            let Some(changes) = paired_changes(body(lines[0][old]), body(lines[1][new]), deadline)
            else {
                continue;
            };
            for (side, changes) in changes.into_iter().enumerate() {
                details.modified[side].push(rows[side]);
                let start = starts[side][rows[side]];
                for change in changes {
                    details.inline[side].push(start + change.start..start + change.end);
                }
            }
        }
    }
}

fn paired_changes(old: &[u8], new: &[u8], deadline: Instant) -> Option<[Vec<Range<usize>>; 2]> {
    const MAX_LINE_BYTES: usize = 4096;
    if old == new {
        return Some(Default::default());
    }
    let [Ok(old_text), Ok(new_text)] = [old, new].map(std::str::from_utf8) else {
        return None;
    };
    // Bound detailed matching while still recognizing ordinary edits to long lines.
    if old.len().max(new.len()) > MAX_LINE_BYTES || Instant::now() >= deadline {
        return similar_edges(old_text, new_text).then(Default::default);
    }
    let [old_chars, new_chars] = [old_text, new_text].map(|text| text.chars().collect::<Vec<_>>());
    let char_ops =
        capture_diff_slices_deadline(Algorithm::Myers, &old_chars, &new_chars, Some(deadline));
    if Instant::now() >= deadline {
        return similar_edges(old_text, new_text).then(Default::default);
    }
    // Indentation and spacing alone must not pair unrelated lines.
    let total = old_chars
        .iter()
        .chain(&new_chars)
        .filter(|ch| !ch.is_whitespace())
        .count();
    let shared: usize = char_ops
        .iter()
        .filter(|op| op.tag() == DiffTag::Equal)
        .map(|op| {
            old_chars[op.old_range()]
                .iter()
                .filter(|ch| !ch.is_whitespace())
                .count()
        })
        .sum();
    if shared * 200 < total * LINE_SIMILARITY_PERCENT {
        return None;
    }
    let offsets = [old_text, new_text].map(|text| {
        text.char_indices()
            .map(|(offset, _)| offset)
            .chain([text.len()])
            .collect::<Vec<_>>()
    });
    let mut changes = [Vec::new(), Vec::new()];
    for op in char_ops.iter().filter(|op| op.tag() != DiffTag::Equal) {
        for side in 0..2 {
            let chars = range(op, side);
            if !chars.is_empty() {
                changes[side].push(offsets[side][chars.start]..offsets[side][chars.end]);
            }
        }
    }
    Some(changes)
}

fn similar_edges(old: &str, new: &str) -> bool {
    let old = old.chars().filter(|ch| !ch.is_whitespace());
    let new = new.chars().filter(|ch| !ch.is_whitespace());
    let lengths = [old.clone().count(), new.clone().count()];
    let prefix = old
        .clone()
        .zip(new.clone())
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = old
        .rev()
        .zip(new.rev())
        .take(lengths[0].min(lengths[1]) - prefix)
        .take_while(|(a, b)| a == b)
        .count();
    (prefix + suffix) * 200 >= (lengths[0] + lengths[1]) * LINE_SIMILARITY_PERCENT
}

pub(super) fn range(op: &DiffOp, side: usize) -> Range<usize> {
    if side == 0 {
        op.old_range()
    } else {
        op.new_range()
    }
}

fn body(line: &[u8]) -> &[u8] {
    line.strip_suffix(b"\r\n")
        .or_else(|| line.strip_suffix(b"\n"))
        .or_else(|| line.strip_suffix(b"\r"))
        .unwrap_or(line)
}

// Preserve terminators, including a missing final newline. Recognize lone CR
// as a line break just as Scintilla does for legacy files.
fn lines(bytes: &[u8]) -> Vec<&[u8]> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        index += 1;
        if matches!(byte, b'\n' | b'\r') {
            if byte == b'\r' && bytes.get(index) == Some(&b'\n') {
                index += 1;
            }
            lines.push(&bytes[start..index]);
            start = index;
        }
    }
    if start < bytes.len() {
        lines.push(&bytes[start..]);
    }
    lines
}
