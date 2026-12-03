use std::cmp::Ordering;
use std::collections::HashSet;
use std::ffi::{CStr, c_void};
use std::io;
use std::ops::{Range, RangeInclusive};
use std::ptr::{null, null_mut};
use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Globalization::{
    LCMAP_SORTKEY, LCMapStringEx, LINGUISTIC_IGNORECASE, MultiByteToWideChar,
    NORM_LINGUISTIC_CASING, SORT_DIGITSASNUMBERS,
};
use windows_sys::Win32::UI::Controls::IsCharLowerW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CharLowerW, CharUpperW, IsCharAlphaNumericW, IsCharAlphaW, SendMessageW,
};

// Use the original IDM_EDIT values so menu commands and plugin commands share
// one dispatcher.
pub const LINE_COMMANDS: &[(u16, &str)] = &[
    (42010, "Duplicate Current Line"),
    (42011, "Transpose Current Line"),
    (42014, "Move Selected Lines Up"),
    (42015, "Move Selected Lines Down"),
    (42012, "Split Lines"),
    (42013, "Join Lines"),
    (42055, "Remove Empty Lines"),
    (42056, "Remove Empty Lines (Including Whitespace)"),
    (42057, "Insert Blank Line Above"),
    (42058, "Insert Blank Line Below"),
    (42077, "Remove Consecutive Duplicate Lines"),
    (42079, "Remove Duplicate Lines"),
];
pub const CASE_COMMANDS: &[(u16, &str)] = &[
    (42016, "UPPERCASE"),
    (42017, "lowercase"),
    (42067, "Proper Case"),
    (42068, "Proper Case (Blend)"),
    (42069, "Sentence case"),
    (42070, "Sentence case (Blend)"),
    (42071, "Invert Case"),
    (42072, "Random Case"),
];
pub const WHITESPACE_COMMANDS: &[(u16, &str)] = &[
    (42008, "Increase Line Indent"),
    (42009, "Decrease Line Indent"),
    (42024, "Trim Trailing Space"),
    (42042, "Trim Leading Space"),
    (42043, "Trim Leading and Trailing Space"),
    (42044, "EOL to Space"),
    (42045, "Trim and Join Lines"),
    (42046, "Tab to Space"),
    (42053, "Space to Tab (Leading)"),
    (42054, "Space to Tab (All)"),
];
pub const SORT_COMMANDS: &[(u16, &str)] = &[
    (42059, "Lexicographic Ascending"),
    (42060, "Lexicographic Descending"),
    (42080, "Lexicographic Ascending (Ignore Case)"),
    (42081, "Lexicographic Descending (Ignore Case)"),
    (42061, "Integer Ascending"),
    (42062, "Integer Descending"),
    (42063, "Decimal Comma Ascending"),
    (42064, "Decimal Comma Descending"),
    (42065, "Decimal Dot Ascending"),
    (42066, "Decimal Dot Descending"),
    (42100, "Locale Ascending"),
    (42101, "Locale Descending"),
    (42104, "Line Length Ascending"),
    (42105, "Line Length Descending"),
    (42083, "Reverse Line Order"),
    (42078, "Randomize Lines"),
];
pub const REDACT_SELECTION: u16 = 42106;

const SCI_INSERTTEXT: u32 = 2003;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_GETANCHOR: u32 = 2009;
const SCI_GOTOPOS: u32 = 2025;
const SCI_GETENDSTYLED: u32 = 2028;
const SCI_SETCURRENTPOS: u32 = 2141;
const SCI_SETANCHOR: u32 = 2026;
const SCI_GETEOLMODE: u32 = 2030;
const SCI_GETTEXTRANGEFULL: u32 = 2039;
const SCI_BEGINUNDOACTION: u32 = 2078;
const SCI_ENDUNDOACTION: u32 = 2079;
const SCI_GETTABWIDTH: u32 = 2121;
const SCI_SETLINEINDENTATION: u32 = 2126;
const SCI_GETLINEINDENTATION: u32 = 2127;
const SCI_GETLINEINDENTPOSITION: u32 = 2128;
const SCI_GETLINEENDPOSITION: u32 = 2136;
const SCI_GETCODEPAGE: u32 = 2137;
const SCI_GETREADONLY: u32 = 2140;
const SCI_SETSELECTIONSTART: u32 = 2142;
const SCI_SETSELECTIONEND: u32 = 2144;
const SCI_GETSELECTIONSTART: u32 = 2143;
const SCI_GETSELECTIONEND: u32 = 2145;
const SCI_GETLINECOUNT: u32 = 2154;
const SCI_SETSEL: u32 = 2160;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_POSITIONFROMLINE: u32 = 2167;
const SCI_CLEAR: u32 = 2180;
const SCI_GETTEXTLENGTH: u32 = 2183;
const SCI_GETTARGETEND: u32 = 2193;
const SCI_REPLACETARGET: u32 = 2194;
const SCI_REPLACETARGETRE: u32 = 2195;
const SCI_SEARCHINTARGET: u32 = 2197;
const SCI_SETSEARCHFLAGS: u32 = 2198;
const SCI_GETFOLDLEVEL: u32 = 2223;
const SCI_GETFOLDPARENT: u32 = 2225;
const SCI_GETFOLDEXPANDED: u32 = 2230;
const SCI_TOGGLEFOLD: u32 = 2231;
const SCI_COLOURISE: u32 = 4003;
const SC_FOLDLEVELHEADERFLAG: usize = 0x2000;
const SCI_APPENDTEXT: u32 = 2282;
const SCI_REPLACETARGETMINIMAL: u32 = 2779;
const SCI_TEXTWIDTH: u32 = 2276;
const SCI_LINESJOIN: u32 = 2288;
const SCI_LINESSPLIT: u32 = 2289;
const SCI_TAB: u32 = 2327;
const SCI_BACKTAB: u32 = 2328;
const SCI_LINETRANSPOSE: u32 = 2339;
const SCI_LINELENGTH: u32 = 2350;
const SCI_GETEDGECOLUMN: u32 = 2360;
const SCI_GETEDGEMODE: u32 = 2362;
const SCI_SETSTATUS: u32 = 2382;
const SCI_GETSTATUS: u32 = 2383;
const SCI_LINEDUPLICATE: u32 = 2404;
const SCI_GETSELECTIONMODE: u32 = 2423;
const SCI_SETEMPTYSELECTION: u32 = 2556;
const SCI_SCROLLRANGE: u32 = 2569;
const SCI_GETSELECTIONS: u32 = 2570;
const SCI_SETSELECTION: u32 = 2572;
const SCI_SETSELECTIONNCARET: u32 = 2576;
const SCI_GETSELECTIONNCARET: u32 = 2577;
const SCI_SETSELECTIONNANCHOR: u32 = 2578;
const SCI_GETSELECTIONNANCHOR: u32 = 2579;
const SCI_SETSELECTIONNCARETVIRTUALSPACE: u32 = 2580;
const SCI_GETSELECTIONNCARETVIRTUALSPACE: u32 = 2581;
const SCI_SETSELECTIONNANCHORVIRTUALSPACE: u32 = 2582;
const SCI_GETSELECTIONNANCHORVIRTUALSPACE: u32 = 2583;
const SCI_GETSELECTIONNSTART: u32 = 2585;
const SCI_GETSELECTIONNEND: u32 = 2587;
const SCI_SETRECTANGULARSELECTIONCARET: u32 = 2588;
const SCI_GETRECTANGULARSELECTIONCARET: u32 = 2589;
const SCI_SETRECTANGULARSELECTIONANCHOR: u32 = 2590;
const SCI_GETRECTANGULARSELECTIONANCHOR: u32 = 2591;
const SCI_SETRECTANGULARSELECTIONCARETVIRTUALSPACE: u32 = 2592;
const SCI_GETRECTANGULARSELECTIONCARETVIRTUALSPACE: u32 = 2593;
const SCI_SETRECTANGULARSELECTIONANCHORVIRTUALSPACE: u32 = 2594;
const SCI_GETRECTANGULARSELECTIONANCHORVIRTUALSPACE: u32 = 2595;
const SCI_MOVESELECTEDLINESUP: u32 = 2620;
const SCI_MOVESELECTEDLINESDOWN: u32 = 2621;
const SCI_DELETERANGE: u32 = 2645;
const SCI_GETSELECTIONEMPTY: u32 = 2650;
const SCI_SETTARGETRANGE: u32 = 2686;

pub fn is_command(id: u16) -> bool {
    id == 42006
        || id == REDACT_SELECTION
        || [
            LINE_COMMANDS,
            CASE_COMMANDS,
            WHITESPACE_COMMANDS,
            SORT_COMMANDS,
        ]
        .into_iter()
        .flatten()
        .any(|&(command, _)| command == id)
}

