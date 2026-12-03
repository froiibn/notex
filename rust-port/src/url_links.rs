use std::{
    io,
    ops::Range,
    path::Path,
    ptr::null,
};

use quick_xml::{
    Writer,
    events::{BytesEnd, BytesStart, Event},
};

use serde::{Deserialize, Serialize};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::{
            Controls::{
                TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TDF_ALLOW_DIALOG_CANCELLATION,
                TDF_POSITION_RELATIVE_TO_WINDOW, TDF_USE_COMMAND_LINKS,
            },
            Shell::{PathCreateFromUrlW, ShellExecuteW},
            WindowsAndMessaging::{IDCANCEL, PostMessageW, SW_SHOW, SendMessageW, WM_LBUTTONUP},
        },
    },
    core::w,
};

use crate::editor::Editor;

pub const SCN_DOUBLECLICK: u32 = 2006;
pub const DEFAULT_SCHEMES: &str = "svn:// cvs:// git:// imap:// irc:// irc6:// ircs:// ldap:// ldaps:// news: telnet:// gopher:// ssh:// sftp:// smb:// skype: snmp:// spotify: steam:// sms: slack:// chrome:// bitcoin:";
const BUILTIN_SCHEMES: &[&str] = &["ftp://", "http://", "https://", "mailto:", "file://"];
const INDICATOR: usize = 8;
const MAX_SCAN_BYTES: isize = 1024 * 1024;
const MAX_SCHEMES_BYTES: usize = 2048;
const MAX_OPEN_UNITS: usize = 32_767;

const SCI_GETTEXTRANGEFULL: u32 = 2039;
const SCI_STYLEGETFORE: u32 = 2481;
const SCI_INDICSETSTYLE: u32 = 2080;
const SCI_INDICSETALPHA: u32 = 2523;
const SCI_INDICSETHOVERSTYLE: u32 = 2680;
const SCI_INDICSETHOVERFORE: u32 = 2682;
const SCI_INDICSETFLAGS: u32 = 2684;
const SCI_GETFIRSTVISIBLELINE: u32 = 2152;
const SCI_GETLINECOUNT: u32 = 2154;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_POSITIONFROMLINE: u32 = 2167;
const SCI_DOCLINEFROMVISIBLE: u32 = 2221;
const SCI_SETSEL: u32 = 2160;
const SCI_GETTEXTLENGTH: u32 = 2183;
const SCI_LINESONSCREEN: u32 = 2370;
const SCI_POSITIONBEFORE: u32 = 2417;
const SCI_SETINDICATORCURRENT: u32 = 2500;
const SCI_GETINDICATORCURRENT: u32 = 2501;
const SCI_SETINDICATORVALUE: u32 = 2502;
const SCI_GETINDICATORVALUE: u32 = 2503;
const SCI_INDICATORFILLRANGE: u32 = 2504;
const SCI_INDICATORCLEARRANGE: u32 = 2505;
const SCI_INDICATORVALUEAT: u32 = 2507;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_SETEMPTYSELECTION: u32 = 2556;

pub const COPY_LINK: u16 = 42082;
const STYLE_DEFAULT: usize = 32;
const INDIC_PLAIN: isize = 0;
const INDIC_HIDDEN: isize = 5;
const INDIC_FULLBOX: isize = 16;
const INDIC_EXPLORERLINK: isize = 23;
const SC_INDICFLAG_VALUEFORE: isize = 1;
const SC_INDICVALUEBIT: usize = 0x100_0000;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Mode {
    Off,
    NoUnderline,
    #[default]
    Underline,
    NoUnderlineBox,
    UnderlineBox,
}

impl Mode {
    pub fn from_legacy(value: u32) -> Option<Self> {
        [
            Self::Off,
            Self::NoUnderline,
            Self::Underline,
            Self::NoUnderlineBox,
            Self::UnderlineBox,
        ]
        .get(value as usize)
        .copied()
    }
}

pub fn validate_schemes(schemes: &str) -> io::Result<()> {
    if schemes.len() > MAX_SCHEMES_BYTES
        || schemes
            .split_ascii_whitespace()
            .any(|scheme| !valid_scheme(scheme))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Enter space-separated URL schemes ending in : or ://.",
        ));
    }
    Ok(())
}

