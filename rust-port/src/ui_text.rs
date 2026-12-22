//! Interface texts in Korean and English. The code states every text in English; this
//! module replaces it where it reaches the screen: dialogs in `dark_mode::style_dialog`,
//! menus through `translate_menu`, messages and status texts through `tr`.
//!
//! `korean.rs` holds the translations. A label is looked up without its mnemonic (`&`),
//! its shortcut after a tab and a trailing ellipsis; they are put back afterwards, the
//! mnemonic in the Korean form `찾기(&F)`.
use std::{
    borrow::Cow,
    cell::RefCell,
    collections::HashMap,
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering},
    },
};

use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

mod korean;

static KOREAN: AtomicBool = AtomicBool::new(false);

/// Chosen once at startup, before any window text is created.
pub fn use_korean(korean: bool) {
    KOREAN.store(korean, Ordering::Relaxed);
}

pub fn korean() -> bool {
    KOREAN.load(Ordering::Relaxed)
}

/// The text in the interface language. A text without a translation stays as it is.
pub fn tr(text: &str) -> Cow<'_, str> {
    if !korean() {
        return Cow::Borrowed(text);
    }
    label(text)
        .or_else(|| message(text))
        .map_or(Cow::Borrowed(text), Cow::Owned)
}

/// `tr` for a static wide literal. The translation lives as long as the process.
pub fn tr_w(text: *const u16) -> *const u16 {
    thread_local! { static TEXTS: RefCell<HashMap<usize, *const u16>> = RefCell::default(); }
    if !korean() || text.is_null() {
        return text;
    }
    TEXTS.with_borrow_mut(|texts| {
        *texts.entry(text as usize).or_insert_with(|| {
            let mut length = 0;
            // The callers pass `w!` literals.
            let units = unsafe {
                while *text.add(length) != 0 {
                    length += 1;
                }
                std::slice::from_raw_parts(text, length)
            };
            match tr(&String::from_utf16_lossy(units)) {
                Cow::Borrowed(_) => text,
                Cow::Owned(translated) => Box::leak(wide(&translated).into_boxed_slice()).as_ptr(),
            }
        })
    })
}

/// `tr` for every line of a text that lists values.
pub fn tr_lines(text: &str) -> String {
    text.split('\n').map(tr).collect::<Vec<_>>().join("\n")
}

/// The filter of a common file dialog: pairs of a name, which is translated, and a pattern.
pub fn file_filter(pairs: &str) -> Vec<u16> {
    let parts = pairs.split_terminator('\0').enumerate();
    wide(&parts.map(|(index, part)| if index % 2 == 0 { tr(part) } else { part.into() } + "\0").collect::<String>())
}

/// Translates the caption of a window and the labels of its static texts and buttons.
/// Fields keep their text: it belongs to the user.
pub fn translate_window(window: HWND) {
    if !korean() {
        return;
    }
    translate_text(window);
    let mut child = unsafe { GetWindow(window, GW_CHILD) };
    while !child.is_null() {
        let mut class = [0u16; 16];
        let length = unsafe { GetClassNameW(child, class.as_mut_ptr(), class.len() as i32) };
        let class = String::from_utf16_lossy(&class[..length.max(0) as usize]);
        if class.eq_ignore_ascii_case("static") || class.eq_ignore_ascii_case("button") {
            translate_text(child);
        }
        child = unsafe { GetWindow(child, GW_HWNDNEXT) };
    }
}

fn translate_text(window: HWND) {
    let mut text = [0u16; 512];
    let length = unsafe { GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32) };
    // A text that fills the buffer is cut off and not a label.
    if length <= 0 || length as usize >= text.len() - 1 {
        return;
    }
    if let Some(translated) = label(&String::from_utf16_lossy(&text[..length as usize])) {
        unsafe { SetWindowTextW(window, wide(&translated).as_ptr()) };
    }
}