pub fn command(
    id: u16,
    editor: HWND,
    legacy_encoding: bool,
    last_edge: Option<usize>,
) -> io::Result<bool> {
    if !is_command(id) {
        return Ok(false);
    }
    let editor = Control(editor);
    if editor.0.is_null() || editor.get(SCI_GETREADONLY, 0) != 0 {
        return Ok(true);
    }
    let _undo = UndoGroup::new(editor);
    match id {
        42006 => editor.simple(SCI_CLEAR),
        42008 | 42009 => editor.indent(id == 42008),
        42010 => editor.simple(SCI_LINEDUPLICATE),
        42011 => editor.simple(SCI_LINETRANSPOSE),
        42012 | 42013 => editor.split_or_join(id == 42012, last_edge),
        42014 => editor.simple(SCI_MOVESELECTEDLINESUP),
        42015 => {
            editor.simple(SCI_MOVESELECTEDLINESDOWN);
            let range = editor.selection();
            editor.send(SCI_SCROLLRANGE, range.end, range.start as isize);
        }
        42016 | 42017 | 42067..=42072 => editor.convert_case(id)?,
        42024 | 42042 | 42043 => editor.trim_whitespace(id)?,
        42046 | 42053 | 42054 => editor.convert_tabs_in_scope(id)?,
        42044 => editor.join_selection(),
        42045 => {
            let whole_document = editor.get(SCI_GETANCHOR, 0) == editor.get(SCI_GETCURRENTPOS, 0);
            editor.trim_whitespace(42043)?;
            if whole_document || editor.get(SCI_GETANCHOR, 0) != editor.get(SCI_GETCURRENTPOS, 0) {
                editor.join_selection();
            }
        }
        42055 | 42056 => editor.remove_empty_lines(id == 42056)?,
        42079 => editor.remove_duplicate_lines()?,
        42077 => editor.remove_consecutive_duplicates()?,
        42057 | 42058 => editor.insert_blank(id == 42057),
        42100 | 42101 => editor.sort_locale(id == 42101)?,
        REDACT_SELECTION => {
            let bullet = unsafe { GetKeyState(i32::from(VK_SHIFT)) } < 0;
            let mask = match (legacy_encoding, bullet) {
                (true, false) => '#',
                (true, true) => '.',
                (false, false) => '█',
                (false, true) => '●',
            };
            editor.redact(mask)?;
        }
        _ => editor.sort_lines(id)?,
    }
    Ok(true)
}

#[derive(Clone, Copy)]
struct Control(HWND);

struct UndoGroup(Control);

impl UndoGroup {
    fn new(editor: Control) -> Self {
        editor.simple(SCI_BEGINUNDOACTION);
        Self(editor)
    }
}

impl Drop for UndoGroup {
    fn drop(&mut self) {
        self.0.simple(SCI_ENDUNDOACTION);
    }
}

#[repr(C)]
struct TextRange {
    start: isize,
    end: isize,
    text: *mut u8,
}

struct Selection {
    anchor: usize,
    caret: usize,
    anchor_space: usize,
    caret_space: usize,
}

struct Change {
    range: Range<usize>,
    bytes: Vec<u8>,
}

struct Lines {
    range: Range<usize>,
    first: usize,
    last: usize,
    selected: bool,
}

struct Line {
    bytes: Vec<u8>,
    eol: Vec<u8>,
}