fn valid_scheme(scheme: &str) -> bool {
    scheme.split_once(':').is_some_and(|(name, suffix)| {
        name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            && name.bytes().all(is_scheme_byte)
            && matches!(suffix, "" | "//")
    })
}

fn is_scheme_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.')
}

pub fn configure(editor: &Editor, mode: Mode, hover_foreground: Option<u32>) {
    let view = View(editor.hwnd());
    let normal = match mode {
        Mode::Underline | Mode::UnderlineBox => INDIC_PLAIN,
        _ => INDIC_HIDDEN,
    };
    let hover = match mode {
        Mode::Off => INDIC_HIDDEN,
        Mode::NoUnderlineBox | Mode::UnderlineBox => INDIC_FULLBOX,
        _ => INDIC_EXPLORERLINK,
    };
    view.send(SCI_INDICSETSTYLE, INDICATOR, normal);
    view.send(SCI_INDICSETHOVERSTYLE, INDICATOR, hover);
    view.send(SCI_INDICSETALPHA, INDICATOR, 70);
    view.send(
        SCI_INDICSETFLAGS,
        INDICATOR,
        if mode == Mode::Off {
            0
        } else {
            SC_INDICFLAG_VALUEFORE
        },
    );
    view.send(
        SCI_INDICSETHOVERFORE,
        INDICATOR,
        hover_foreground.unwrap_or(0xff_0000) as isize,
    );
}

pub fn refresh(editor: &Editor, mode: Mode, schemes: &str) {
    let view = View(editor.hwnd());
    let document_end = view.get(SCI_GETTEXTLENGTH, 0);
    if document_end <= 0 {
        return;
    }
    let _indicator = Indicator::select(view);
    if mode == Mode::Off {
        view.clear(0..document_end);
        return;
    }
    let first = view.get(SCI_GETFIRSTVISIBLELINE, 0).max(0);
    let screen_lines = view.get(SCI_LINESONSCREEN, 0).max(1);
    let last_line = view.get(SCI_GETLINECOUNT, 0).saturating_sub(1);
    let start_line = view
        .get(SCI_DOCLINEFROMVISIBLE, first as usize)
        .clamp(0, last_line);
    let end_line = view
        .get(SCI_DOCLINEFROMVISIBLE, (first + screen_lines) as usize)
        .clamp(start_line, last_line)
        + 1;
    let start = view.get(SCI_POSITIONFROMLINE, start_line as usize);
    let end = if end_line > last_line {
        document_end
    } else {
        view.get(SCI_POSITIONFROMLINE, end_line as usize)
    };
    if start < 0 || end <= start {
        return;
    }
    let clipped_end = view.scan_end(start, end);
    view.clear(start..clipped_end);
    let Some(text) = view.text(start..clipped_end) else {
        return;
    };
    for link in find_links_in_bytes(&text, schemes, clipped_end == end) {
        view.send(
            SCI_INDICATORFILLRANGE,
            start as usize + link.start,
            (link.end - link.start) as isize,
        );
    }
}

pub fn link_at(editor: &Editor, position: isize, schemes: &str) -> Option<String> {
    let view = View(editor.hwnd());
    if position < 0 || view.send(SCI_INDICATORVALUEAT, INDICATOR, position) == 0 {
        return None;
    }
    let line = view.get(SCI_LINEFROMPOSITION, position as usize);
    let start = view.get(SCI_POSITIONFROMLINE, line as usize);
    let next = view.get(SCI_POSITIONFROMLINE, line as usize + 1);
    let end = if next <= start {
        view.get(SCI_GETTEXTLENGTH, 0)
    } else {
        next
    };
    let clipped_end = view.scan_end(start, end);
    if position >= clipped_end {
        return None;
    }
    let text = view.text(start..clipped_end)?;
    let offset = (position - start) as usize;
    let link = find_links_in_bytes(&text, schemes, clipped_end == end)
        .into_iter()
        .find(|range| range.contains(&offset))?;
    String::from_utf8(text[link].to_vec()).ok()
}

