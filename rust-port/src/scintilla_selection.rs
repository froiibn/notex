// Byte and virtual-space arithmetic for native Scintilla selections.
// Copyright 2009 by Neil Hodgson. See ../../scintilla/License.txt.

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
#[repr(C)]
struct Position {
    byte: isize,
    virtual_space: isize,
}

impl Position {
    const INVALID: Self = Self {
        byte: -1,
        virtual_space: 0,
    };

    fn move_edit(&mut self, insert: bool, start: isize, length: isize, move_equal: bool) {
        if insert {
            if self.byte == start {
                let consumed = length.min(self.virtual_space);
                self.virtual_space = self.virtual_space.wrapping_sub(consumed);
                self.byte = self
                    .byte
                    .wrapping_add(if move_equal { length } else { consumed });
            } else if self.byte > start {
                self.byte = self.byte.wrapping_add(length);
            }
        } else if self.byte == start {
            self.virtual_space = 0;
        } else if self.byte > start {
            if self.byte > start.wrapping_add(length) {
                self.byte = self.byte.wrapping_sub(length);
            } else {
                self.byte = start;
                self.virtual_space = 0;
            }
        }
    }

    fn truncate(&mut self, limit: isize) {
        if self.byte > limit {
            *self = Self {
                byte: limit,
                virtual_space: 0,
            };
        }
    }
}