impl Control {
    fn redact(self, mask: char) -> io::Result<()> {
        let mut ranges = (0..self.get(SCI_GETSELECTIONS, 0))
            .filter_map(|selection| {
                let caret = self.get(SCI_GETSELECTIONNCARET, selection);
                let anchor = self.get(SCI_GETSELECTIONNANCHOR, selection);
                (caret != anchor).then_some(caret.min(anchor)..caret.max(anchor))
            })
            .collect::<Vec<_>>();
        ranges.sort_unstable_by_key(|range| range.start);
        let mut disjoint: Vec<Range<usize>> = Vec::new();
        for range in ranges {
            if let Some(previous) = disjoint.last_mut()
                && range.start < previous.end
            {
                previous.end = previous.end.max(range.end);
            } else {
                disjoint.push(range);
            }
        }
        let changes = disjoint
            .into_iter()
            .map(|range| {
                let text =
                    String::from_utf8(self.read(range.clone())?).map_err(io::Error::other)?;
                let redacted: String = text
                    .chars()
                    .map(|character| {
                        if matches!(character, '\r' | '\n') {
                            character
                        } else {
                            mask
                        }
                    })
                    .collect();
                Ok(Change {
                    range,
                    bytes: redacted.into_bytes(),
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        self.apply(&changes)
    }

    fn send(self, message: u32, wparam: usize, lparam: isize) -> isize {
        unsafe { SendMessageW(self.0, message, wparam, lparam) }
    }

    fn get(self, message: u32, wparam: usize) -> usize {
        self.send(message, wparam, 0).max(0) as usize
    }

    fn simple(self, message: u32) {
        self.send(message, 0, 0);
    }

    fn selection(self) -> Range<usize> {
        self.get(SCI_GETSELECTIONSTART, 0)..self.get(SCI_GETSELECTIONEND, 0)
    }

    fn selection_lines(self, selection: &Range<usize>) -> RangeInclusive<usize> {
        let first = self.get(SCI_LINEFROMPOSITION, selection.start);
        let mut last = self.get(SCI_LINEFROMPOSITION, selection.end);
        if first != last && self.get(SCI_POSITIONFROMLINE, last) == selection.end {
            last -= 1;
        }
        first..=last
    }

    fn line_range(self, first: usize, last: usize, selected: bool) -> Lines {
        let count = self.get(SCI_GETLINECOUNT, 0);
        let start = self.get(SCI_POSITIONFROMLINE, first);
        let end = if last + 1 < count {
            self.get(SCI_POSITIONFROMLINE, last + 1)
        } else {
            self.get(SCI_GETTEXTLENGTH, 0)
        };
        Lines {
            range: start..end,
            first,
            last,
            selected,
        }
    }

    fn lines_in_scope(self) -> Lines {
        let selection = self.selection();
        if selection.is_empty() {
            return self.line_range(0, self.get(SCI_GETLINECOUNT, 0).saturating_sub(1), false);
        }
        let lines = self.selection_lines(&selection);
        self.line_range(*lines.start(), *lines.end(), true)
    }

    fn read(self, range: Range<usize>) -> io::Result<Vec<u8>> {
        let length = range.len();
        let mut text = vec![0; length + 1];
        let mut buffer = TextRange {
            start: range.start as isize,
            end: range.end as isize,
            text: text.as_mut_ptr(),
        };
        if self.send(SCI_GETTEXTRANGEFULL, 0, (&raw mut buffer) as isize) != length as isize {
            return Err(io::Error::other("Could not read the editor selection"));
        }
        text.truncate(length);
        Ok(text)
    }

    fn target(self, range: Range<usize>) {
        self.send(SCI_SETTARGETRANGE, range.start, range.end as isize);
    }

    fn replace(self, range: Range<usize>, bytes: &[u8]) -> io::Result<()> {
        let expected = self.get(SCI_GETTEXTLENGTH, 0) - range.len() + bytes.len();
        self.target(range);
        let data = if bytes.is_empty() {
            c"".as_ptr() as isize
        } else {
            bytes.as_ptr() as isize
        };
        self.simple(SCI_SETSTATUS);
        self.send(SCI_REPLACETARGETMINIMAL, bytes.len(), data);
        if self.get(SCI_GETSTATUS, 0) != 0 || self.get(SCI_GETTEXTLENGTH, 0) != expected {
            return Err(io::Error::other("Could not replace the editor selection"));
        }
        Ok(())
    }

    fn select(self, anchor: usize, caret: usize) {
        self.send(SCI_SETSEL, anchor, caret as isize);
    }

    fn delete(self, range: Range<usize>) -> io::Result<()> {
        let expected = self.get(SCI_GETTEXTLENGTH, 0) - range.len();
        self.simple(SCI_SETSTATUS);
        self.send(SCI_DELETERANGE, range.start, range.len() as isize);
        if self.get(SCI_GETSTATUS, 0) != 0 || self.get(SCI_GETTEXTLENGTH, 0) != expected {
            return Err(io::Error::other("Could not delete duplicate lines"));
        }
        Ok(())
    }

    fn block_selection(self) -> bool {
        matches!(self.get(SCI_GETSELECTIONMODE, 0), 1 | 3)
    }

    fn indent(self, forward: bool) {
        let selection = self.selection();
        let line = self.get(SCI_LINEFROMPOSITION, selection.start);
        if self.get(SCI_GETSELECTIONS, 0) > 1
            || line != self.get(SCI_LINEFROMPOSITION, selection.end)
        {
            self.simple(if forward { SCI_TAB } else { SCI_BACKTAB });
            return;
        }
        let before = self.get(SCI_GETLINEINDENTPOSITION, line);
        let width = self.get(SCI_GETTABWIDTH, 0);
        let current = self.get(SCI_GETLINEINDENTATION, line);
        let new_indent = if forward {
            current + width
        } else {
            current.saturating_sub(width)
        };
        self.send(SCI_SETLINEINDENTATION, line, new_indent as isize);
        let after = self.get(SCI_GETLINEINDENTPOSITION, line);
        let adjust = |position: usize| {
            if position >= before {
                after + (position - before)
            } else {
                position.min(after)
            }
        };
        self.select(adjust(selection.start), adjust(selection.end));
    }

    fn split_or_join(self, split: bool, last_edge: Option<usize>) {
        if split && self.get(SCI_GETSELECTIONS, 0) != 1 {
            return;
        }
        let selection = self.selection();
        let lines = self.selection_lines(&selection);
        if !split && lines.start() == lines.end() {
            return;
        }
        let start = self.get(SCI_POSITIONFROMLINE, *lines.start());
        let end = self.get(SCI_GETLINEENDPOSITION, *lines.end());
        self.select(start, end);
        self.target(start..end);
        if split {
            let edge_mode = self.get(SCI_GETEDGEMODE, 0);
            let pixels = if edge_mode == 0 {
                0
            } else {
                let width = self.send(SCI_TEXTWIDTH, 32, c"P".as_ptr() as isize).max(0) as usize;
                let column = if edge_mode == 3 { last_edge } else { None }
                    .unwrap_or_else(|| self.get(SCI_GETEDGECOLUMN, 0));
                width.saturating_mul(column.saturating_add(1))
            };
            self.send(SCI_LINESSPLIT, pixels, 0);
        } else {
            self.simple(SCI_LINESJOIN);
        }
    }

    fn join_selection(self) {
        if self.block_selection() {
            return;
        }
        let mut range = self.selection();
        if range.is_empty() {
            range = 0..self.get(SCI_GETTEXTLENGTH, 0);
        }
        self.target(range);
        self.simple(SCI_LINESJOIN);
    }

    fn eol(self) -> &'static CStr {
        match self.get(SCI_GETEOLMODE, 0) {
            1 => c"\r",
            2 => c"\n",
            _ => c"\r\n",
        }
    }

    fn insert_blank(self, above: bool) {
        let line = self.get(SCI_LINEFROMPOSITION, self.get(SCI_GETCURRENTPOS, 0));
        let eol = self.eol();
        let length = eol.to_bytes().len();
        if above {
            let position = if line == 0 {
                0
            } else {
                self.get(SCI_POSITIONFROMLINE, line).wrapping_sub(length)
            };
            self.send(SCI_INSERTTEXT, position, eol.as_ptr() as isize);
        } else if line + 1 == self.get(SCI_GETLINECOUNT, 0) {
            self.send(SCI_APPENDTEXT, length, eol.as_ptr() as isize);
        } else {
            let position = self.get(SCI_GETLINEENDPOSITION, line) + length;
            self.send(SCI_INSERTTEXT, position, eol.as_ptr() as isize);
        }
        self.send(
            SCI_SETEMPTYSELECTION,
            self.get(SCI_POSITIONFROMLINE, line + usize::from(!above)),
            0,
        );
    }

    fn convert_case(self, id: u16) -> io::Result<()> {
        let selections: Vec<_> = (0..self.get(SCI_GETSELECTIONS, 0))
            .map(|i| Selection {
                anchor: self.get(SCI_GETSELECTIONNANCHOR, i),
                caret: self.get(SCI_GETSELECTIONNCARET, i),
                anchor_space: self.get(SCI_GETSELECTIONNANCHORVIRTUALSPACE, i),
                caret_space: self.get(SCI_GETSELECTIONNCARETVIRTUALSPACE, i),
            })
            .collect();
        let mut ranges: Vec<_> = selections
            .iter()
            .filter(|selection| selection.anchor != selection.caret)
            .map(|selection| {
                selection.anchor.min(selection.caret)..selection.anchor.max(selection.caret)
            })
            .collect();
        ranges.sort_by_key(|range| (range.start, range.end));
        let mut disjoint = Vec::<Range<usize>>::new();
        for range in ranges {
            if let Some(last) = disjoint.last_mut()
                && range.start < last.end
            {
                last.end = last.end.max(range.end);
            } else {
                disjoint.push(range);
            }
        }
        let mut random = Random::new();
        let mut changes = Vec::new();
        for range in disjoint {
            let old = self.read(range.clone())?;
            let text = utf8(&old)?;
            let bytes = change_case(text, id, &mut random).into_bytes();
            if bytes != old {
                changes.push(Change { range, bytes });
            }
        }
        self.apply(&changes)?;
        if changes.is_empty() {
            return Ok(());
        }
        let projection = PositionProjection::new(&changes);
        for (index, selection) in selections.iter().enumerate() {
            self.send(
                SCI_SETSELECTIONNANCHOR,
                index,
                projection.map(selection.anchor) as isize,
            );
            self.send(
                SCI_SETSELECTIONNCARET,
                index,
                projection.map(selection.caret) as isize,
            );
            self.send(
                SCI_SETSELECTIONNANCHORVIRTUALSPACE,
                index,
                selection.anchor_space as isize,
            );
            self.send(
                SCI_SETSELECTIONNCARETVIRTUALSPACE,
                index,
                selection.caret_space as isize,
            );
        }
        Ok(())
    }

    fn trim_whitespace(self, id: u16) -> io::Result<()> {
        if self.block_selection() {
            return Ok(());
        }
        let pattern = match id {
            42024 => c"[\\t ]+$",
            42042 => c"^[\\t ]+",
            _ => c"^[\\t ]+|[\\t ]+$",
        };
        let anchor = self.get(SCI_GETANCHOR, 0);
        let caret = self.get(SCI_GETCURRENTPOS, 0);
        let whole_document = anchor == caret;
        if !whole_document {
            let selection = self.selection();
            let lines = self.lines_in_scope();
            let end_line = self.get(SCI_LINEFROMPOSITION, selection.end);
            let end = if selection.end == self.get(SCI_POSITIONFROMLINE, end_line) {
                selection.end
            } else {
                selection
                    .end
                    .max(self.get(SCI_GETLINEENDPOSITION, end_line))
            };
            self.select(lines.range.start, end);
        }
        let changed = self.remove_regex_matches(whole_document, pattern)?;
        if !whole_document && !changed {
            self.send(SCI_SETANCHOR, anchor, 0);
            self.send(SCI_SETCURRENTPOS, caret, 0);
        }
        Ok(())
    }

    fn convert_tabs_in_scope(self, id: u16) -> io::Result<()> {
        if self.block_selection() {
            return Ok(());
        }
        let width = self.get(SCI_GETTABWIDTH, 0).max(1);
        let anchor = self.get(SCI_GETANCHOR, 0);
        let caret = self.get(SCI_GETCURRENTPOS, 0);
        let caret_line = self.get(SCI_LINEFROMPOSITION, caret);
        let caret_offset = caret - self.get(SCI_POSITIONFROMLINE, caret_line);
        let selection = self.selection();
        let scope = self.lines_in_scope();
        let end_line = self.get(SCI_LINEFROMPOSITION, selection.end);
        if scope.selected {
            let end = if scope.last != end_line {
                selection.end
            } else {
                selection
                    .end
                    .max(self.get(SCI_GETLINEENDPOSITION, end_line))
            };
            self.select(scope.range.start, end);
        }

        let mut changed = false;
        let mut new_caret_offset = 0;
        let mut folded = Vec::new();
        for line in scope.first..=scope.last {
            let range =
                self.get(SCI_POSITIONFROMLINE, line)..self.get(SCI_GETLINEENDPOSITION, line);
            let original = self.read(range.clone())?;
            if id == 42046 && !original.contains(&b'\t') {
                continue;
            }
            let (replacement, new_offset, converted) =
                convert_tabs(&original, width, id, caret_offset)?;
            if line == caret_line {
                new_caret_offset = new_offset;
            }
            if self.get(SCI_GETFOLDLEVEL, line) & SC_FOLDLEVELHEADERFLAG != 0
                && self.get(SCI_GETFOLDEXPANDED, line) == 0
            {
                folded.push(line);
            }
            if converted {
                self.replace_line_target(SCI_REPLACETARGET, range, &replacement)?;
                changed = true;
            }
        }
        if changed {
            if scope.selected {
                let end = if scope.last != end_line {
                    self.get(SCI_POSITIONFROMLINE, end_line)
                } else {
                    self.get(SCI_GETLINEENDPOSITION, end_line)
                };
                self.select(self.get(SCI_POSITIONFROMLINE, scope.first), end);
            } else {
                let caret = self.get(SCI_POSITIONFROMLINE, caret_line) + new_caret_offset;
                self.send(SCI_GOTOPOS, caret, 0);
            }
            for line in folded {
                self.restore_collapsed_line(line);
            }
        } else if scope.selected {
            self.send(SCI_SETANCHOR, anchor, 0);
            self.send(SCI_SETCURRENTPOS, caret, 0);
        }
        Ok(())
    }

    fn restore_collapsed_line(self, line: usize) {
        if self.get(SCI_GETENDSTYLED, 0) < self.get(SCI_GETTEXTLENGTH, 0) {
            self.send(SCI_COLOURISE, 0, -1);
        }
        let header = if self.get(SCI_GETFOLDLEVEL, line) & SC_FOLDLEVELHEADERFLAG != 0 {
            line
        } else if let Ok(parent) = usize::try_from(self.send(SCI_GETFOLDPARENT, line, 0)) {
            parent
        } else {
            return;
        };
        if self.get(SCI_GETFOLDEXPANDED, header) != 0 {
            self.send(SCI_TOGGLEFOLD, header, 0);
        }
    }

    fn apply(self, changes: &[Change]) -> io::Result<()> {
        for change in changes.iter().rev() {
            self.replace(change.range.clone(), &change.bytes)?;
        }
        Ok(())
    }

    fn read_lines(self, scope: &Lines) -> io::Result<Vec<Line>> {
        let bytes = self.read(scope.range.clone())?;
        let mut lines = Vec::new();
        for index in scope.first..=scope.last {
            let start = self.get(SCI_POSITIONFROMLINE, index) - scope.range.start;
            let end = self.get(SCI_GETLINEENDPOSITION, index) - scope.range.start;
            let next = if index < scope.last {
                self.get(SCI_POSITIONFROMLINE, index + 1) - scope.range.start
            } else {
                bytes.len()
            };
            lines.push(Line {
                bytes: bytes[start..end].to_vec(),
                eol: bytes[end..next].to_vec(),
            });
        }
        Ok(lines)
    }

    fn remove_duplicate_lines(self) -> io::Result<()> {
        let scope = self.lines_in_scope();
        if scope.first >= scope.last {
            return Ok(());
        }
        let reaches_end = scope.last + 1 == self.get(SCI_GETLINECOUNT, 0);
        let eol = self.eol().to_bytes();
        let text = self.read(scope.range.clone())?;
        let mut lines = split_line_tokens(&text, eol, reaches_end);

        let mut seen = HashSet::new();
        let original_count = lines.len();
        lines.retain(|line| seen.insert(*line));
        if lines.len() == original_count {
            return Ok(());
        }
        let mut replacement = Vec::with_capacity(text.len());
        for (index, line) in lines.iter().enumerate() {
            if index != 0 {
                replacement.extend_from_slice(eol);
            }
            replacement.extend_from_slice(line);
        }
        if !reaches_end {
            replacement.extend_from_slice(eol);
        }
        self.replace_line_target(SCI_REPLACETARGET, scope.range, &replacement)
    }

    fn remove_empty_lines(self, whitespace: bool) -> io::Result<()> {
        const REGEX_POSIX: usize = 0x0060_0000;
        let first = if whitespace {
            c"^(?>[\\t ]*[\\r\\n]+)+"
        } else {
            c"^[\\r\\n]+"
        };
        let final_line = if whitespace {
            c"[\\r\\n]+^[\\t ]*$|^[\\t ]+$"
        } else {
            c"[\\r\\n]+^$"
        };
        let whole_document = self.selection().is_empty();
        self.remove_regex_matches(whole_document, first)?;
        let tail = if whole_document {
            let penultimate = self.get(SCI_GETLINECOUNT, 0).wrapping_sub(2);
            self.get(SCI_POSITIONFROMLINE, penultimate)..self.get(SCI_GETTEXTLENGTH, 0)
        } else {
            let selected = self.selection();
            let end_line = self.get(SCI_LINEFROMPOSITION, selected.end);
            if selected.end != self.full_line(end_line).end {
                return Ok(());
            }
            selected
        };
        self.send(SCI_SETSEARCHFLAGS, REGEX_POSIX, 0);
        if let Some(found) = self.find_line_target(tail.clone(), final_line) {
            self.replace_line_target(SCI_REPLACETARGET, found.start..tail.end, &[])?;
        }
        Ok(())
    }

    fn remove_regex_matches(self, whole_document: bool, pattern: &CStr) -> io::Result<bool> {
        const REPLACE_ALL: usize = 0x2860_0006;
        let selection = self.selection();
        let mut range = if whole_document {
            0..self.get(SCI_GETTEXTLENGTH, 0)
        } else {
            selection.clone()
        };
        let original_end = range.end;
        if !range.is_empty() {
            self.send(SCI_SETSEARCHFLAGS, REPLACE_ALL, 0);
            while let Some(found) = self.find_line_target(range.clone(), pattern) {
                if found.is_empty() || found.end > range.end {
                    break;
                }
                let last = found.end == range.end;
                range.end -= found.len();
                range.start = found.start;
                self.replace_line_target(SCI_REPLACETARGETRE, found, &[])?;
                if last {
                    break;
                }
            }
        }
        if !whole_document && range.end != original_end {
            self.send(SCI_SETSELECTION, range.end, selection.start as isize);
            self.send(SCI_SCROLLRANGE, selection.start, range.end as isize);
        }

        Ok(range.end != original_end)
    }

    fn find_line_target(self, range: Range<usize>, pattern: &CStr) -> Option<Range<usize>> {
        self.target(range);
        let start = self.send(
            SCI_SEARCHINTARGET,
            pattern.to_bytes().len(),
            pattern.as_ptr() as isize,
        );
        usize::try_from(start)
            .ok()
            .map(|start| start..self.get(SCI_GETTARGETEND, 0))
    }

    fn replace_line_target(
        self,
        message: u32,
        range: Range<usize>,
        replacement: &[u8],
    ) -> io::Result<()> {
        let expected = self.get(SCI_GETTEXTLENGTH, 0) - range.len() + replacement.len();
        self.target(range);
        self.simple(SCI_SETSTATUS);
        let data = if replacement.is_empty() {
            c"".as_ptr() as isize
        } else {
            replacement.as_ptr() as isize
        };
        self.send(message, replacement.len(), data);
        if self.get(SCI_GETSTATUS, 0) != 0 || self.get(SCI_GETTEXTLENGTH, 0) != expected {
            return Err(io::Error::other("Could not replace the line range"));
        }
        Ok(())
    }

    fn full_line(self, line: usize) -> Range<usize> {
        let start = self.get(SCI_POSITIONFROMLINE, line);
        start..start + self.get(SCI_LINELENGTH, line)
    }

    fn remove_consecutive_duplicates(self) -> io::Result<()> {
        let lines = if self.get(SCI_GETANCHOR, 0) == self.get(SCI_GETCURRENTPOS, 0) {
            0..=self.get(SCI_GETLINECOUNT, 0).saturating_sub(1)
        } else {
            self.selection_lines(&self.selection())
        };
        let (mut first, mut end) = (*lines.start(), *lines.end());
        if first >= end {
            return Ok(());
        }
        let mut last = first;
        let mut first_text = self.read(self.full_line(first))?;
        let mut line = first + 1;
        while line <= end {
            let text = self.read(self.full_line(line))?;
            if !first_text.is_empty() && first_text == text {
                last = line;
                if line != end {
                    line += 1;
                    continue;
                }
            }
            if first != last {
                self.delete(self.full_line(first + 1).start..self.full_line(last).end)?;
                let removed = last - first;
                line -= removed;
                end -= removed;
            }
            first = line;
            last = line;
            first_text = text;
            line += 1;
        }

        // Keep the final unterminated copy and delete its predecessor with its EOL.
        if end > 0 && end + 1 == self.get(SCI_GETLINECOUNT, 0) {
            let tail = self.full_line(end);
            if !tail.is_empty() && tail.end == self.get(SCI_GETLINEENDPOSITION, end) {
                let previous = self.full_line(end - 1);
                let previous_body = previous.start..self.get(SCI_GETLINEENDPOSITION, end - 1);
                if self.read(tail)? == self.read(previous_body)? {
                    self.delete(previous)?;
                }
            }
        }
        Ok(())
    }

    fn sort_lines(self, id: u16) -> io::Result<()> {
        let selection_count = self.get(SCI_GETSELECTIONS, 0);
        let (scope, columns) = if selection_count <= 1 {
            (self.lines_in_scope(), None)
        } else if self.block_selection() {
            let anchor = self.get(SCI_GETRECTANGULARSELECTIONANCHOR, 0);
            let caret = self.get(SCI_GETRECTANGULARSELECTIONCARET, 0);
            let a_line = self.get(SCI_LINEFROMPOSITION, anchor);
            let c_line = self.get(SCI_LINEFROMPOSITION, caret);
            let a_column = anchor - self.get(SCI_POSITIONFROMLINE, a_line)
                + self.get(SCI_GETRECTANGULARSELECTIONANCHORVIRTUALSPACE, 0);
            let c_column = caret - self.get(SCI_POSITIONFROMLINE, c_line)
                + self.get(SCI_GETRECTANGULARSELECTIONCARETVIRTUALSPACE, 0);
            let left = a_column.min(c_column);
            let right = a_column.max(c_column);
            (
                self.line_range(a_line.min(c_line), a_line.max(c_line), false),
                (right != 0).then_some((left, right)),
            )
        } else {
            return Ok(());
        };
        if scope.first >= scope.last {
            return Ok(());
        }
        let result = self.sort_line_range(&scope, columns, id);
        if scope.selected {
            self.send(SCI_SETSELECTIONSTART, scope.range.start, 0);
            self.send(
                SCI_SETSELECTIONEND,
                self.get(SCI_GETLINEENDPOSITION, scope.last),
                0,
            );
        }
        result
    }

    fn sort_line_range(
        self,
        scope: &Lines,
        columns: Option<(usize, usize)>,
        id: u16,
    ) -> io::Result<()> {
        let reaches_end = scope.last + 1 == self.get(SCI_GETLINECOUNT, 0);
        let eol = self.eol().to_bytes();
        let text = self.read(scope.range.clone())?;
        let code_page = self.get(SCI_GETCODEPAGE, 0) as u32;
        let mut replacement = Vec::with_capacity(text.len());
        if !reaches_end && !text.ends_with(eol) {
            // Preserve the physical boundaries of a partial mixed-EOL selection.
            let lines = self.read_lines(scope)?;
            let bodies: Vec<_> = lines.iter().map(|line| line.bytes.as_slice()).collect();
            let order = sort_order(&bodies, columns, id, scope.first, code_page)?;
            for (index, row) in order.into_iter().enumerate() {
                replacement.extend_from_slice(bodies[row]);
                replacement.extend_from_slice(&lines[index].eol);
            }
        } else {
            let lines = split_line_tokens(&text, eol, reaches_end);
            let order = sort_order(&lines, columns, id, scope.first, code_page)?;
            for (index, row) in order.into_iter().enumerate() {
                if index != 0 {
                    replacement.extend_from_slice(eol);
                }
                replacement.extend_from_slice(lines[row]);
            }
            if !reaches_end {
                replacement.extend_from_slice(eol);
            }
        }
        if replacement != text {
            self.replace_line_target(SCI_REPLACETARGET, scope.range.clone(), &replacement)?;
        }
        Ok(())
    }

    fn sort_locale(self, descending: bool) -> io::Result<()> {
        let count = self.get(SCI_GETSELECTIONS, 0);
        let rectangular = self.block_selection();
        if !rectangular && count != 1 {
            return Err(io::Error::other(
                "Sorting multiple selections is not supported.",
            ));
        }
        let (anchor, caret) = if rectangular {
            (
                self.get(SCI_GETRECTANGULARSELECTIONANCHOR, 0),
                self.get(SCI_GETRECTANGULARSELECTIONCARET, 0),
            )
        } else {
            (self.get(SCI_GETANCHOR, 0), self.get(SCI_GETCURRENTPOS, 0))
        };
        let forward = caret > anchor;
        let caret_line = self.get(SCI_LINEFROMPOSITION, caret);
        let caret_offset = caret - self.get(SCI_POSITIONFROMLINE, caret_line);
        let last_document_line = self.get(SCI_GETLINECOUNT, 0).saturating_sub(1);
        let document_end = self.get(SCI_GETTEXTLENGTH, 0);
        let scope = if rectangular {
            if count < 2 {
                return Ok(());
            }
            let anchor_line = self.get(SCI_LINEFROMPOSITION, anchor);
            self.line_range(
                anchor_line.min(caret_line),
                anchor_line.max(caret_line),
                true,
            )
        } else if anchor == caret {
            let trailing_empty = self.get(SCI_POSITIONFROMLINE, last_document_line) == document_end;
            self.line_range(
                0,
                last_document_line.saturating_sub(usize::from(trailing_empty)),
                false,
            )
        } else {
            self.lines_in_scope()
        };
        if scope.first >= scope.last {
            return Ok(());
        }
        let lines = self.read_lines(&scope)?;
        let thin = rectangular && self.get(SCI_GETSELECTIONEMPTY, 0) != 0;
        let selection_index = |row| {
            if forward { row } else { lines.len() - 1 - row }
        };
        let mut keys = lines
            .iter()
            .enumerate()
            .map(|(row, line)| {
                let bytes = if rectangular {
                    let index = selection_index(row);
                    let start = self.get(SCI_POSITIONFROMLINE, scope.first + row);
                    let left = self
                        .get(SCI_GETSELECTIONNSTART, index)
                        .saturating_sub(start);
                    let right = if thin {
                        line.bytes.len()
                    } else {
                        self.get(SCI_GETSELECTIONNEND, index).saturating_sub(start)
                    };
                    line.bytes.get(left..right).ok_or_else(|| {
                        io::Error::other("Could not read the rectangular sort key")
                    })?
                } else {
                    &line.bytes
                };
                Ok((row, locale_sort_key(bytes)?))
            })
            .collect::<io::Result<Vec<_>>>()?;
        keys.sort_by(|(_, a), (_, b)| if descending { b.cmp(a) } else { a.cmp(b) });

        let missing_eol = scope.last == last_document_line;
        let eol: &[u8] = match self.get(SCI_GETEOLMODE, 0) {
            1 => b"\r",
            2 => b"\n",
            _ => b"\r\n",
        };
        let mut replacement = Vec::with_capacity(scope.range.len());
        for (row, _) in &keys {
            let line = &lines[*row];
            replacement.extend_from_slice(&line.bytes);
            replacement.extend_from_slice(&line.eol);
            if missing_eol && *row == lines.len() - 1 {
                replacement.extend_from_slice(eol);
            }
        }
        if missing_eol {
            for ending in *b"\n\r" {
                if replacement.last() == Some(&ending) {
                    replacement.pop();
                }
            }
        }

        if rectangular {
            let top_row = keys[0].0;
            let bottom_row = keys[keys.len() - 1].0;
            let (anchor_row, caret_row, anchor_line, caret_line) = if forward {
                (top_row, bottom_row, scope.first, scope.last)
            } else {
                (bottom_row, top_row, scope.last, scope.first)
            };
            let anchor_index = selection_index(anchor_row);
            let caret_index = selection_index(caret_row);
            let anchor_offset = self
                .get(SCI_GETSELECTIONNANCHOR, anchor_index)
                .saturating_sub(self.get(SCI_POSITIONFROMLINE, scope.first + anchor_row));
            let caret_offset = self
                .get(SCI_GETSELECTIONNCARET, caret_index)
                .saturating_sub(self.get(SCI_POSITIONFROMLINE, scope.first + caret_row));
            let anchor_space = self.get(SCI_GETSELECTIONNANCHORVIRTUALSPACE, anchor_index);
            let caret_space = self.get(SCI_GETSELECTIONNCARETVIRTUALSPACE, caret_index);
            self.replace(scope.range, &replacement)?;
            self.send(
                SCI_SETRECTANGULARSELECTIONANCHOR,
                self.get(SCI_POSITIONFROMLINE, anchor_line) + anchor_offset,
                0,
            );
            self.send(
                SCI_SETRECTANGULARSELECTIONCARET,
                self.get(SCI_POSITIONFROMLINE, caret_line) + caret_offset,
                0,
            );
            self.send(
                SCI_SETRECTANGULARSELECTIONANCHORVIRTUALSPACE,
                anchor_space,
                0,
            );
            self.send(SCI_SETRECTANGULARSELECTIONCARETVIRTUALSPACE, caret_space, 0);
        } else {
            let start = scope.range.start;
            let end = start + replacement.len();
            self.replace(scope.range, &replacement)?;
            if scope.selected {
                let (anchor, caret) = if forward { (start, end) } else { (end, start) };
                self.select(anchor, caret);
            } else {
                let line = keys
                    .iter()
                    .position(|(row, _)| *row == caret_line)
                    .unwrap_or(caret_line);
                let pos = self.get(SCI_POSITIONFROMLINE, line) + caret_offset;
                self.select(pos, pos);
            }
        }
        Ok(())
    }
}

struct PositionProjection<'a> {
    changes: &'a [Change],
    offsets: Vec<isize>,
}

impl<'a> PositionProjection<'a> {
    fn new(changes: &'a [Change]) -> Self {
        let mut offsets = Vec::with_capacity(changes.len() + 1);
        offsets.push(0);
        for change in changes {
            offsets.push(
                offsets.last().unwrap() + change.bytes.len() as isize - change.range.len() as isize,
            );
        }
        Self { changes, offsets }
    }

    fn map(&self, pos: usize) -> usize {
        let index = self
            .changes
            .partition_point(|change| change.range.end <= pos);
        if let Some(change) = self.changes.get(index)
            && pos > change.range.start
        {
            return change
                .range
                .start
                .saturating_add_signed(self.offsets[index])
                + (pos - change.range.start).min(change.bytes.len());
        }
        pos.saturating_add_signed(self.offsets[index])
    }
}

fn utf8(bytes: &[u8]) -> io::Result<&str> {
    std::str::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn upper(unit: u16) -> u16 {
    // Win32 accepts a single WCHAR in the low word when the high word is zero.
    unsafe { CharUpperW(usize::from(unit) as *mut u16) as usize as u16 }
}

fn lower(unit: u16) -> u16 {
    unsafe { CharLowerW(usize::from(unit) as *mut u16) as usize as u16 }
}

fn alphanumeric(unit: u16) -> bool {
    unsafe { IsCharAlphaNumericW(unit) != 0 }
}

fn change_case(text: &str, id: u16, random: &mut Random) -> String {
    let mut units: Vec<u16> = text.encode_utf16().collect();
    let mut sentence_start = true;
    let mut saw_cr = false;
    let mut saw_lf = false;
    for index in 0..units.len() {
        let unit = units[index];
        let alpha = unsafe { IsCharAlphaW(unit) != 0 };
        let previous = index.checked_sub(1).map_or(0, |index| units[index]);
        let next = units.get(index + 1).copied().unwrap_or(0);
        units[index] = match id {
            42016 => upper(unit),
            42017 => lower(unit),
            42067 | 42068 if alpha => {
                let in_contraction = index >= 2
                    && matches!(previous, 0x27 | 0x2019)
                    && alphanumeric(units[index - 2]);
                if !in_contraction && !alphanumeric(previous) {
                    upper(unit)
                } else if id == 42067 {
                    lower(unit)
                } else {
                    unit
                }
            }
            42069 | 42070 => {
                if alpha {
                    let mut output = if sentence_start {
                        upper(unit)
                    } else if id == 42069 {
                        lower(unit)
                    } else {
                        unit
                    };
                    sentence_start = false;
                    saw_cr = false;
                    saw_lf = false;
                    if output == u16::from(b'i')
                        && (wide_space(previous) || matches!(previous, 0x28 | 0x22))
                        && (wide_space(next) || next == 0x27)
                    {
                        output = u16::from(b'I');
                    }
                    output
                } else {
                    match unit {
                        0x2e | 0x21 | 0x3f => sentence_start = next != 0 && !alphanumeric(next),
                        0x0d => {
                            sentence_start |= saw_cr;
                            saw_cr = true;
                        }
                        0x0a => {
                            sentence_start |= saw_lf;
                            saw_lf = true;
                        }
                        _ => {}
                    }
                    unit
                }
            }
            42071 => {
                if unsafe { IsCharLowerW(unit) } != 0 {
                    upper(unit)
                } else {
                    lower(unit)
                }
            }
            42072 if alpha => {
                if random.next() & 1 == 0 {
                    upper(unit)
                } else {
                    lower(unit)
                }
            }
            _ => unit,
        };
    }
    String::from_utf16_lossy(&units)
}

fn wide_space(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(char::is_whitespace)
}

fn convert_tabs(
    bytes: &[u8],
    width: usize,
    id: u16,
    caret: usize,
) -> io::Result<(Vec<u8>, usize, bool)> {
    let mut output = Vec::with_capacity(bytes.len());
    let mut new_caret = 0;
    let mut column = 0;
    let mut changed = false;
    if id == 42046 {
        for (index, &byte) in bytes.iter().enumerate() {
            let before = output.len();
            if byte == b'\t' {
                let spaces = width - column % width;
                output.try_reserve(spaces).map_err(io::Error::other)?;
                output.resize(before + spaces, b' ');
                column += spaces;
                changed = true;
            } else {
                output.push(byte);
                column += usize::from(byte & 0xc0 != 0x80);
            }
            if index < caret {
                new_caret += output.len() - before;
            }
        }
        return Ok((output, new_caret, changed));
    }

    let mut tab_stop = width - 1;
    let mut leading = true;
    let mut index = 0;
    while index < bytes.len() {
        if id == 42054 || leading {
            let mut count = 0;
            let mut handled = false;
            while bytes.get(index + count) == Some(&b' ') {
                if column + count != tab_stop {
                    count += 1;
                    continue;
                }
                tab_stop += width;
                if count > 0 {
                    output.push(b'\t');
                    changed = true;
                    index += count;
                    column += count + 1;
                    new_caret += usize::from(index <= caret);
                    handled = true;
                    break;
                }
                if matches!(bytes.get(index + 1), Some(b' ' | b'\t')) {
                    output.push(b'\t');
                    changed = true;
                    index += 1;
                    column += 1;
                    new_caret += usize::from(index <= caret);
                } else {
                    output.push(b' ');
                    column += 1;
                    new_caret += usize::from(index <= caret);
                    handled = true;
                    break;
                }
            }
            if handled {
                index += 1;
                continue;
            }
            if bytes[index] == b' ' && bytes.get(index + count) == Some(&b'\t') {
                output.push(b'\t');
                changed = true;
                index += count;
                column = tab_stop + 1;
                tab_stop += width;
                new_caret += usize::from(index <= caret);
                index += 1;
                continue;
            }
        }

        leading = false;
        let byte = bytes[index];
        output.push(byte);
        if byte == b'\t' {
            column = tab_stop + 1;
            tab_stop += width;
        } else if byte & 0xc0 != 0x80 {
            column += 1;
            if column.is_multiple_of(width) {
                tab_stop += width;
            }
        }
        new_caret += usize::from(index < caret);
        index += 1;
    }
    Ok((output, new_caret, changed))
}

fn split_line_tokens<'a>(mut text: &'a [u8], eol: &[u8], keep_final_empty: bool) -> Vec<&'a [u8]> {
    let mut lines = Vec::new();
    while let Some(offset) = text.windows(eol.len()).position(|window| window == eol) {
        lines.push(&text[..offset]);
        text = &text[offset + eol.len()..];
    }
    if keep_final_empty || !text.is_empty() {
        lines.push(text);
    }
    lines
}

fn sort_order(
    lines: &[&[u8]],
    columns: Option<(usize, usize)>,
    id: u16,
    first_line: usize,
    code_page: u32,
) -> io::Result<Vec<usize>> {
    let mut order: Vec<_> = (0..lines.len()).collect();
    if id == 42083 {
        order.reverse();
        return Ok(order);
    }
    if id == 42078 {
        let seed = unsafe { _time64(null_mut()) } as u32;
        shuffle_sort_order(&mut order, seed);
        return Ok(order);
    }
    let descending = matches!(id, 42060 | 42062 | 42064 | 42066 | 42081 | 42105);
    let keys: Vec<Vec<u16>> = lines
        .iter()
        .map(|line| {
            let mut key = sort_key_utf16(line, code_page)?;
            if let Some((left, right)) = columns {
                key = key
                    .get(
                        left..if left == right {
                            key.len()
                        } else {
                            right.min(key.len())
                        },
                    )
                    .unwrap_or(&[])
                    .to_vec();
            }
            if matches!(id, 42080 | 42081) {
                key.push(0);
            }
            Ok(key)
        })
        .collect::<io::Result<_>>()?;
    let decimals = if matches!(id, 42063..=42066) {
        let locale = DecimalLocale::new()?;
        Some(
            keys.iter()
                .enumerate()
                .map(|(index, key)| {
                    locale.key(key, id <= 42064).map_err(|()| {
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Unable to sort numbers on line {}.", first_line + index + 1),
                        )
                    })
                })
                .collect::<io::Result<Vec<_>>>()?,
        )
    } else {
        None
    };
    let compare = |a: usize, b: usize| {
        let order = match id {
            42061 | 42062 => integer_cmp(&keys[a], &keys[b]),
            42063..=42066 => {
                let values = decimals.as_ref().expect("decimal sort keys");
                match (values[a], values[b]) {
                    (Some(a), Some(b)) => a.partial_cmp(&b).unwrap_or(Ordering::Equal),
                    (None, Some(_)) => Ordering::Less,
                    (Some(_), None) => Ordering::Greater,
                    (None, None) => Ordering::Equal,
                }
            }
            42080 | 42081 => unsafe { _wcsicmp(keys[a].as_ptr(), keys[b].as_ptr()) }.cmp(&0),
            42104 | 42105 => keys[a].len().cmp(&keys[b].len()),
            _ => keys[a].cmp(&keys[b]),
        };
        if descending { order.reverse() } else { order }
    };
    if columns.is_none() && decimals.is_none() {
        let len = order.len();
        sort_release_order(&mut order, len, &compare);
    } else if matches!(id, 42061 | 42062) {
        // The original mixed numeric/text comparison is not a total order.
        stable_integer_order(&mut order, &compare);
    } else {
        order.sort_by(|&a, &b| compare(a, b));
    }
    Ok(order)
}