pub fn copy_at_caret(owner: HWND, editor: &Editor, schemes: &str) -> io::Result<()> {
    let view = View(editor.hwnd());
    let caret = view.get(SCI_GETCURRENTPOS, 0);
    if let Some(link) = link_at(editor, caret, schemes) {
        crate::navigation::write_clipboard(owner, &link)?;
        view.send(SCI_SETEMPTYSELECTION, caret as usize, 0);
    }
    Ok(())
}

pub fn activate(
    owner: HWND,
    editor: &Editor,
    position: isize,
    modifiers: i32,
    mode: Mode,
    schemes: &str,
) -> io::Result<bool> {
    if modifiers != 0 || mode == Mode::Off {
        return Ok(false);
    }
    let Some(url) = link_at(editor, position, schemes) else {
        return Ok(false);
    };
    let (scheme, _) = url.split_once(':').unwrap_or_default();
    if ["javascript", "vbscript", "data"]
        .iter()
        .any(|denied| scheme.eq_ignore_ascii_case(denied))
    {
        return Ok(false);
    }
    let Some(wide) = wide_url(&url) else {
        return Ok(false);
    };
    let view = View(editor.hwnd());
    unsafe { PostMessageW(view.0, WM_LBUTTONUP, 0, 0) };
    view.send(SCI_SETSEL, position as usize, position);
    if is_remote_file(&url, &wide) && !approve_network_link(owner, &url)? {
        return Ok(true);
    }
    shell_open(owner, &wide)?;
    Ok(true)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum NetworkAction {
    #[default]
    Ask,
    Skip,
    Open,
}

const NETWORK_RULES: &str = "serverWhiteList.xml";
const NETWORK_SKIP_ALWAYS: i32 = 101;
const NETWORK_OPEN_ONCE: i32 = 102;
const NETWORK_OPEN_HOST: i32 = 103;
const NETWORK_OPEN_ALWAYS: i32 = 104;

#[derive(Default)]
struct NetworkRules {
    action: NetworkAction,
    hosts: Vec<String>,
}

impl NetworkRules {
    fn load(profile: &Path) -> io::Result<Self> {
        crate::shortcuts_xml::read_profile(profile, NETWORK_RULES, |root| {
            let Some(action) = root.children("NetworkPathsAlwaysAction").next() else {
                return Ok(Self::default());
            };
            let action = match action.attribute("value")?.as_deref() {
                Some("!") => NetworkAction::Skip,
                Some("*") => NetworkAction::Open,
                Some("?") => NetworkAction::Ask,
                _ => return Ok(Self::default()),
            };
            let mut hosts = Vec::new();
            for entry in root.children("ServerAllowed") {
                if let Some(host) = entry.attribute("name")?.filter(|host| !host.is_empty()) {
                    hosts.push(host);
                }
            }
            Ok(Self { action, hosts })
        })
    }

    fn effective_action(&self, host: Option<&str>) -> NetworkAction {
        if self.action == NetworkAction::Ask
            && host.is_some_and(|host| {
                self.hosts
                    .iter()
                    .any(|entry| host.eq_ignore_ascii_case(entry))
            })
        {
            NetworkAction::Open
        } else {
            self.action
        }
    }

    fn save(&self, path: &Path, approval: &crate::document::SaveTarget) -> io::Result<()> {
        let mut writer = Writer::new(Vec::new());
        writer.write_event(Event::Start(BytesStart::new("NotepadPlus")))?;
        let mut action = BytesStart::new("NetworkPathsAlwaysAction");
        action.push_attribute((
            "value",
            match self.action {
                NetworkAction::Ask => "?",
                NetworkAction::Skip => "!",
                NetworkAction::Open => "*",
            },
        ));
        writer.write_event(Event::Empty(action))?;
        for host in &self.hosts {
            let mut node = BytesStart::new("ServerAllowed");
            crate::shortcuts_xml::put_attribute(&mut node, "name", host)?;
            writer.write_event(Event::Empty(node))?;
        }
        writer.write_event(Event::End(BytesEnd::new("NotepadPlus")))?;
        crate::document::save_bytes(path, &writer.into_inner(), Some(approval))
    }
}

fn allowlist_host(url: &str) -> Option<&str> {
    // Match the legacy standard file://server/share spelling. The server name
    // must be unambiguous before it can become a durable trust rule.
    url.get(..7)
        .filter(|prefix| prefix.eq_ignore_ascii_case("file://"))
        .and_then(|_| url[7..].split_once(['/', '\\']))
        .map(|(host, _)| host)
        .filter(|host| {
            !host.is_empty()
                && !host
                    .chars()
                    .any(|c| c.is_control() || matches!(c, ':' | '%' | '@'))
        })
}

fn approve_network_link(owner: HWND, url: &str) -> io::Result<bool> {
    let profile = crate::identity::profile_dir();
    let host = allowlist_host(url);
    let mut rules = NetworkRules::default();
    let save = profile.and_then(|profile| {
        let path = profile.join(NETWORK_RULES);
        let approval = crate::document::SaveTarget::capture(&path).ok();
        rules = NetworkRules::load(&profile).unwrap_or_default();
        approval.map(|approval| (path, approval))
    });
    match rules.effective_action(host) {
        NetworkAction::Skip => return Ok(false),
        NetworkAction::Open => return Ok(true),
        NetworkAction::Ask => {}
    }
    let decision = network_dialog(owner, url, save.is_some(), host.is_some())?;
    if decision == NETWORK_OPEN_ONCE {
        return Ok(true);
    }
    let Some((path, stamp)) = save else {
        return Ok(false);
    };
    match decision {
        NETWORK_SKIP_ALWAYS => rules.action = NetworkAction::Skip,
        NETWORK_OPEN_ALWAYS => rules.action = NetworkAction::Open,
        NETWORK_OPEN_HOST => {
            let Some(host) = host else {
                return Ok(false);
            };
            rules.hosts.push(host.to_owned());
        }
        _ => return Ok(false),
    }
    rules.save(&path, &stamp)?;
    Ok(decision != NETWORK_SKIP_ALWAYS)
}

fn network_dialog(owner: HWND, url: &str, persistent: bool, host: bool) -> io::Result<i32> {
    let content: Vec<_> = url.encode_utf16().chain([0]).collect();
    let mut buttons = vec![
        TASKDIALOG_BUTTON {
            nButtonID: IDCANCEL,
            pszButtonText: w!("Skip once"),
        },
        TASKDIALOG_BUTTON {
            nButtonID: NETWORK_OPEN_ONCE,
            pszButtonText: w!("Open once"),
        },
    ];
    if persistent {
        if host {
            buttons.push(TASKDIALOG_BUTTON {
                nButtonID: NETWORK_OPEN_HOST,
                pszButtonText: w!("Always open from this server"),
            });
        }
        buttons.extend([
            TASKDIALOG_BUTTON {
                nButtonID: NETWORK_SKIP_ALWAYS,
                pszButtonText: w!("Always skip network links"),
            },
            TASKDIALOG_BUTTON {
                nButtonID: NETWORK_OPEN_ALWAYS,
                pszButtonText: w!("Always open network links"),
            },
        ]);
    }
    let settings = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: owner,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION
            | TDF_POSITION_RELATIVE_TO_WINDOW
            | TDF_USE_COMMAND_LINKS,
        pszWindowTitle: w!("Open Network Link"),
        pszMainInstruction: w!("Open this network link?"),
        pszContent: content.as_ptr(),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: IDCANCEL,
        ..Default::default()
    };
    crate::confirmation::show(&settings)
}

