mod alignment;
mod details;
mod leading;

pub(crate) use leading::{
    SCROLL_MESSAGE, padding as leading_padding, request_scroll, scroll_range, set_viewport,
};

use std::{
    io,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

use similar::{Algorithm, DiffTag};
use windows_sys::{
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::*},
    core::w,
};

use crate::{editor::Editor, ui_text::tr, workbench::rgb};
use alignment::Alignment;
use details::Details;

pub const FIRST: u16 = 44400;
pub const ALGORITHMS: [(u16, Algorithm, &str, *const u16); 3] = [
    (44401, Algorithm::Myers, "Myers", w!("Compare using &Myers")),
    (
        44402,
        Algorithm::Patience,
        "Patience",
        w!("Compare using &Patience"),
    ),
    (
        44403,
        Algorithm::Histogram,
        "Histogram",
        w!("Compare using &Histogram"),
    ),
];
pub const PREVIOUS: u16 = 44404;
pub const NEXT: u16 = 44405;
pub const CLEAR: u16 = 44406;
pub const TIMER: usize = 9;
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_LINES: usize = 100_000;

const TRACKING: *const u16 = w!("notex.CompareTracking");
const EDITED: *const u16 = w!("notex.CompareEdited");
const DELAY: u32 = 50;
const SCI_MARKERDEFINE: u32 = 2040;
const SCI_MARKERSETBACK: u32 = 2042;
const SCI_MARKERADD: u32 = 2043;
const SCI_MARKERDELETEALL: u32 = 2045;
const SCI_MARKERSETALPHA: u32 = 2476;
const SCI_MARKERSETLAYER: u32 = 2735;
const SCI_GETLINECOUNT: u32 = 2154;
const SCI_GETFIRSTVISIBLELINE: u32 = 2152;
const SCI_VISIBLEFROMDOCLINE: u32 = 2220;
const SCI_DOCLINEFROMVISIBLE: u32 = 2221;
const SCI_ENSUREVISIBLE: u32 = 2232;
const SCI_SETFIRSTVISIBLELINE: u32 = 2613;
const SCI_GETLENGTH: u32 = 2006;
const SCI_INDICSETSTYLE: u32 = 2080;
const SCI_INDICSETFORE: u32 = 2082;
const SCI_INDICSETUNDER: u32 = 2510;
const SCI_INDICSETALPHA: u32 = 2523;
const SCI_INDICSETOUTLINEALPHA: u32 = 2558;
const SCI_SETINDICATORCURRENT: u32 = 2500;
const SCI_GETINDICATORCURRENT: u32 = 2501;
const SCI_SETINDICATORVALUE: u32 = 2502;
const SCI_GETINDICATORVALUE: u32 = 2503;
const SCI_INDICATORFILLRANGE: u32 = 2504;
const SCI_INDICATORCLEARRANGE: u32 = 2505;
const SC_MARK_BACKGROUND: isize = 22;
const SC_LAYER_UNDER_TEXT: isize = 1;
const INDIC_FULLBOX: isize = 16;
// The original ABI allocates markers 1–15 to plugins, 20 to bookmarks,
// and 21–31 to change history and folding.
const REMOVED: usize = 16;
const ADDED: usize = 17;
const MODIFIED: usize = 18;
const MOVED: usize = 19;
// Separate from the plugin allocation range and built-in search indicators.
// Host-reserved slot, outside plugin allocations (9..21), tag highlighting
// (26/27), search (28..31), IME (32..35) and change history (36..43).
const INLINE: usize = 25;

#[derive(Default)]
pub struct Compare {
    pub first: Option<usize>,
    pub session: Option<Session>,
    job: Option<Receiver<io::Result<Details>>>,
}

pub struct Session {
    pub algorithm: Algorithm,
    state: State,
}

enum State {
    Working,
    Ready(Box<ResultLines>),
    Edited,
    Failed,
}

struct ResultLines {
    details: Details,
    alignment: Alignment,
    hunks: Vec<usize>,
    current: usize,
}

pub fn text_edited(owner: HWND) {
    unsafe {
        if !GetPropW(owner, TRACKING).is_null() && GetPropW(owner, EDITED).is_null() {
            SetPropW(owner, EDITED, 1 as _);
            SetTimer(owner, TIMER, DELAY, None);
        }
    }
}

pub fn clear_tracking(owner: HWND) {
    unsafe {
        RemovePropW(owner, TRACKING);
        RemovePropW(owner, EDITED);
    }
}

impl Compare {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub fn start(
        &mut self,
        owner: HWND,
        algorithm: Algorithm,
        [old, new]: [Vec<u8>; 2],
    ) -> io::Result<()> {
        let (sender, receiver) = mpsc::channel();
        thread::Builder::new()
            .name("notex-compare".into())
            .spawn(move || {
                let _ = sender.send(details::diff(algorithm, &old, &new));
            })?;
        self.job = Some(receiver);
        self.session = Some(Session {
            algorithm,
            state: State::Working,
        });
        self.first = None;
        unsafe {
            SetPropW(owner, TRACKING, 1 as _);
            SetTimer(owner, TIMER, DELAY, None);
        }
        Ok(())
    }