fn digit(unit: u16) -> bool {
    (u16::from(b'0')..=u16::from(b'9')).contains(&unit)
}

fn insert_sort_order(order: &mut [usize], compare: &impl Fn(usize, usize) -> Ordering) {
    for index in 1..order.len() {
        let value = order[index];
        if compare(value, order[0]).is_lt() {
            order.copy_within(..index, 1);
            order[0] = value;
            continue;
        }
        let mut hole = index;
        while hole > 1 && compare(value, order[hole - 1]).is_lt() {
            order[hole] = order[hole - 1];
            hole -= 1;
        }
        order[hole] = value;
    }
}

fn stable_integer_order(order: &mut [usize], compare: &impl Fn(usize, usize) -> Ordering) {
    if order.len() <= 32 {
        insert_sort_order(order, compare);
        return;
    }
    let middle = order.len().div_ceil(2);
    let mut scratch = order.to_vec();
    let (left, right) = order.split_at_mut(middle);
    merge_sort_order_runs(left, &mut scratch, compare);
    merge_sort_order_runs(right, &mut scratch, compare);

    // Trim already ordered edges, then merge from the shorter half as the
    // original release does. The direction matters for cyclic numeric/text keys.
    let Some(start) = order[..middle]
        .iter()
        .position(|&key| compare(order[middle], key).is_lt())
    else {
        return;
    };
    let Some(last) = (middle + 1..order.len())
        .rev()
        .find(|&index| compare(order[index], order[middle - 1]).is_lt())
    else {
        order[start..=middle].rotate_right(1);
        return;
    };
    let end = last + 1;
    if middle - start == 1 {
        order[start..end].rotate_left(1);
        return;
    }

    let left = &order[start..middle];
    let right = &order[middle..end];
    let output = &mut scratch[..end - start];
    if left.len() <= right.len() {
        output[0] = right[0];
        output[output.len() - 1] = left[left.len() - 1];
        let tail = output.len() - 1;
        merge_sort_order_forward(
            &left[..left.len() - 1],
            &right[1..],
            &mut output[1..tail],
            compare,
        );
    } else {
        output[0] = right[0];
        output[output.len() - 1] = left[left.len() - 1];
        let mut left = &left[..left.len() - 1];
        let mut right = &right[1..];
        let tail = output.len() - 1;
        for slot in output[1..tail].iter_mut().rev() {
            if let Some((&a, remaining)) = left.split_last()
                && right.last().is_none_or(|&b| compare(b, a).is_lt())
            {
                (*slot, left) = (a, remaining);
            } else if let Some((&b, remaining)) = right.split_last() {
                (*slot, right) = (b, remaining);
            }
        }
    }
    order[start..end].copy_from_slice(output);
}