pub(crate) fn open_url(owner: HWND, url: &str) -> io::Result<()> {
    let wide = wide_url(url).ok_or_else(|| io::Error::other("The URL is invalid or too long"))?;
    shell_open(owner, &wide)
}

fn shell_open(owner: HWND, wide: &[u16]) -> io::Result<()> {
    let result =
        unsafe { ShellExecuteW(owner, w!("open"), wide.as_ptr(), null(), null(), SW_SHOW) };
    if result as isize <= 32 {
        return Err(io::Error::other(format!(
            "Windows could not open the link (error {}).",
            result as isize
        )));
    }
    Ok(())
}

fn wide_url(url: &str) -> Option<Vec<u16>> {
    if url.contains('\0') {
        return None;
    }
    let mut wide: Vec<_> = url.encode_utf16().take(MAX_OPEN_UNITS).collect();
    if wide.len() == MAX_OPEN_UNITS {
        return None;
    }
    wide.push(0);
    Some(wide)
}

fn is_remote_file(url: &str, wide: &[u16]) -> bool {
    if starts_ascii(url.as_bytes(), b"smb://") {
        return true;
    }
    if !starts_ascii(url.as_bytes(), b"file://") {
        return false;
    }
    let local_host = |host: &str| {
        host.eq_ignore_ascii_case("localhost")
            || matches!(host, "." | "127.0.0.1" | "::1" | "[::1]")
            || (host.len() == 2
                && host.as_bytes()[0].is_ascii_alphabetic()
                && matches!(host.as_bytes()[1], b':' | b'|'))
    };
    let rest = &url["file://".len()..];
    let host = rest.split(['/', '\\']).next().unwrap_or_default();
    if !host.is_empty() {
        return !local_host(host);
    }
    let mut path = vec![0u16; MAX_OPEN_UNITS];
    let mut len = path.len() as u32;
    if unsafe { PathCreateFromUrlW(wide.as_ptr(), path.as_mut_ptr(), &mut len, 0) } >= 0
        && len as usize <= path.len()
    {
        let path = String::from_utf16_lossy(&path[..len as usize]);
        if let Some(unc) = path.strip_prefix("\\\\") {
            return !local_host(unc.split(['/', '\\']).next().unwrap_or_default());
        }
    }
    let mut remainder = rest;
    let mut separators = 0;
    while !remainder.is_empty() {
        let width = match remainder.as_bytes() {
            [b'/' | b'\\', ..] => 1,
            [b'%', b'2', b'f' | b'F', ..] | [b'%', b'5', b'c' | b'C', ..] => 3,
            _ => break,
        };
        separators += 1;
        remainder = &remainder[width..];
    }
    if separators >= 2 {
        let host = remainder.split(['/', '\\']).next().unwrap_or_default();
        return !local_host(host);
    }
    false
}