    pub fn clear(&mut self, owner: HWND, editors: [HWND; 2]) {
        self.job = None;
        unsafe { KillTimer(owner, TIMER) };
        if let Some(session) = self.session.take() {
            if let State::Ready(result) = session.state {
                result.clear(editors);
            }
            clear_tracking(owner);
        }
    }

    pub fn poll(&mut self, owner: HWND, editors: [&Editor; 2]) -> io::Result<bool> {
        let mut updated = false;
        if !unsafe { RemovePropW(owner, EDITED) }.is_null()
            && let Some(session) = &mut self.session
        {
            if let State::Ready(result) = &session.state {
                result.clear(editors.map(Editor::hwnd));
            }
            clear_tracking(owner);
            session.state = State::Edited;
            updated = true;
        }
        if let Some(job) = &self.job {
            let result = match job.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return Ok(updated),
                Err(TryRecvError::Disconnected) => Err(io::Error::other("Comparison stopped")),
            };
            self.job = None;
            unsafe { KillTimer(owner, TIMER) };
            if let Some(session) = &mut self.session
                && matches!(session.state, State::Working)
            {
                session.state = State::Failed;
                let result = ResultLines::new(result?, editors.map(Editor::hwnd));
                result.jump(editors);
                session.state = State::Ready(Box::new(result));
                return Ok(true);
            }
        }
        unsafe { KillTimer(owner, TIMER) };
        Ok(updated)
    }

    pub fn status(&self, side: usize, row: usize) -> String {
        if self.first.is_some() {
            return tr("Compare: select second file").into_owned();
        }
        let Some(session) = &self.session else {
            return String::new();
        };
        let name = ALGORITHMS
            .iter()
            .find_map(|(_, algorithm, name, _)| (*algorithm == session.algorithm).then_some(*name))
            .expect("compare algorithm is selectable");
        let state = match &session.state {
            State::Working => "Comparing…".to_owned(),
            State::Edited => "Recompare".to_owned(),
            State::Failed => "Failed".to_owned(),
            State::Ready(result) if result.hunks.is_empty() => "Identical".to_owned(),
            State::Ready(result) => {
                if let Some(other) = result.moved_line(side, row) {
                    let (old, new) = if side == 0 {
                        (row, other)
                    } else {
                        (other, row)
                    };
                    return tr(&format!("Moved {} → {}", old + 1, new + 1)).into_owned();
                }
                format!("{}/{}", result.current + 1, result.hunks.len())
            }
        };
        format!("{name}: {}", tr(&state))
    }

    pub fn navigate(&mut self, next: bool, editors: [&Editor; 2]) -> bool {
        if let Some(Session {
            state: State::Ready(result),
            ..
        }) = &mut self.session
            && !result.hunks.is_empty()
        {
            let count = result.hunks.len();
            result.current = (result.current + if next { 1 } else { count - 1 }) % count;
            result.jump(editors);
            return true;
        }
        false
    }

    pub fn sync_scroll(&self, source: usize, editors: [HWND; 2], scroll: bool) -> bool {
        let Some(Session {
            state: State::Ready(result),
            ..
        }) = &self.session
        else {
            return false;
        };
        if scroll {
            let [from, to] = [editors[source], editors[1 - source]];
            let top = send(from, SCI_GETFIRSTVISIBLELINE, 0, 0).max(0) as usize;
            let visible =
                if let Some(row) = result.alignment.matching_display_row(source, top, editors) {
                    row as isize
                } else {
                    let line = send(from, SCI_DOCLINEFROMVISIBLE, top, 0).max(0) as usize;
                    let matched = result.matching_line(source, line).min(last_line(to));
                    send(to, SCI_VISIBLEFROMDOCLINE, matched, 0)
                };
            if visible >= 0 && visible != send(to, SCI_GETFIRSTVISIBLELINE, 0, 0) {
                send(to, SCI_SETFIRSTVISIBLELINE, visible as usize, 0);
            }
        }
        true
    }

    pub fn scroll_to(&self, row: usize, editors: [HWND; 2]) {
        if let Some(Session {
            state: State::Ready(result),
            ..
        }) = &self.session
        {
            result.alignment.set_top(row, editors);
        }
    }
}

impl ResultLines {
    fn new(details: Details, editors: [HWND; 2]) -> Self {
        let hunks = details
            .ops
            .iter()
            .enumerate()
            .filter_map(|(index, op)| (op.tag() != DiffTag::Equal).then_some(index))
            .collect();
        let alignment = Alignment::apply(&details, editors);
        let result = Self {
            details,
            alignment,
            hunks,
            current: 0,
        };
        result.mark(editors);
        result
    }