fn merge_sort_order_runs(
    order: &mut [usize],
    scratch: &mut [usize],
    compare: &impl Fn(usize, usize) -> Ordering,
) {
    for chunk in order.chunks_mut(32) {
        insert_sort_order(chunk, compare);
    }
    let scratch = &mut scratch[..order.len()];
    let mut width = 32;
    while width < order.len() {
        for (input, output) in order.chunks(width * 2).zip(scratch.chunks_mut(width * 2)) {
            let (left, right) = input.split_at(width.min(input.len()));
            merge_sort_order_forward(left, right, output, compare);
        }
        order.copy_from_slice(scratch);
        width *= 2;
    }
}

fn merge_sort_order_forward(
    mut left: &[usize],
    mut right: &[usize],
    output: &mut [usize],
    compare: &impl Fn(usize, usize) -> Ordering,
) {
    for slot in output {
        if !right.is_empty() && (left.is_empty() || compare(right[0], left[0]).is_lt()) {
            (*slot, right) = (right[0], &right[1..]);
        } else {
            (*slot, left) = (left[0], &left[1..]);
        }
    }
}

// Preserve the ordering of equal keys in the original Windows release's std::sort.
fn sort_release_order(
    mut order: &mut [usize],
    mut budget: usize,
    compare: &impl Fn(usize, usize) -> Ordering,
) {
    while order.len() > 32 {
        if budget == 0 {
            heap_sort_order(order, compare);
            return;
        }
        let (start, end) = partition_sort_order(order, compare);
        budget = (budget >> 1) + (budget >> 2);
        let (left, rest) = order.split_at_mut(start);
        let right = &mut rest[end - start..];
        if left.len() < right.len() {
            sort_release_order(left, budget, compare);
            order = right;
        } else {
            sort_release_order(right, budget, compare);
            order = left;
        }
    }
    insert_sort_order(order, compare);
}