/// Translates the items of a menu and its submenus that are still in English.
pub fn translate_menu(menu: HMENU) {
    if !korean() {
        return;
    }
    for position in 0..unsafe { GetMenuItemCount(menu) }.max(0) as u32 {
        let mut text = [0u16; 512];
        let mut item = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_STRING | MIIM_SUBMENU | MIIM_FTYPE,
            dwTypeData: text.as_mut_ptr(),
            cch: text.len() as u32,
            ..Default::default()
        };
        if unsafe { GetMenuItemInfoW(menu, position, 1, &mut item) } == 0 {
            continue;
        }
        if item.fType & (MFT_BITMAP | MFT_OWNERDRAW | MFT_SEPARATOR) == 0
            && let Some(translated) = label(&String::from_utf16_lossy(&text[..item.cch as usize]))
        {
            let mut translated = wide(&translated);
            let update = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_STRING,
                dwTypeData: translated.as_mut_ptr(),
                ..Default::default()
            };
            unsafe { SetMenuItemInfoW(menu, position, 1, &update) };
        }
        if !item.hSubMenu.is_null() {
            translate_menu(item.hSubMenu);
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn exact(text: &str) -> Option<&'static str> {
    korean::LABELS
        .binary_search_by(|&(english, _)| english.cmp(text))
        .ok()
        .map(|index| korean::LABELS[index].1)
}

fn label(text: &str) -> Option<String> {
    let (name, shortcut) = text.find('\t').map_or((text, ""), |tab| text.split_at(tab));
    let (name, mnemonic) = split_mnemonic(name);
    let (translated, ending) = match exact(&name) {
        Some(translated) => (translated, ""),
        None => ["...", "…"].into_iter().find_map(|ending| {
            Some((exact(name.strip_suffix(ending)?)?, ending))
        })?,
    };
    let Some(key) = mnemonic else {
        return Some(format!("{translated}{ending}{shortcut}"));
    };
    let (body, colon) = translated.strip_suffix(':').map_or((translated, ""), |body| (body, ":"));
    Some(format!("{body}(&{}){colon}{ending}{shortcut}", key.to_ascii_uppercase()))
}

/// The label without its mnemonic marker, and the mnemonic. `&&` is a literal ampersand
/// and stays doubled.
fn split_mnemonic(text: &str) -> (Cow<'_, str>, Option<char>) {
    let mut from = 0;
    while let Some(offset) = text[from..].find('&') {
        let at = from + offset;
        match text[at + 1..].chars().next() {
            Some('&') => from = at + 2,
            Some(key) => return (Cow::Owned(format!("{}{}", &text[..at], &text[at + 1..])), Some(key)),
            None => break,
        }
    }
    (Cow::Borrowed(text), None)
}

struct Pattern {
    /// Literal parts around the placeholders: always one more than there are placeholders.
    parts: Vec<&'static str>,
    /// What each placeholder accepts: `{}` any text, `{#}` a number, `{*}` a text that is
    /// translated itself.
    kinds: Vec<u8>,
    korean: &'static str,
}

/// Longer literal text first: `{} of {} selected` is tried before `{} of {}`.
static PATTERNS: LazyLock<Vec<Pattern>> = LazyLock::new(|| {
    let mut patterns: Vec<_> = korean::MESSAGES
        .iter()
        .map(|&(english, korean)| {
            let (mut parts, mut kinds, mut rest) = (Vec::new(), Vec::new(), english);
            while let Some((part, tail)) = rest.split_once('{') {
                parts.push(part);
                let kind = tail.as_bytes()[0];
                kinds.push(kind);
                rest = &tail[if kind == b'}' { 1 } else { 2 }..];
            }
            parts.push(rest);
            Pattern { parts, kinds, korean }
        })
        .collect();
    patterns.sort_by_key(|pattern| {
        std::cmp::Reverse(pattern.parts.iter().map(|part| part.len()).sum::<usize>())
    });
    patterns
});