fn find_links_in_bytes(bytes: &[u8], extra: &str, complete: bool) -> Vec<Range<usize>> {
    let schemes = parsed_schemes(extra);
    let mut offset = 0;
    let mut links = Vec::new();
    for chunk in bytes.utf8_chunks() {
        let valid = chunk.valid();
        let invalid = chunk.invalid().len();
        links.extend(
            find_links(valid, &schemes, complete || invalid != 0)
                .into_iter()
                .map(|range| offset + range.start..offset + range.end),
        );
        offset += valid.len() + invalid;
    }
    links
}

fn parsed_schemes(extra: &str) -> Vec<&str> {
    let extra = if extra.len() <= MAX_SCHEMES_BYTES {
        extra
    } else {
        ""
    };
    extra
        .split_ascii_whitespace()
        .filter(|scheme| valid_scheme(scheme))
        .collect()
}

fn find_links(text: &str, extras: &[&str], complete: bool) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut links = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let start = index;
        index += 1;
        if !bytes[start].is_ascii_alphabetic()
            || start.checked_sub(1).is_some_and(|before| {
                bytes[before].is_ascii_alphanumeric() || bytes[before] == b'_'
            })
        {
            continue;
        }
        let supported = BUILTIN_SCHEMES
            .iter()
            .copied()
            .chain(extras.iter().copied())
            .find(|scheme| starts_ascii(&bytes[start..], scheme.as_bytes()));
        let Some(supported) = supported else {
            while bytes.get(index).is_some_and(u8::is_ascii_alphanumeric) {
                index += 1;
            }
            continue;
        };
        let payload = start + supported.trim_end_matches('/').len();
        let raw_end = payload + url_end(&text[payload..]);
        // A candidate at the clipped end may continue outside our scan.
        if raw_end == bytes.len() && !complete {
            break;
        }
        if raw_end == payload {
            index = payload;
            continue;
        }
        if !valid_url(&text[start..raw_end]) {
            index = raw_end;
            continue;
        }
        let end = trim_end(bytes, start, raw_end);
        if end > payload {
            links.push(start..end);
        }
        index = end.max(payload);
    }
    links
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configured_schemes_accept_digits_and_punctuation_and_preserve_builtins() {
        let extra = "irc6:// my-app+v2.1:";
        assert!(validate_schemes(extra).is_ok());
        for invalid in [
            "6irc://",
            "my_app://",
            "https://example.org",
            "https:/",
            "bad",
        ] {
            assert!(validate_schemes(invalid).is_err(), "{invalid}");
        }
        let text = "(IRC6://localhost/room) my-app+v2.1:item HTTP://localhost/a";
        let found: Vec<_> = find_links_in_bytes(text.as_bytes(), extra, true)
            .into_iter()
            .map(|range| &text[range])
            .collect();
        assert_eq!(
            found,
            [
                "IRC6://localhost/room",
                "my-app+v2.1:item",
                "HTTP://localhost/a"
            ]
        );
        let found: Vec<_> = find_links_in_bytes(text.as_bytes(), "", true)
            .into_iter()
            .map(|range| &text[range])
            .collect();
        assert_eq!(found, ["HTTP://localhost/a"]);
    }

    #[test]
    fn invalid_utf8_does_not_hide_other_urls_in_the_visible_text() {
        let bytes = b"\xff https://localhost/a\0\xc3 https://localhost/b";
        let links = find_links_in_bytes(bytes, "", true);
        let found: Vec<_> = links.into_iter().map(|range| &bytes[range]).collect();
        assert_eq!(found, [b"https://localhost/a", b"https://localhost/b"]);
    }

    #[test]
    fn legacy_network_policy_only_uses_explicit_rules() -> io::Result<()> {
        let profile =
            std::env::temp_dir().join(format!("notex-network-policy-{}", std::process::id()));
        let file = profile.join("serverWhiteList.xml");
        std::fs::create_dir_all(&profile)?;
        let policy = |url| {
            NetworkRules::load(&profile)
                .unwrap()
                .effective_action(allowlist_host(url))
        };
        assert_eq!(policy("file://HOST/share"), NetworkAction::Ask);
        for (text, expected) in [
            ("?", NetworkAction::Open),
            ("!", NetworkAction::Skip),
            ("*", NetworkAction::Open),
            ("invalid", NetworkAction::Ask),
        ] {
            std::fs::write(
                &file,
                format!(
                    r#"<NotepadPlus><NetworkPathsAlwaysAction value="{text}"/><ServerAllowed name="host"/></NotepadPlus>"#
                ),
            )?;
            assert_eq!(policy("file://HOST/share"), expected);
            if text == "?" {
                assert_eq!(policy("file://HOST.example/share"), NetworkAction::Ask);
                assert_eq!(policy("smb://HOST/share"), NetworkAction::Ask);
            }
        }
        std::fs::remove_file(file)?;
        std::fs::remove_dir(profile)
    }
}