fn partition_sort_order(
    order: &mut [usize],
    compare: &impl Fn(usize, usize) -> Ordering,
) -> (usize, usize) {
    let median = |order: &mut [usize], first, middle, last| {
        if compare(order[middle], order[first]).is_lt() {
            order.swap(middle, first);
        }
        if compare(order[last], order[middle]).is_lt() {
            order.swap(last, middle);
            if compare(order[middle], order[first]).is_lt() {
                order.swap(middle, first);
            }
        }
    };
    let middle = order.len() / 2;
    let last = order.len() - 1;
    if last > 40 {
        let step = order.len() / 8;
        median(order, 0, step, 2 * step);
        median(order, middle - step, middle, middle + step);
        median(order, last - 2 * step, last - step, last);
        median(order, step, middle, last - step);
    } else {
        median(order, 0, middle, last);
    }

    let mut start = middle;
    let mut end = middle + 1;
    while start > 0 && compare(order[start - 1], order[start]).is_eq() {
        start -= 1;
    }
    while end < order.len() && compare(order[end], order[start]).is_eq() {
        end += 1;
    }

    let mut right = end;
    let mut left = start;
    loop {
        while right < order.len() {
            match compare(order[start], order[right]) {
                Ordering::Greater => break,
                Ordering::Equal => {
                    order.swap(end, right);
                    end += 1;
                }
                Ordering::Less => {}
            }
            right += 1;
        }

        while left > 0 {
            match compare(order[left - 1], order[start]) {
                Ordering::Greater => break,
                Ordering::Equal => {
                    start -= 1;
                    order.swap(start, left - 1);
                }
                Ordering::Less => {}
            }
            left -= 1;
        }

        match (left == 0, right == order.len()) {
            (true, true) => return (start, end),
            (true, false) => {
                if end != right {
                    order.swap(start, end);
                }
                end += 1;
                order.swap(start, right);
                start += 1;
                right += 1;
            }
            (false, true) => {
                left -= 1;
                start -= 1;
                order.swap(left, start);
                end -= 1;
                order.swap(start, end);
            }
            (false, false) => {
                left -= 1;
                order.swap(right, left);
                right += 1;
            }
        }
    }
}