fn message(text: &str) -> Option<String> {
    PATTERNS.iter().find_map(|pattern| {
        let captures = pattern.captures(text)?;
        let mut translated = pattern.korean.to_owned();
        // From the last one, so a captured text that looks like a placeholder is not replaced.
        let mut places: Vec<_> = (0..captures.len())
            .filter_map(|index| Some((pattern.korean.find(&format!("{{{index}}}"))?, index)))
            .collect();
        places.sort_unstable();
        for (at, index) in places.into_iter().rev() {
            let value = if pattern.kinds[index] == b'*' { tr(captures[index]) } else { captures[index].into() };
            translated.replace_range(at..at + 3, &value);
        }
        Some(translated)
    })
}

impl Pattern {
    fn captures<'a>(&self, text: &'a str) -> Option<Vec<&'a str>> {
        let mut rest = text.strip_prefix(self.parts[0])?;
        let last = self.parts.len() - 1;
        let mut captures = Vec::with_capacity(last);
        for (index, part) in self.parts.iter().enumerate().skip(1) {
            let end = if index == last {
                rest.len().checked_sub(part.len()).filter(|_| rest.ends_with(part))?
            } else {
                rest.find(part)?
            };
            let capture = &rest[..end];
            let number = || capture.bytes().all(|byte| byte.is_ascii_digit() || byte == b',');
            if capture.is_empty() || self.kinds[index - 1] == b'#' && !number() {
                return None;
            }
            captures.push(capture);
            rest = &rest[end + part.len()..];
        }
        Some(captures)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Korean;
    impl Korean {
        fn on() -> Self {
            use_korean(true);
            Self
        }
    }
    impl Drop for Korean {
        fn drop(&mut self) {
            use_korean(false);
        }
    }

    #[test]
    fn the_table_is_sorted_complete_and_keeps_the_placeholders() {
        for pair in korean::LABELS.windows(2) {
            assert!(pair[0].0 < pair[1].0, "{:?} and {:?} are out of order", pair[0].0, pair[1].0);
        }
        for (english, korean) in korean::LABELS {
            assert!(!english.is_empty() && !korean.trim().is_empty(), "{english:?}");
            assert_eq!(split_mnemonic(english).1, None, "{english:?} is looked up without a mnemonic");
            assert_eq!(split_mnemonic(korean).1, None, "{korean:?} gets the mnemonic of the English label");
            assert_eq!(english.ends_with(':'), korean.ends_with(':'), "{english:?}");
        }
        for (english, korean) in korean::MESSAGES {
            let count = ["{}", "{#}", "{*}"].iter().map(|kind| english.matches(kind).count()).sum();
            assert!(count > 0, "{english:?} belongs to the labels");
            assert_eq!(english.matches('{').count(), count, "{english:?}");
            for index in 0..count {
                assert_eq!(korean.matches(&format!("{{{index}}}")).count(), 1, "{english:?}: {{{index}}}");
            }
            assert_eq!(korean.matches('{').count(), count, "{english:?}");
        }
    }

    #[test]
    fn labels_keep_their_mnemonic_shortcut_and_ending() {
        assert_eq!(tr("&Find...\tCtrl+F"), "&Find...\tCtrl+F");
        let _korean = Korean::on();
        assert_eq!(tr("&Find...\tCtrl+F"), "찾기(&F)...\tCtrl+F");
        assert_eq!(tr("Find"), "찾기");
        assert_eq!(tr("&Find what:"), "찾을 내용(&F):");
        assert_eq!(tr("Not a NoteX text & more"), "Not a NoteX text & more");
        assert_eq!(unsafe { *tr_w(windows_sys::core::w!("Find")) }, '찾' as u16);
    }

    #[test]
    fn messages_carry_their_values_over() {
        let _korean = Korean::on();
        assert_eq!(tr("Ln 3, Col 14"), "줄 3, 열 14");
        assert_eq!(tr("Ln 3, Col 14 (5 selected)"), "줄 3, 열 14 (5자 선택)");
        assert_eq!(tr("1,204 lines · 1 byte"), "1,204줄 · 1바이트");
        assert_eq!(
            tr("Searching · 3 matches · 12 files searched · 0 skipped"),
            "검색 중 · 3개 일치 · 파일 12개 검색 · 0개 건너뜀"
        );
        // A searched text that looks like a placeholder is not replaced.
        assert_eq!(tr("Files · “{2}” · 7 matches"), "파일 · “{2}” · 7개 일치");
    }

    #[test]
    fn a_window_translates_labels_and_leaves_the_users_text() {
        use windows_sys::core::w;
        let _korean = Korean::on();
        unsafe {
            let create = |class, text, style, parent| {
                CreateWindowExW(0, class, text, style, 0, 0, 50, 50, parent, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null())
            };
            let read = |window| {
                let mut text = [0u16; 64];
                let length = GetWindowTextW(window, text.as_mut_ptr(), 64);
                String::from_utf16_lossy(&text[..length as usize])
            };
            let parent = create(w!("STATIC"), w!("Find in Files"), WS_POPUP, std::ptr::null_mut());
            let button = create(w!("BUTTON"), w!("&Replace"), WS_CHILD, parent);
            let field = create(w!("EDIT"), w!("Replace"), WS_CHILD, parent);
            translate_window(parent);
            assert_eq!([read(parent), read(button), read(field)], ["파일에서 찾기", "바꾸기(&R)", "Replace"]);
            DestroyWindow(parent);
        }
    }

    /// The text literals of a source file with the code before each one. Comments and the
    /// test module at the end are left out.
    fn literals(source: &str) -> Vec<(&str, String)> {
        let end = source
            .match_indices("#[cfg(test)]")
            .find(|(at, _)| source[*at..].lines().take(4).any(|line| line.contains("mod ") && line.contains('{')))
            .map_or(source.len(), |(at, _)| at);
        let source = &source[..end];
        let bytes = source.as_bytes();
        let (mut found, mut at) = (Vec::new(), 0);
        while at < bytes.len() {
            match bytes[at] {
                b'/' if bytes.get(at + 1) == Some(&b'/') => {
                    at += source[at..].find('\n').unwrap_or(source.len() - at);
                }
                b'\'' if bytes.get(at + 1) == Some(&b'\\') => {
                    at += 3 + source[at + 3..].find('\'').unwrap_or(0) + 1;
                }
                b'\'' => {
                    let character = source[at + 1..].chars().next().map_or(1, char::len_utf8);
                    let literal = bytes.get(at + 1 + character) == Some(&b'\'');
                    at += if literal { character + 2 } else { 1 };
                }
                b'r' if bytes[at + 1..].starts_with(b"\"") || bytes[at + 1..].starts_with(b"#\"") => {
                    let close = if bytes[at + 1] == b'#' { "\"#" } else { "\"" };
                    let from = at + 1 + close.len();
                    at = from + source[from..].find(close).unwrap_or(0) + close.len();
                }
                b'"' => {
                    let before = source[..at].trim_end();
                    let mut text = String::new();
                    let mut rest = source[at + 1..].char_indices();
                    while let Some((offset, character)) = rest.next() {
                        match character {
                            '"' => {
                                at += offset + 2;
                                break;
                            }
                            '\\' => match rest.next().map(|(_, escaped)| escaped) {
                                Some('n') => text.push('\n'),
                                Some('r') => text.push('\r'),
                                Some('t') => text.push('\t'),
                                Some('\n') => {
                                    while rest.clone().next().is_some_and(|(_, next)| next.is_whitespace()) {
                                        rest.next();
                                    }
                                }
                                Some(escaped) => text.push(escaped),
                                None => break,
                            },
                            _ => text.push(character),
                        }
                    }
                    found.push((before, text));
                }
                _ => at += 1,
            }
        }
        found
    }

    /// Whether the code before a literal hands it to an error, a message or a translation.
    fn reaches_the_screen(before: &str, errors: &[String]) -> bool {
        let mut before = before;
        loop {
            let shorter = ["format!(", "w!(", "&", "Some("]
                .iter()
                .fold(before, |text, end| text.strip_suffix(end).unwrap_or(text).trim_end());
            if shorter == before {
                break;
            }
            before = shorter;
        }
        let argument_of = |call: &str| {
            before.rfind(call).is_some_and(|at| !before[at..].contains([';', '"', '{']))
        };
        let kind = before.strip_suffix(',').is_some_and(|kind| {
            kind.trim_end_matches(char::is_alphanumeric).ends_with("ErrorKind::")
        });
        kind || argument_of("show_error(")
            || argument_of("message_box(")
            || ["tr(", "tr_w(", "tr_lines(", "Error::other(", "pszButtonText:", "pszWindowTitle:", "pszMainInstruction:"]
                .iter()
                .any(|end| before.ends_with(end))
            || errors.iter().any(|name| {
                before.strip_suffix(name.as_str()).is_some_and(|rest| !rest.ends_with(|c: char| c.is_alphanumeric() || c == '_'))
            })
    }

    /// Finds an error or message that was added without its Korean text.
    #[test]
    fn every_message_in_the_source_has_a_korean_text() {
        /// Singular and plural are put together from parts, so the template itself is no text.
        const ASSEMBLED: [&str; 9] = [
            "{} {} in {searched} {} searched.",
            " Skipped {stale} stale {}.",
            " Skipped {unavailable} unavailable source {}.",
            " · {stale} stale or unavailable source{}",
            "{} from {}",
            "{scope} · “{preview}” · {matches} {}",
            "Could not remove the source ({error}) or roll back the copy at {} ({rollback}){location}",
            // Debug information goes into problem reports and stays in English.
            "\r\nLoaded plugins\r\n",
            "Project Panel",
        ];
        fn sources(directory: &std::path::Path, files: &mut Vec<(String, String)>) {
            for entry in std::fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                // The engine and its lexers show nothing, plugins are switched off and the
                // uninstaller runs without the language setting, with texts of its own.
                if ["_lexer.rs", "_tests.rs"].iter().any(|end| name.ends_with(end))
                    || ["plugin", "scintilla", "native_regex", "ui_text", "uninstall"].iter().any(|start| name.starts_with(start))
                    || ["sci", "lexlib"].contains(&name.as_str())
                {
                    continue;
                }
                if path.is_dir() {
                    sources(&path, files);
                } else if name.ends_with(".rs") {
                    files.push((name, std::fs::read_to_string(&path).unwrap()));
                }
            }
        }
        let mut files = Vec::new();
        sources(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
        let _korean = Korean::on();
        let (mut checked, mut missing) = (0, Vec::new());
        for (file, source) in &files {
            // Functions of the file that make an error from a text.
            let errors: Vec<_> = source
                .split("fn ")
                .skip(1)
                .filter(|function| {
                    let head = &function[..function.find('{').unwrap_or(0)];
                    head.contains("-> io::Error") || head.contains("-> Error")
                })
                .map(|function| format!("{}(", &function[..function.find(['(', '<']).unwrap_or(0)]))
                .collect();
            for (before, text) in literals(source) {
                let words = text.split(|c: char| !c.is_ascii_alphabetic()).filter(|word| word.len() > 1).count();
                if words < 2 || !text.contains(' ') || ASSEMBLED.contains(&text.as_str()) || !reaches_the_screen(before, &errors) {
                    continue;
                }
                // Values become a number, which every placeholder accepts.
                let mut sample = text.clone();
                while let Some(open) = sample.find('{') {
                    let Some(close) = sample[open..].find('}') else { break };
                    sample.replace_range(open..=open + close, "1");
                }
                checked += 1;
                if matches!(tr(&sample), Cow::Borrowed(_)) {
                    missing.push(format!("{file}: {text}"));
                }
            }
        }
        assert!(checked > 500, "only {checked} texts were found");
        assert!(missing.is_empty(), "{} texts need an entry in ui_text/korean.rs:\n{}", missing.len(), missing.join("\n"));
    }
}