fn starts_ascii(text: &[u8], prefix: &[u8]) -> bool {
    text.get(..prefix.len())
        .is_some_and(|text| text.eq_ignore_ascii_case(prefix))
}

fn url_end(payload: &str) -> usize {
    enum State {
        Path,
        Query,
        QueryDelimiter,
        QueryQuoted(char),
        AfterQuote,
        Fragment,
    }
    use State::*;
    let mut state = Path;
    for (index, byte) in payload.char_indices() {
        state = match state {
            Path if byte == '?' => Query,
            Path | Query if byte == '#' => Fragment,
            Path if url_text(byte) => Path,
            Query if query_delimiter(byte) => QueryDelimiter,
            Query if url_text(byte) => Query,
            QueryDelimiter => match byte {
                '\'' | '"' | '\u{0060}' => QueryQuoted(byte),
                '(' => QueryQuoted(')'),
                '[' => QueryQuoted(']'),
                '{' => QueryQuoted('}'),
                byte if url_text(byte) => Query,
                _ => return index,
            },
            QueryQuoted(close) if byte >= ' ' => {
                if byte == close {
                    AfterQuote
                } else {
                    QueryQuoted(close)
                }
            }
            AfterQuote if query_delimiter(byte) => QueryDelimiter,
            Fragment if byte == '?' || url_text(byte) => Fragment,
            _ => return index,
        };
    }
    payload.len()
}

fn query_delimiter(byte: char) -> bool {
    matches!(byte, '&' | '+' | '=' | ';')
}

fn url_text(character: char) -> bool {
    character > ' '
        && !matches!(
            character,
            '"' | '#' | '<' | '>' | '{' | '}' | '?' | '\u{007f}' | '\u{00a0}' | '\u{2002}'
                ..='\u{200b}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
        )
}