fn heap_sort_order(order: &mut [usize], compare: &impl Fn(usize, usize) -> Ordering) {
    let fill = |order: &mut [usize], top: usize, value| {
        let mut hole = top;
        while hole < (order.len() - 1) / 2 {
            let right = 2 * hole + 2;
            let child = if compare(order[right], order[right - 1]).is_lt() {
                right - 1
            } else {
                right
            };
            order[hole] = order[child];
            hole = child;
        }
        if hole == (order.len() - 1) / 2 && order.len().is_multiple_of(2) {
            order[hole] = order[order.len() - 1];
            hole = order.len() - 1;
        }
        while hole > top {
            let parent = (hole - 1) / 2;
            if !compare(order[parent], value).is_lt() {
                break;
            }
            order[hole] = order[parent];
            hole = parent;
        }
        order[hole] = value;
    };
    for top in (0..order.len() / 2).rev() {
        let value = order[top];
        fill(order, top, value);
    }
    for end in (1..order.len()).rev() {
        let value = order[end];
        order[end] = order[0];
        fill(&mut order[..end], 0, value);
    }
}

fn shuffle_sort_order(order: &mut [usize], seed: u32) {
    const STATE: usize = 624;
    let mut state = [0u32; STATE];
    state[0] = seed;
    for index in 1..STATE {
        let prior = state[index - 1];
        state[index] = 1812433253u32
            .wrapping_mul(prior ^ (prior >> 30))
            .wrapping_add(index as u32);
    }
    let mut index = STATE;
    let mut next = || {
        if index == STATE {
            for i in 0..STATE {
                let joined = (state[i] & 0x8000_0000) | (state[(i + 1) % STATE] & 0x7fff_ffff);
                state[i] = state[(i + 397) % STATE]
                    ^ (joined >> 1)
                    ^ if joined & 1 != 0 { 0x9908_b0df } else { 0 };
            }
            index = 0;
        }
        let mut value = state[index];
        index += 1;
        value ^= value >> 11;
        value ^= (value << 7) & 0x9d2c_5680;
        value ^= (value << 15) & 0xefc6_0000;
        value ^ (value >> 18)
    };
    for target in 1..order.len() {
        let size = target + 1;
        let wide = size - 1 > u32::MAX as usize;
        let limit = if wide { usize::MAX } else { u32::MAX as usize };
        let chosen = loop {
            let mut value = next() as usize;
            if wide {
                value = (value << 32) | next() as usize;
            }
            if value / size < limit / size || limit % size == size - 1 {
                break value % size;
            }
        };
        order.swap(target, chosen);
    }
}

fn sort_key_utf16(bytes: &[u8], code_page: u32) -> io::Result<Vec<u16>> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if code_page == 65001
        && let Ok(text) = std::str::from_utf8(bytes)
    {
        return Ok(text.encode_utf16().collect());
    }
    let length = i32::try_from(bytes.len()).map_err(io::Error::other)?;
    let decode = |output, capacity| unsafe {
        MultiByteToWideChar(code_page, 0, bytes.as_ptr(), length, output, capacity)
    };
    let capacity = decode(null_mut(), 0);
    if capacity == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut output = vec![0; capacity as usize];
    if decode(output.as_mut_ptr(), capacity) != capacity {
        return Err(io::Error::last_os_error());
    }
    Ok(output)
}