#[derive(Clone, Copy)]
#[repr(C)]
struct Range {
    caret: Position,
    anchor: Position,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct Segment {
    start: Position,
    end: Position,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct SelectionQuery {
    start: Position,
    end: Position,
    value: isize,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct ParsedRange {
    range: Range,
    consumed: usize,
    error: i32,
}

const ZERO_POSITION: Position = Position {
    byte: 0,
    virtual_space: 0,
};
const ZERO_RANGE: Range = Range {
    caret: ZERO_POSITION,
    anchor: ZERO_POSITION,
};
const INVALID_RANGE: Range = Range {
    caret: Position::INVALID,
    anchor: Position::INVALID,
};

fn parse_number(text: &[u8], cursor: &mut usize, signed: bool) -> Result<isize, i32> {
    let mut end = *cursor;
    let negative = signed && text.get(end) == Some(&b'-');
    end += usize::from(negative);
    let first = end;
    let limit = if signed {
        (isize::MAX as u128) + u128::from(negative)
    } else {
        usize::MAX as u128
    };
    let mut number = 0_u128;
    let mut overflow = false;
    while let Some(digit @ b'0'..=b'9') = text.get(end) {
        number = number
            .saturating_mul(10)
            .saturating_add(u128::from(*digit - b'0'));
        overflow |= number > limit;
        end += 1;
    }
    if end == first {
        return Err(2);
    }
    if overflow {
        return Err(1);
    }
    *cursor = end;
    Ok(if negative {
        0_isize.wrapping_sub(number as isize)
    } else {
        number as isize
    })
}

fn parse_position(text: &[u8], cursor: &mut usize) -> Result<Position, i32> {
    let byte = parse_number(text, cursor, true)?;
    let virtual_space = if text.get(*cursor) == Some(&b'v') {
        *cursor += 1;
        parse_number(text, cursor, true)?
    } else {
        0
    };
    Ok(Position {
        byte,
        virtual_space,
    })
}

fn parse_range(text: &[u8], cursor: &mut usize) -> Result<Range, i32> {
    let anchor = parse_position(text, cursor)?;
    let caret = if text.get(*cursor) == Some(&b'-') {
        *cursor += 1;
        parse_position(text, cursor)?
    } else {
        anchor
    };
    Ok(Range { caret, anchor })
}

unsafe fn native_text<'a>(text: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(text, length) }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_selection_parse_range(
    text: *const u8,
    length: usize,
    position_only: bool,
) -> ParsedRange {
    let text = unsafe { native_text(text, length) };
    let mut cursor = 0;
    let result = if position_only {
        parse_position(text, &mut cursor).map(|point| Range {
            caret: point,
            anchor: point,
        })
    } else {
        parse_range(text, &mut cursor)
    };
    match result {
        Ok(range) => ParsedRange {
            range,
            consumed: cursor,
            error: 0,
        },
        Err(error) => ParsedRange {
            range: ZERO_RANGE,
            consumed: cursor,
            error,
        },
    }
}

#[derive(Clone, Copy)]
#[repr(C)]
struct SelectionMeta {
    rectangle: Range,
    main: usize,
    kind: i32,
    error: i32,
    count: usize,
}
struct ParsedSelection {
    meta: SelectionMeta,
    ranges: Vec<Range>,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_selection_parse(text: *const u8, length: usize) -> *mut ParsedSelection {
    let text = unsafe { native_text(text, length) };
    let mut parsed = ParsedSelection {
        meta: SelectionMeta {
            rectangle: INVALID_RANGE,
            main: 0,
            kind: 1,
            error: 0,
            count: 0,
        },
        ranges: Vec::new(),
    };
    let parse = |parsed: &mut ParsedSelection| -> Result<(), i32> {
        if text.is_empty() {
            return Ok(());
        }
        parsed.meta.kind = match text[0] {
            b'R' => 2,
            b'L' => 3,
            b'T' => 4,
            _ => 1,
        };
        let mut cursor = usize::from(parsed.meta.kind != 1);
        if text.get(cursor) == Some(&b'#') {
            cursor += 1;
            parsed.meta.main = parse_number(text, &mut cursor, false)? as usize;
            if text.get(cursor) == Some(&b',') {
                cursor += 1;
            }
        }
        if matches!(parsed.meta.kind, 2 | 4) {
            parsed.meta.rectangle = parse_range(text, &mut cursor)?;
            let count = parsed.meta.main.checked_add(1).ok_or(3)?;
            parsed.ranges.try_reserve_exact(count).map_err(|_| 3)?;
            parsed.ranges.resize(count, ZERO_RANGE);
        } else {
            while cursor < text.len() {
                if text[cursor] == b',' {
                    cursor += 1;
                }
                let range = parse_range(text, &mut cursor)?;
                parsed.ranges.try_reserve(1).map_err(|_| 3)?;
                parsed.ranges.push(range);
            }
            // The original allows an empty stream/lines list after a '#'.
            if parsed.meta.main >= parsed.ranges.len() {
                parsed.meta.main = parsed.ranges.len().wrapping_sub(1);
            }
        }
        Ok(())
    };
    if let Err(error) = parse(&mut parsed) {
        if error == 3 {
            parsed.meta.error = 3;
        } else {
            parsed.meta.rectangle = ZERO_RANGE;
            parsed.meta.main = 0;
            parsed.meta.kind = 1;
            parsed.ranges.clear();
            parsed.ranges.push(ZERO_RANGE);
        }
    }
    parsed.meta.count = parsed.ranges.len();
    Box::into_raw(Box::new(parsed))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_selection_parsed_meta(parsed: *const ParsedSelection) -> SelectionMeta {
    unsafe { (*parsed).meta }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_selection_parsed_copy(
    parsed: *const ParsedSelection,
    output: *mut Range,
) {
    let ranges = unsafe { &(*parsed).ranges };
    if !ranges.is_empty() {
        unsafe { std::ptr::copy_nonoverlapping(ranges.as_ptr(), output, ranges.len()) };
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_selection_parsed_drop(parsed: *mut ParsedSelection) {
    drop(unsafe { Box::from_raw(parsed) });
}

fn position_text(point: Position) -> String {
    if point.virtual_space == 0 {
        point.byte.to_string()
    } else {
        format!("{}v{}", point.byte, point.virtual_space)
    }
}
fn range_text(range: Range) -> String {
    let mut text = position_text(range.anchor);
    if range.anchor != range.caret {
        text.push('-');
        text.push_str(&position_text(range.caret));
    }
    text
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_selection_text(
    data: *const Range,
    count: usize,
    rectangle: Range,
    main: usize,
    kind: i32,
    op: u32,
) -> *mut String {
    let text = match op {
        0 => position_text(rectangle.caret),
        1 => range_text(rectangle),
        _ => {
            let mut text = String::new();
            match kind {
                2 => text.push('R'),
                3 => text.push('L'),
                4 => text.push('T'),
                _ => {}
            }
            if main > 0 {
                text.push('#');
                text.push_str(&main.to_string());
                text.push(',');
            }
            if matches!(kind, 2 | 4) {
                text.push_str(&range_text(rectangle));
            } else {
                for (index, range) in unsafe { native_ranges(data, count) }.iter().enumerate() {
                    if index != 0 {
                        text.push(',');
                    }
                    text.push_str(&range_text(*range));
                }
            }
            text
        }
    };
    Box::into_raw(Box::new(text))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_selection_text_data(
    text: *const String,
    length: &mut usize,
) -> *const u8 {
    let text = unsafe { &*text };
    *length = text.len();
    text.as_ptr()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_selection_text_drop(text: *mut String) {
    drop(unsafe { Box::from_raw(text) });
}

#[unsafe(no_mangle)]
extern "C" fn notex_selection_contains(
    range: Range,
    point: Position,
    scalar: bool,
    character: bool,
) -> bool {
    let segment = range.segment();
    if scalar {
        let start = range.caret.byte.min(range.anchor.byte);
        let end = range.caret.byte.max(range.anchor.byte);
        point.byte >= start
            && if character {
                point.byte < end
            } else {
                point.byte <= end
            }
    } else {
        point >= segment.start
            && if character {
                point < segment.end
            } else {
                point <= segment.end
            }
    }
}

unsafe fn native_ranges<'a>(data: *const Range, count: usize) -> &'a [Range] {
    if count == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(data, count) }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_selection_query(
    data: *const Range,
    count: usize,
    op: u32,
    main: usize,
    position: isize,
) -> SelectionQuery {
    let ranges = unsafe { native_ranges(data, count) };
    let mut out = SelectionQuery {
        start: Position::INVALID,
        end: Position::INVALID,
        value: 0,
    };
    match op {
        0 => {
            if let Some(first) = ranges.first() {
                let mut segment = first.segment();
                for range in &ranges[1..] {
                    segment.start = segment.start.min(range.anchor).min(range.caret);
                    segment.end = segment.end.max(range.anchor).max(range.caret);
                }
                out.start = segment.start;
                out.end = segment.end;
            }
        }
        1 => out.value = isize::from(ranges.iter().all(|range| range.caret == range.anchor)),
        2 => {
            for range in ranges {
                out.start = out.start.max(range.caret).max(range.anchor);
            }
        }
        3 => {
            for range in ranges {
                out.value = out.value.wrapping_add(
                    range
                        .anchor
                        .byte
                        .wrapping_sub(range.caret.byte)
                        .wrapping_abs(),
                );
            }
        }
        4 | 5 => {
            for (index, range) in ranges.iter().enumerate() {
                let segment = range.segment();
                let inside = if op == 4 {
                    notex_selection_contains(
                        *range,
                        Position {
                            byte: position,
                            virtual_space: 0,
                        },
                        true,
                        true,
                    )
                } else {
                    range.caret != range.anchor
                        && position > segment.start.byte
                        && position <= segment.end.byte
                };
                if inside {
                    out.value = if index == main { 1 } else { 2 };
                    break;
                }
            }
        }
        6 => {
            for range in ranges {
                if range.caret.byte == position {
                    out.value = out.value.max(range.caret.virtual_space);
                }
                if range.anchor.byte == position {
                    out.value = out.value.max(range.anchor.virtual_space);
                }
            }
        }
        7 => {
            if matches!(position, 2 | 4) {
                return unsafe { notex_selection_query(data, count, 0, main, 0) };
            }
            if let Some(range) = ranges.get(main) {
                let segment = range.segment();
                out.start = segment.start;
                out.end = segment.end;
            }
        }
        8 => out.value = if position as usize == main { 1 } else { 2 },
        _ => {}
    }
    out
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_selection_move_all(
    data: *mut Range,
    count: usize,
    rectangle: *mut Range,
    rectangular: bool,
    insert: bool,
    start: isize,
    length: isize,
) {
    for index in 0..count {
        let range = unsafe { &mut *data.add(index) };
        notex_selection_range_move(range, insert, start, length);
    }
    if rectangular {
        notex_selection_range_move(unsafe { &mut *rectangle }, insert, start, length);
    }
}

// Compaction never allocates: C++ shrinks the native vector after Rust returns.
// op 0 trims/removes non-main ranges, 1 trims all except an index, 2 removes
// duplicate empty ranges, and 3 truncates then removes duplicates.
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_selection_compact(
    data: *mut Range,
    mut count: usize,
    main: &mut usize,
    op: u32,
    except: usize,
    other: Range,
    limit: isize,
) -> usize {
    if op == 4 || op == 5 {
        *main = 0;
        if count > 0 {
            unsafe { *data = if op == 4 { other } else { ZERO_RANGE } };
            return 1;
        }
        return 0;
    }
    if op <= 1 {
        let mut index = 0;
        while index < count {
            let skip = if op == 0 { *main } else { except };
            if index != skip {
                let empty = notex_selection_range_trim(unsafe { &mut *data.add(index) }, &other);
                if op == 0 && empty {
                    unsafe {
                        std::ptr::copy(data.add(index + 1), data.add(index), count - index - 1)
                    };
                    count -= 1;
                    if *main > index {
                        *main -= 1;
                    }
                    continue;
                }
            }
            index += 1;
        }
        return count;
    }
    if op == 3 {
        for index in 0..count {
            let range = unsafe { &mut *data.add(index) };
            range.caret.truncate(limit);
            range.anchor.truncate(limit);
        }
    }
    let mut index = 0;
    while index + 1 < count {
        let range = unsafe { *data.add(index) };
        if range.caret == range.anchor {
            let mut next = index + 1;
            while next < count {
                let other = unsafe { *data.add(next) };
                if range.caret == other.caret && range.anchor == other.anchor {
                    unsafe { std::ptr::copy(data.add(next + 1), data.add(next), count - next - 1) };
                    count -= 1;
                    if *main >= next {
                        *main -= 1;
                    }
                } else {
                    next += 1;
                }
            }
        }
        index += 1;
    }
    count
}

#[unsafe(no_mangle)]
extern "C" fn notex_selection_drop_main(count: usize, main: usize, remove: usize) -> usize {
    if count <= 1 || remove >= count || main < remove {
        return main;
    }
    if main == 0 { count - 2 } else { main - 1 }
}

#[unsafe(no_mangle)]
extern "C" fn notex_selection_index(count: usize, main: usize, rotate: bool) -> usize {
    if rotate {
        if count == 0 {
            0
        } else {
            main.wrapping_add(1) % count
        }
    } else {
        count.wrapping_sub(1)
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_selection_is_rectangular(kind: i32) -> bool {
    matches!(kind, 2 | 4)
}
#[unsafe(no_mangle)]
extern "C" fn notex_selection_start(rectangle: Range, main: Range, kind: i32) -> Position {
    if notex_selection_is_rectangular(kind) {
        rectangle.segment().start
    } else {
        main.segment().start
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_selection_position_compare(a: Position, b: Position, op: u32) -> bool {
    match op {
        0 => a > b,
        1 => a <= b,
        _ => a >= b,
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_selection_virtual_width(position: Position, width: f64) -> f64 {
    position.virtual_space as f64 * width
}
#[unsafe(no_mangle)]
extern "C" fn notex_selection_range_length(range: Range) -> isize {
    range
        .anchor
        .byte
        .wrapping_sub(range.caret.byte)
        .wrapping_abs()
}

type SelectionAction = unsafe extern "C" fn(*mut std::ffi::c_void, u32) -> bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_selection_tentative(
    context: *mut std::ffi::c_void,
    tentative: bool,
    action: SelectionAction,
) {
    // Native vector allocations/comparisons are guarded by the C++ callback.
    // No native selection references survive a callback or recursive Rust call.
    if !tentative && !unsafe { action(context, 0) } {
        return;
    }
    for op in 1..=6 {
        if !unsafe { action(context, op) } {
            return;
        }
    }
}

impl Segment {
    fn ordered(a: Position, b: Position) -> Self {
        Self {
            start: a.min(b),
            end: a.max(b),
        }
    }
}

impl Range {
    fn segment(self) -> Segment {
        Segment::ordered(self.caret, self.anchor)
    }

    fn boundaries(&mut self) -> (&mut Position, &mut Position) {
        if self.anchor <= self.caret {
            (&mut self.anchor, &mut self.caret)
        } else {
            (&mut self.caret, &mut self.anchor)
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_selection_position_move(
    position: &mut Position,
    insert: bool,
    start: isize,
    length: isize,
    move_equal: bool,
) {
    position.move_edit(insert, start, length, move_equal);
}

#[unsafe(no_mangle)]
extern "C" fn notex_selection_range_move(
    range: &mut Range,
    insert: bool,
    start: isize,
    length: isize,
) {
    let caret_first = range.caret.byte < range.anchor.byte;
    let anchor_first = range.anchor.byte < range.caret.byte;
    range.caret.move_edit(insert, start, length, caret_first);
    range.anchor.move_edit(insert, start, length, anchor_first);
}

#[unsafe(no_mangle)]
extern "C" fn notex_selection_range_intersect(range: &Range, check: &Segment) -> Segment {
    let own = range.segment();
    if own.start > check.end || own.end < check.start {
        Segment {
            start: Position::INVALID,
            end: Position::INVALID,
        }
    } else {
        Segment::ordered(check.start.max(own.start), check.end.min(own.end))
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_selection_range_set(range: &mut Range, point: &Position, start: bool) {
    let (low, high) = range.boundaries();
    if start {
        *low = *point;
        *high = (*high).max(*low);
    } else {
        *high = *point;
        *low = (*low).min(*high);
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_selection_range_trim(range: &mut Range, other: &Range) -> bool {
    let covered = other.segment();
    let (start, end) = range.boundaries();
    if covered.start > *end || covered.end < *start {
        return false;
    }
    if (*start > covered.start && *end < covered.end)
        || (*start < covered.start && *end > covered.end)
    {
        *end = *start;
    } else if *start <= covered.start {
        *end = covered.start;
    } else {
        *start = covered.end;
    }
    *start == *end
}

#[unsafe(no_mangle)]
extern "C" fn notex_selection_range_truncate(range: &mut Range, limit: isize) {
    range.anchor.truncate(limit);
    range.caret.truncate(limit);
}

#[unsafe(no_mangle)]
extern "C" fn notex_selection_range_minimize_virtual(range: &mut Range) {
    if range.caret.byte == range.anchor.byte {
        let space = range.caret.virtual_space.min(range.anchor.virtual_space);
        if space >= 0 {
            range.caret.virtual_space = space;
            range.anchor.virtual_space = space;
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_selection_range_backspace_virtual(range: &mut Range) -> bool {
    let space = range.caret.virtual_space;
    if space > 0 {
        range.caret.virtual_space = space - 1;
        range.anchor.virtual_space = space - 1;
    }
    space != 0
}

#[repr(C)]
struct LineEndpoints {
    caret: isize,
    anchor: isize,
}

type LineBoundary = unsafe extern "C" fn(*const std::ffi::c_void, isize, bool) -> isize;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_line_selection(
    caret: Position,
    anchor: Position,
    context: *const std::ffi::c_void,
    boundary: LineBoundary,
) -> LineEndpoints {
    if caret > anchor {
        let anchor = unsafe { boundary(context, anchor.byte, false) };
        let caret = unsafe { boundary(context, caret.byte, true) };
        LineEndpoints { caret, anchor }
    } else {
        let caret = unsafe { boundary(context, caret.byte, false) };
        let anchor = unsafe { boundary(context, anchor.byte, true) };
        LineEndpoints { caret, anchor }
    }
}

#[derive(Clone, Copy)]
#[repr(u32)]
enum MarginLineLookup {
    DocumentLine,
    DocumentStart,
    DisplayStart,
    DisplayEnd,
    OutsideCharacter,
}

type MarginLineBoundary =
    unsafe extern "C" fn(*mut std::ffi::c_void, MarginLineLookup, isize, &mut isize) -> bool;

fn margin_line_selection(
    caret: isize,
    anchor: isize,
    whole_line: bool,
    mut lookup: impl FnMut(MarginLineLookup, isize) -> Option<isize>,
) -> Option<LineEndpoints> {
    use MarginLineLookup::{
        DisplayEnd, DisplayStart, DocumentLine, DocumentStart, OutsideCharacter,
    };

    let (caret, anchor) = if whole_line {
        let caret_line = lookup(DocumentLine, caret)?;
        let anchor_line = lookup(DocumentLine, anchor)?;
        if anchor <= caret {
            let end = if anchor == caret {
                anchor_line
            } else {
                caret_line
            };
            let caret = lookup(DocumentStart, end.wrapping_add(1))?;
            let anchor = lookup(DocumentStart, anchor_line)?;
            (caret, anchor)
        } else {
            let caret = lookup(DocumentStart, caret_line)?;
            let anchor = lookup(DocumentStart, anchor_line.wrapping_add(1))?;
            (caret, anchor)
        }
    } else if anchor <= caret {
        let end = lookup(DisplayEnd, caret)?;
        let caret = lookup(OutsideCharacter, end.wrapping_add(1))?;
        let anchor = lookup(DisplayStart, anchor)?;
        (caret, anchor)
    } else {
        let caret = lookup(DisplayStart, caret)?;
        let end = lookup(DisplayEnd, anchor)?;
        let anchor = lookup(OutsideCharacter, end.wrapping_add(1))?;
        (caret, anchor)
    };
    Some(LineEndpoints { caret, anchor })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_margin_line_selection(
    caret: isize,
    anchor: isize,
    whole_line: bool,
    context: *mut std::ffi::c_void,
    boundary: MarginLineBoundary,
) -> LineEndpoints {
    margin_line_selection(caret, anchor, whole_line, |operation, position| {
        let mut result = 0;
        unsafe { boundary(context, operation, position, &mut result) }.then_some(result)
    })
    .unwrap_or(LineEndpoints {
        caret: 0,
        anchor: 0,
    })
}

#[derive(Clone, Copy)]
#[repr(u32)]
enum WordSelectionLookup {
    LineEnd,
    LineStart,
    CharacterBefore,
    CharacterAfter,
    WordStart,
    WordEnd,
}

type WordSelectionBoundary =
    unsafe extern "C" fn(*mut std::ffi::c_void, WordSelectionLookup, isize, &mut isize) -> bool;

fn word_selection(
    mut position: isize,
    word_start: isize,
    word_end: isize,
    origin: isize,
    mut lookup: impl FnMut(WordSelectionLookup, isize) -> Option<isize>,
) -> Option<LineEndpoints> {
    use WordSelectionLookup::{
        CharacterAfter, CharacterBefore, LineEnd, LineStart, WordEnd, WordStart,
    };

    let (caret, anchor) = if position < word_start {
        if lookup(LineEnd, position)? == 0 {
            position = lookup(CharacterAfter, position.wrapping_add(1))?;
            position = lookup(WordStart, position)?;
        }
        (position, word_end)
    } else if position > word_end {
        if position > lookup(LineStart, position)? {
            position = lookup(CharacterBefore, position.wrapping_sub(1))?;
            position = lookup(WordEnd, position)?;
        }
        (position, word_start)
    } else if position >= origin {
        (word_end, word_start)
    } else {
        (word_start, word_end)
    };
    Some(LineEndpoints { caret, anchor })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_word_selection(
    position: isize,
    word_start: isize,
    word_end: isize,
    origin: isize,
    context: *mut std::ffi::c_void,
    boundary: WordSelectionBoundary,
) -> LineEndpoints {
    word_selection(
        position,
        word_start,
        word_end,
        origin,
        |operation, position| {
            let mut result = 0;
            unsafe { boundary(context, operation, position, &mut result) }.then_some(result)
        },
    )
    .unwrap_or(LineEndpoints {
        caret: 0,
        anchor: 0,
    })
}

const DELETE_WORD_LEFT: u32 = 2335;
const DELETE_WORD_RIGHT: u32 = 2336;
const DELETE_LINE_LEFT: u32 = 2395;
const DELETE_LINE_RIGHT: u32 = 2396;
const DELETE_WORD_RIGHT_END: u32 = 2518;

#[repr(u32)]
enum DeleteBoundary {
    PreviousWordStart,
    NextWordStart,
    NextWordEnd,
    LineStart,
    LineEnd,
}

#[repr(C)]
struct DeleteRange {
    start: isize,
    end: isize,
}

type DeleteBoundaryLookup =
    unsafe extern "C" fn(*mut std::ffi::c_void, DeleteBoundary, isize, &mut isize) -> bool;

#[unsafe(no_mangle)]
extern "C" fn notex_editor_delete_leftwards(message: u32) -> bool {
    matches!(message, DELETE_WORD_LEFT | DELETE_LINE_LEFT)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_delete_range(
    message: u32,
    caret: isize,
    context: *mut std::ffi::c_void,
    boundary: DeleteBoundaryLookup,
) -> DeleteRange {
    use DeleteBoundary::{LineEnd, LineStart, NextWordEnd, NextWordStart, PreviousWordStart};

    let operation = match message {
        DELETE_WORD_LEFT => PreviousWordStart,
        DELETE_WORD_RIGHT => NextWordStart,
        DELETE_WORD_RIGHT_END => NextWordEnd,
        DELETE_LINE_LEFT => LineStart,
        DELETE_LINE_RIGHT => LineEnd,
        _ => return DeleteRange { start: 0, end: 0 },
    };
    let mut other = 0;
    if !unsafe { boundary(context, operation, caret, &mut other) } {
        return DeleteRange { start: 0, end: 0 };
    }
    if notex_editor_delete_leftwards(message) {
        DeleteRange {
            start: other,
            end: caret,
        }
    } else {
        DeleteRange {
            start: caret,
            end: other,
        }
    }
}