    fn moved_line(&self, side: usize, row: usize) -> Option<usize> {
        let moves = &self.details.moves[side];
        moves
            .binary_search_by_key(&row, |entry| entry.0)
            .ok()
            .map(|index| moves[index].1)
    }

    fn mark(&self, editors: [HWND; 2]) {
        for &index in &self.hunks {
            let op = self.details.ops[index];
            for (side, editor) in editors.into_iter().enumerate() {
                for line in details::range(&op, side) {
                    let marker = if self.moved_line(side, line).is_some() {
                        MOVED
                    } else if self.details.modified[side].binary_search(&line).is_ok() {
                        MODIFIED
                    } else if side == 0 {
                        REMOVED
                    } else {
                        ADDED
                    };
                    send(editor, SCI_MARKERADD, line, marker as isize);
                }
            }
        }
        for (editor, ranges) in editors.into_iter().zip(&self.details.inline) {
            with_inline_indicator(editor, || {
                for range in ranges {
                    send(
                        editor,
                        SCI_INDICATORFILLRANGE,
                        range.start,
                        range.len() as isize,
                    );
                }
            });
        }
    }

    fn clear(&self, editors: [HWND; 2]) {
        self.alignment.clear(editors);
        for editor in editors {
            for marker in [REMOVED, ADDED, MODIFIED, MOVED] {
                send(editor, SCI_MARKERDELETEALL, marker, 0);
            }
            with_inline_indicator(editor, || {
                send(
                    editor,
                    SCI_INDICATORCLEARRANGE,
                    0,
                    send(editor, SCI_GETLENGTH, 0, 0),
                );
            });
        }
    }

    fn jump(&self, editors: [&Editor; 2]) {
        if let Some(&index) = self.hunks.get(self.current) {
            let op = self.details.ops[index];
            for (editor, row) in editors
                .into_iter()
                .zip([op.old_range().start, op.new_range().start])
            {
                let row = row.min(last_line(editor.hwnd()));
                send(editor.hwnd(), SCI_ENSUREVISIBLE, row, 0);
                editor.go_to_startup_line(row, None);
            }
        }
    }

    fn matching_line(&self, side: usize, line: usize) -> usize {
        let range = |op: &similar::DiffOp| details::range(op, side);
        let target = |op: &similar::DiffOp| details::range(op, 1 - side);
        let index = self.details.ops.partition_point(|op| range(op).end <= line);
        self.details.ops.get(index).map_or_else(
            || self.details.ops.last().map_or(0, |op| target(op).end),
            |op| {
                let target = target(op);
                target.start + (line - range(op).start).min(target.len().saturating_sub(1))
            },
        )
    }
}

pub fn appearance(editors: [HWND; 2], dark: bool) {
    let colors = if dark {
        [0xff667a, 0x4fcb86, 0xf3b54e, 0x70a9ff]
    } else {
        [0xe14158, 0x24a160, 0xe79413, 0x4484dc]
    };
    for (side, editor) in editors.into_iter().enumerate() {
        for (marker, color) in [REMOVED, ADDED, MODIFIED, MOVED].into_iter().zip(colors) {
            send(editor, SCI_MARKERDEFINE, marker, SC_MARK_BACKGROUND);
            send(editor, SCI_MARKERSETBACK, marker, rgb(color) as isize);
            send(editor, SCI_MARKERSETALPHA, marker, 68);
            send(editor, SCI_MARKERSETLAYER, marker, SC_LAYER_UNDER_TEXT);
        }
        send(editor, SCI_INDICSETSTYLE, INLINE, INDIC_FULLBOX);
        send(editor, SCI_INDICSETFORE, INLINE, rgb(colors[side]) as isize);
        send(editor, SCI_INDICSETUNDER, INLINE, 1);
        send(
            editor,
            SCI_INDICSETALPHA,
            INLINE,
            if dark { 114 } else { 92 },
        );
        send(editor, SCI_INDICSETOUTLINEALPHA, INLINE, 140);
    }
}

fn with_inline_indicator(editor: HWND, action: impl FnOnce()) {
    let previous = send(editor, SCI_GETINDICATORCURRENT, 0, 0);
    let value = send(editor, SCI_GETINDICATORVALUE, 0, 0);
    send(editor, SCI_SETINDICATORCURRENT, INLINE, 0);
    send(editor, SCI_SETINDICATORVALUE, 1, 0);
    action();
    send(editor, SCI_SETINDICATORCURRENT, previous as usize, 0);
    send(editor, SCI_SETINDICATORVALUE, value as usize, 0);
}

fn last_line(editor: HWND) -> usize {
    send(editor, SCI_GETLINECOUNT, 0, 0)
        .saturating_sub(1)
        .max(0) as usize
}

fn send(editor: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(editor, message, wparam, lparam) }
}