fn integer_cmp(mut a: &[u16], mut b: &[u16]) -> Ordering {
    const DASH: u16 = b'-' as u16;

    fn number(units: &[u16]) -> Option<(bool, usize, &[u16])> {
        let negative = units.first() == Some(&DASH);
        let first = usize::from(negative);
        let len = units[first..]
            .iter()
            .take_while(|&&unit| digit(unit))
            .count();
        if len == 0 {
            return None;
        }
        let digits = &units[first..first + len];
        let zeros = digits
            .iter()
            .take_while(|&&unit| unit == u16::from(b'0'))
            .count();
        Some((negative, first + len, &digits[zeros..]))
    }

    fn text_chunk(units: &[u16]) -> (&[u16], &[u16]) {
        let body = units.strip_prefix(&[DASH]).unwrap_or(units);
        let stop = body
            .iter()
            .position(|&unit| digit(unit) || unit == DASH)
            .unwrap_or(body.len());
        body.split_at(stop)
    }

    while let (Some(&left), Some(&right)) = (a.first(), b.first()) {
        let order = match (number(a), number(b)) {
            (Some((a_neg, a_len, a_digits)), Some((b_neg, b_len, b_digits))) => {
                a = &a[a_len..];
                b = &b[b_len..];
                b_neg.cmp(&a_neg).then_with(|| {
                    let magnitude = a_digits
                        .len()
                        .cmp(&b_digits.len())
                        .then_with(|| a_digits.cmp(b_digits));
                    let signed = if a_neg {
                        magnitude.reverse()
                    } else {
                        magnitude
                    };
                    signed.then_with(|| (b_len - b_digits.len()).cmp(&(a_len - a_digits.len())))
                })
            }
            (None, None) => {
                let a_text;
                let b_text;
                (a_text, a) = text_chunk(a);
                (b_text, b) = text_chunk(b);
                a_text.cmp(b_text)
            }
            _ => {
                a = &a[1..];
                b = &b[1..];
                left.cmp(&right)
            }
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    a.cmp(b)
}

#[cfg_attr(target_env = "gnu", link(name = "ucrtbase", kind = "raw-dylib"))]
unsafe extern "C" {
    fn _create_locale(category: i32, name: *const std::ffi::c_char) -> *mut c_void;
    fn _free_locale(locale: *mut c_void);
    fn _wcstod_l(text: *const u16, end: *mut *mut u16, locale: *mut c_void) -> f64;
    fn _errno() -> *mut i32;
    fn _time64(timer: *mut i64) -> i64;
    fn _wcsicmp(left: *const u16, right: *const u16) -> i32;
}

struct DecimalLocale(*mut c_void);

impl DecimalLocale {
    fn new() -> io::Result<Self> {
        const LC_NUMERIC: i32 = 4;
        let locale = unsafe { _create_locale(LC_NUMERIC, c"en-US".as_ptr()) };
        if locale.is_null() {
            return Err(io::Error::other("Could not create numeric sort locale"));
        }
        Ok(Self(locale))
    }

    fn key(&self, key: &[u16], comma: bool) -> Result<Option<f64>, ()> {
        const ERANGE: i32 = 34;
        let separator = if comma { b',' as u16 } else { b'.' as u16 };
        let mut text: Vec<_> = key
            .iter()
            .copied()
            .take_while(|&unit| {
                matches!(unit, 0x20 | 0x09 | 0x0d | 0x0a | 0x2d) || digit(unit) || unit == separator
            })
            .map(|unit| if unit == separator { b'.' as u16 } else { unit })
            .collect();
        if text
            .iter()
            .all(|unit| matches!(unit, 0x20 | 0x09 | 0x0d | 0x0a))
        {
            return Ok(None);
        }
        text.push(0);
        let mut end = null_mut();
        let (value, errno) = unsafe {
            let errno = _errno();
            *errno = 0;
            let value = _wcstod_l(text.as_ptr(), &raw mut end, self.0);
            (value, *errno)
        };
        if std::ptr::eq(text.as_ptr(), end) || errno == ERANGE {
            return Err(());
        }
        Ok(Some(value))
    }
}

impl Drop for DecimalLocale {
    fn drop(&mut self) {
        unsafe { _free_locale(self.0) };
    }
}

fn locale_sort_key(bytes: &[u8]) -> io::Result<Vec<u8>> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let text = utf8(bytes)?;
    let wide: Vec<_> = text[..text.floor_char_boundary(i32::MAX as usize / 2)]
        .encode_utf16()
        .collect();
    let flags =
        LCMAP_SORTKEY | NORM_LINGUISTIC_CASING | LINGUISTIC_IGNORECASE | SORT_DIGITSASNUMBERS;
    let map = |destination, length| unsafe {
        LCMapStringEx(
            null(),
            flags,
            wide.as_ptr(),
            wide.len() as i32,
            destination,
            length,
            null(),
            null(),
            0,
        )
    };
    let length = map(null_mut(), 0);
    if length == 0 {
        return Err(io::Error::last_os_error());
    }
    // LCMAP_SORTKEY writes bytes, but the Win32 API declares an LPWSTR destination.
    let mut storage = vec![0u16; (length as usize).div_ceil(2)];
    if map(storage.as_mut_ptr(), length) == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(storage
        .into_iter()
        .flat_map(u16::to_ne_bytes)
        .take(length as usize)
        .collect())
}

struct Random(u64);

impl Random {
    fn new() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        Self(seed.max(1))
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[cfg(test)]
mod sort_tests {
    use super::*;
    use crate::unicode_search::tests::{set_text, with_native_window};

    #[test]
    fn integer_sort_breaks_equal_numbers_by_leading_zeroes_before_the_suffix() {
        with_native_window(|window| {
            let editor = Control(window);
            let text = b"item2a\nitem02z\nitem-2a\nitem-02z\nitem10";
            set_text(window, text);
            editor.send(2031, 2, 0); // SCI_SETEOLMODE, LF.
            editor.select(0, 0);
            assert!(command(42061, window, false, None).unwrap());
            assert_eq!(
                editor.read(0..text.len()).unwrap(),
                b"item-02z\nitem-2a\nitem02z\nitem2a\nitem10"
            );
        });
    }

    #[test]
    fn decimal_sort_rejects_the_first_out_of_range_row_without_editing() {
        with_native_window(|window| {
            let editor = Control(window);
            let text = format!("2\n0.{}1\n3\n", "0".repeat(400));
            editor.send(2031, 2, 0); // LF document mode.
            set_text(window, text.as_bytes());
            editor.select(text.len(), 1);
            let error = command(42065, window, false, None).unwrap_err();
            assert_eq!(error.to_string(), "Unable to sort numbers on line 2.");
            assert_eq!(editor.read(0..text.len()).unwrap(), text.as_bytes());
            assert_eq!(editor.get(SCI_GETANCHOR, 0), 0);
        });
    }

    #[test]
    fn standard_sort_preserves_every_byte_in_partial_mixed_eol_ranges() {
        with_native_window(|window| {
            let editor = Control(window);
            let text = b"z\xFF\nb\0\rnext";
            editor.send(2031, 2, 0); // LF document mode.
            set_text(window, text);
            editor.select(0, 6);
            assert!(command(42059, window, false, None).unwrap());
            assert_eq!(editor.read(0..text.len()).unwrap(), b"b\0\nz\xFF\rnext");
            editor.simple(2176); // SCI_UNDO
            assert_eq!(editor.read(0..text.len()).unwrap(), text);
        });
    }

    #[test]
    fn locale_sort_reorders_mixed_endings_and_follows_the_caret() {
        with_native_window(|window| {
            let editor = Control(window);
            let original = b"item10\r\nItem2\ritem2\nitem1";
            set_text(window, original);
            editor.send(2031, 2, 0); // LF document mode.
            editor.select(2, 2);
            assert!(command(42100, window, false, None).unwrap());
            let expected = b"item1\nItem2\ritem2\nitem10";
            assert_eq!(editor.read(0..expected.len()).unwrap(), expected);
            assert_eq!(editor.selection(), 20..20);
            editor.simple(2176); // SCI_UNDO
            assert_eq!(editor.read(0..original.len()).unwrap(), original);
        });
    }

    #[test]
    fn locale_sort_preserves_a_reverse_stream_or_rectangle() {
        with_native_window(|window| {
            let editor = Control(window);
            let stream = b"before\nitem2\nItem2\nitem10\nafter\n";
            set_text(window, stream);
            editor.select(25, 8);
            assert!(command(42101, window, false, None).unwrap());
            let expected = b"before\nitem10\nitem2\nItem2\nafter\n";
            assert_eq!(editor.read(0..expected.len()).unwrap(), expected);
            assert_eq!(editor.get(SCI_GETANCHOR, 0), 26);
            assert_eq!(editor.get(SCI_GETCURRENTPOS, 0), 7);

            let rectangle = b"a10!\nb02!\nc01!\n";
            set_text(window, rectangle);
            editor.send(2422, 1, 0); // SCI_SETSELECTIONMODE, SC_SEL_RECTANGLE
            editor.send(SCI_SETRECTANGULARSELECTIONANCHOR, 11, 0);
            editor.send(SCI_SETRECTANGULARSELECTIONCARET, 3, 0);
            assert!(command(42100, window, false, None).unwrap());
            assert_eq!(
                editor.read(0..rectangle.len()).unwrap(),
                b"c01!\nb02!\na10!\n"
            );
            assert_eq!(editor.get(SCI_GETRECTANGULARSELECTIONANCHOR, 0), 11);
            assert_eq!(editor.get(SCI_GETRECTANGULARSELECTIONCARET, 0), 3);
        });
    }
}
