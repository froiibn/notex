use std::io;

use windows_sys::Win32::Foundation::HWND;

use super::{
    Query, SCFIND_MATCHCASE, SCFIND_WHOLEWORD, SCI_GETCURRENTPOS, SearchTarget, length,
    mark_search, read_range, select, send, word_or_selection,
};

pub(super) const STYLES: [usize; 5] = [25, 24, 23, 22, 21];
const FIND_MARK: usize = 31;
const SCI_INDICATORVALUEAT: u32 = 2507;
const SCI_INDICATORSTART: u32 = 2508;
const SCI_INDICATOREND: u32 = 2509;

pub(super) fn configure(editor: HWND, colors: [u32; 5]) {
    for (style, color) in STYLES.into_iter().zip(colors) {
        mark_search::configure_indicator(editor, style, color as isize);
    }
}

pub(super) fn is_command(command: u16) -> bool {
    matches!(command, 43022..=43044 | 43055..=43060 | 43062..=43066)
}

pub(super) fn command(command: u16, owner: HWND, editor: HWND) -> io::Result<()> {
    match command {
        43022..=43031 => {
            let offset = usize::from(command - 43022);
            let style = STYLES[offset / 2];
            if offset.is_multiple_of(2) {
                mark_all(editor, style)?;
            } else {
                clear(editor, style);
            }
        }
        43032 => {
            for style in STYLES {
                clear(editor, style);
            }
        }
        43033..=43044 => {
            let offset = usize::from(command - 43033);
            let style = STYLES.get(offset % 6).copied().unwrap_or(FIND_MARK);
            navigate(editor, style, offset < 6);
        }
        43055..=43059 => {
            mark_search::copy_styles(owner, editor, &[STYLES[usize::from(command - 43055)]])?;
        }
        43060 => {
            mark_search::copy_styles(owner, editor, &STYLES)?;
        }
        43062..=43066 => {
            let style = STYLES[usize::from(command - 43062)];
            let _indicator = mark_search::Indicator::set(editor, style);
            mark_search::fill(editor, &word_or_selection(editor));
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn mark_all(editor: HWND, style: usize) -> io::Result<()> {
    let selected = word_or_selection(editor);
    let Some(pattern) = read_range(editor, selected, |bytes| {
        let stop = bytes
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(bytes.len());
        let mut pattern = bytes[..stop].to_vec();
        pattern.push(0);
        pattern
    }) else {
        return Ok(());
    };
    if pattern.len() <= 1 {
        return Ok(());
    }
    let query = Query {
        pattern,
        replacement: Vec::new(),
        flags: legacy_flags()?,
        wrap: true,
        regex: false,
        backward: false,
        in_selection: false,
    };
    let _target = SearchTarget::save(editor);
    let _indicator = mark_search::Indicator::set(editor, style);
    let mut end = length(editor);
    query.scan(editor, 0, &mut end, |found| {
        mark_search::fill(editor, &found);
        Ok(Some(found.end))
    })?;
    Ok(())
}

fn legacy_flags() -> io::Result<usize> {
    let imported = match crate::identity::profile_dir() {
        Some(profile) => crate::shortcuts_xml::read_profile(&profile, "config.xml", |root| {
            if let Some(config) = root.children("GUIConfigs").next() {
                for node in config.children("GUIConfig") {
                    if node.attribute("name")?.as_deref() == Some("MarkAll") {
                        let exact = node.attribute("matchCase")?.as_deref() == Some("yes");
                        let whole = node.attribute("wholeWordOnly")?.as_deref() != Some("no");
                        return Ok(Some((exact, whole)));
                    }
                }
            }
            Ok(None)
        })?,
        None => None,
    };
    let (exact, whole) = imported.unwrap_or((false, true));
    Ok((usize::from(exact) * SCFIND_MATCHCASE) | (usize::from(whole) * SCFIND_WHOLEWORD))
}

fn clear(editor: HWND, style: usize) {
    let _indicator = mark_search::Indicator::set(editor, style);
    mark_search::clear_indicator(editor, 0..length(editor));
}

fn navigate(editor: HWND, style: usize, backward: bool) {
    let length = length(editor);
    if length == 0 {
        return;
    }
    let caret = send(editor, SCI_GETCURRENTPOS, 0, 0).max(0) as usize;
    let value = |position| send(editor, SCI_INDICATORVALUEAT, style, position as isize) != 0;
    let start =
        |position| send(editor, SCI_INDICATORSTART, style, position as isize).max(0) as usize;
    let end = |position| send(editor, SCI_INDICATOREND, style, position as isize).max(0) as usize;
    let mut marked = value(caret);
    let (mut low, mut high) = (start(caret), end(caret));
    if low == 0 && high == length - 1 {
        return;
    }
    let candidate = if backward {
        if low == 0 {
            low = start(length - 1);
            marked = value(length - 1);
        }
        if marked && let Some(previous) = low.checked_sub(1) {
            low = start(previous);
            if low == 0 {
                low = start(length - 1);
            }
        }
        let Some(position) = low.checked_sub(1) else {
            return;
        };
        position
    } else {
        if high >= length {
            high = end(0);
            marked = value(0);
        }
        if marked {
            high = end(high);
            if high >= length {
                high = end(0);
            }
        }
        high
    };
    let range = start(candidate)..end(candidate);
    if !range.is_empty() && range.end <= length && value(range.start) {
        select(editor, range, backward);
    }
}