fn trim_end(text: &[u8], start: usize, mut end: usize) -> usize {
    if start > 0 && matches!(text[start - 1], b'\'' | b'\x60') && text[start - 1] == text[end - 1] {
        end -= 1;
    }
    while end > start + 1 {
        let byte = text[end - 1];
        if b".,:;?!#".contains(&byte) {
            end -= 1;
            continue;
        }
        let open = match byte {
            b')' => b'(',
            b']' => b'[',
            _ => break,
        };
        let mut depth = 0isize;
        for &previous in text[start..end - 1].iter().rev() {
            if previous == byte {
                depth += 1;
            } else if previous == open {
                if depth == 0 {
                    return end;
                }
                depth -= 1;
            }
        }
        if depth != 0 {
            break;
        }
        end -= 1;
    }
    end
}

fn valid_url(url: &str) -> bool {
    let Some(wide) = wide_url(url) else {
        return false;
    };
    let mut components = UrlComponents {
        size: std::mem::size_of::<UrlComponents>() as u32,
        ..Default::default()
    };
    unsafe { InternetCrackUrlW(wide.as_ptr(), (wide.len() - 1) as u32, 0, &mut components) != 0 }
}

#[repr(C)]
#[derive(Default)]
struct UrlComponents {
    size: u32,
    scheme: *mut u16,
    scheme_len: u32,
    scheme_kind: i32,
    host: *mut u16,
    host_len: u32,
    port: u16,
    user: *mut u16,
    user_len: u32,
    password: *mut u16,
    password_len: u32,
    path: *mut u16,
    path_len: u32,
    extra: *mut u16,
    extra_len: u32,
}

#[link(name = "wininet")]
unsafe extern "system" {
    fn InternetCrackUrlW(
        url: *const u16,
        length: u32,
        flags: u32,
        components: *mut UrlComponents,
    ) -> i32;
}

#[derive(Clone, Copy)]
struct View(HWND);

impl View {
    fn scan_end(self, start: isize, end: isize) -> isize {
        let limit = start.saturating_add(MAX_SCAN_BYTES);
        if limit < end {
            // The byte budget may fall inside a UTF-8 character.
            self.get(SCI_POSITIONBEFORE, limit as usize).max(start)
        } else {
            end
        }
    }

    fn text(self, range: Range<isize>) -> Option<Vec<u8>> {
        let length = usize::try_from(range.end - range.start).ok()?;
        let mut bytes = vec![0; length + 1];
        let data = TextRange {
            start: range.start,
            end: range.end,
            text: bytes.as_mut_ptr(),
        };
        self.send(SCI_GETTEXTRANGEFULL, 0, (&raw const data) as isize);
        bytes.truncate(length);
        Some(bytes)
    }

    fn clear(self, range: Range<isize>) {
        self.send(
            SCI_INDICATORCLEARRANGE,
            range.start as usize,
            range.end - range.start,
        );
    }

    fn get(self, message: u32, wparam: WPARAM) -> isize {
        self.send(message, wparam, 0)
    }

    fn send(self, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
        unsafe { SendMessageW(self.0, message, wparam, lparam) }
    }
}

#[repr(C)]
struct TextRange {
    start: isize,
    end: isize,
    text: *mut u8,
}

struct Indicator {
    view: View,
    number: usize,
    value: usize,
}

impl Indicator {
    fn select(view: View) -> Self {
        let number = view.get(SCI_GETINDICATORCURRENT, 0) as usize;
        let value = view.get(SCI_GETINDICATORVALUE, 0) as usize;
        let foreground = view.get(SCI_STYLEGETFORE, STYLE_DEFAULT) as usize & 0xff_ffff;
        view.send(SCI_SETINDICATORCURRENT, INDICATOR, 0);
        view.send(SCI_SETINDICATORVALUE, SC_INDICVALUEBIT | foreground, 0);
        Self {
            view,
            number,
            value,
        }
    }
}

impl Drop for Indicator {
    fn drop(&mut self) {
        self.view.send(SCI_SETINDICATORCURRENT, self.number, 0);
        self.view.send(SCI_SETINDICATORVALUE, self.value, 0);
    }
}
