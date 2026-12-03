mod api;
mod paths;

use std::{borrow::Cow, collections::BTreeMap, ffi::CString, io, ops::Range};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Controls::NMHDR,
        Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_RETURN, VK_SHIFT, VK_TAB},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{SendMessageW, WM_KEYDOWN, WM_NCDESTROY},
    },
};

use crate::editor::Editor;
use api::{Api, Environment, Keyword, Overload, word_char};

pub const SCN_CHARADDED: u32 = 2001;
pub const SCN_CALLTIPCLICK: u32 = 2021;

/// The prefix of Scintilla's SCNotification used by the completion callbacks.
#[repr(C)]
pub struct CompletionNotification {
    pub nmhdr: NMHDR,
    pub position: isize,
    pub ch: i32,
}

const SCI_GETLENGTH: u32 = 2006;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_GETANCHOR: u32 = 2009;
const SCI_GETTEXTRANGEFULL: u32 = 2039;
const SCI_GOTOPOS: u32 = 2025;
const SCI_AUTOCSHOW: u32 = 2100;
const SCI_AUTOCCANCEL: u32 = 2101;
const SCI_AUTOCACTIVE: u32 = 2102;
const SCI_AUTOCSETSEPARATOR: u32 = 2106;
const SCI_AUTOCSETMAXHEIGHT: u32 = 2210;
const SCI_AUTOCSETCHOOSESINGLE: u32 = 2113;
const SCI_AUTOCSETIGNORECASE: u32 = 2115;
const SCI_GETREADONLY: u32 = 2140;
const SCI_WORDSTARTPOSITION: u32 = 2266;
const SCI_WORDENDPOSITION: u32 = 2267;
const SCI_SETTARGETRANGE: u32 = 2686;
const SCI_REPLACETARGET: u32 = 2194;
const SCI_AUTOCSETCASEINSENSITIVEBEHAVIOUR: u32 = 2634;
const SCI_CALLTIPSHOW: u32 = 2200;
const SCI_CALLTIPCANCEL: u32 = 2201;
const SCI_CALLTIPACTIVE: u32 = 2202;
const SCI_CALLTIPSETHLT: u32 = 2204;
const SCI_CALLTIPSETPOSSTART: u32 = 2214;
const SCI_AUTOCSETTYPESEPARATOR: u32 = 2286;
const SCI_AUTOCSETORDER: u32 = 2660;
const SC_ORDER_PERFORMSORT: usize = 1;

const MAX_CANDIDATES: usize = 128;
const MAX_WORD_BYTES: usize = 256;
const AUTO_WORD_WINDOW: usize = 128 * 1024;
const CALL_CONTEXT_BYTES: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum CompletionMode {
    Language,
    Document,
    Combined,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub mode: Option<CompletionMode>,
    pub trigger_chars: u8,
    pub ignore_numbers: bool,
    pub accept_enter: bool,
    pub accept_tab: bool,
    pub brief: bool,
    pub call_tips: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Some(CompletionMode::Combined),
            trigger_chars: 1,
            ignore_numbers: true,
            accept_enter: true,
            accept_tab: true,
            brief: false,
            call_tips: true,
        }
    }
}

pub fn configure(editor: &Editor, settings: Settings) -> io::Result<()> {
    let data = usize::from(settings.mode.is_some() && !settings.accept_enter)
        | (usize::from(settings.mode.is_some() && !settings.accept_tab) << 1);
    if unsafe { SetWindowSubclass(editor.hwnd(), Some(editor_proc), 1, data) } == 0 {
        return Err(io::Error::other("Could not configure completion keys"));
    }
    Ok(())
}

unsafe extern "system" fn editor_proc(
    view: HWND,
    message: u32,
    key: WPARAM,
    data: LPARAM,
    subclass: usize,
    options: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(view, Some(editor_proc), subclass) };
    }
    if message == WM_KEYDOWN
        && ((key == usize::from(VK_RETURN) && options & 1 != 0)
            || (key == usize::from(VK_TAB) && options & 2 != 0))
        && unsafe {
            GetKeyState(i32::from(VK_CONTROL)) >= 0 && GetKeyState(i32::from(VK_SHIFT)) >= 0
        }
        && send(view, SCI_AUTOCACTIVE, 0, 0) != 0
    {
        send(view, SCI_AUTOCCANCEL, 0, 0);
    }
    unsafe { DefSubclassProc(view, message, key, data) }
}

#[derive(Default)]
pub struct Completion {
    dictionaries: BTreeMap<(isize, Option<String>), Api>,
    custom_language: Option<(isize, String)>,
    tip: Option<ActiveTip>,
}

struct ActiveTip {
    view: HWND,
    lang_id: isize,
    language_name: Option<String>,
    function: String,
    anchor: usize,
    overload: usize,
}

impl Completion {
    pub fn set_custom_language(&mut self, lang_id: isize, name: Option<&str>) {
        if self
            .custom_language
            .as_ref()
            .map(|(id, name)| (*id, name.as_str()))
            != name.map(|name| (lang_id, name))
        {
            self.custom_language = name.map(|name| (lang_id, name.to_owned()));
        }
    }

    pub fn complete_with_settings(
        &mut self,
        editor: &Editor,
        lang_id: isize,
        mode: CompletionMode,
        settings: Settings,
    ) -> io::Result<bool> {
        self.open_list(editor, lang_id, mode, false, settings)
    }

    pub fn complete_path(&mut self, editor: &Editor) -> io::Result<bool> {
        let view = editor.hwnd();
        let current = caret(view);
        if !can_complete(view, current) {
            return Ok(false);
        }
        let (_, context) = text_range(view, current.saturating_sub(paths::MAX_PREFIX)..current)?;
        let Some((prefix, list)) = paths::candidates(&context)? else {
            return Ok(false);
        };
        self.show_list(view, prefix, &list, true)
    }

    pub fn char_added(
        &mut self,
        editor: &Editor,
        lang_id: isize,
        character: char,
        settings: Settings,
    ) -> io::Result<()> {
        if character == '\0'
            || send(editor.hwnd(), SCI_GETREADONLY, 0, 0) != 0
            || matches!(crate::macros::status(), 1 | 3)
        {
            return Ok(());
        }
        let active_tip = self
            .tip
            .as_ref()
            .is_some_and(|tip| tip.view == editor.hwnd())
            && send(editor.hwnd(), SCI_CALLTIPACTIVE, 0, 0) != 0;
        if settings.mode.is_none() && !settings.call_tips && !active_tip {
            return Ok(());
        }
        let environment = self.api(lang_id)?.environment.clone();
        if (active_tip
            || settings.call_tips
                && (character == environment.start || character == environment.separator))
            && self.show_call_tip(editor, lang_id)?
        {
            return Ok(());
        }
        if !environment.word_char(character) {
            send(editor.hwnd(), SCI_AUTOCCANCEL, 0, 0);
            return Ok(());
        }
        if let Some(mode) = settings.mode
            && (settings.brief || send(editor.hwnd(), SCI_AUTOCACTIVE, 0, 0) == 0)
        {
            let opened = self.open_list(editor, lang_id, mode, true, settings)?;
            if !opened && settings.brief {
                send(editor.hwnd(), SCI_AUTOCCANCEL, 0, 0);
            }
        }
        Ok(())
    }

    pub fn show_call_tip(&mut self, editor: &Editor, lang_id: isize) -> io::Result<bool> {
        self.update_tip(editor, lang_id, 0)
    }

    /// A negative step selects the previous overload, a positive step the next.
    pub fn cycle_call_tip(
        &mut self,
        editor: &Editor,
        lang_id: isize,
        direction: isize,
    ) -> io::Result<bool> {
        if self
            .tip
            .as_ref()
            .is_none_or(|tip| tip.view != editor.hwnd())
            || send(editor.hwnd(), SCI_CALLTIPACTIVE, 0, 0) == 0
        {
            return Ok(false);
        }
        self.update_tip(editor, lang_id, direction.signum())
    }

    pub fn cancel(&mut self, editor: &Editor) {
        send(editor.hwnd(), SCI_AUTOCCANCEL, 0, 0);
        self.cancel_tip(editor.hwnd());
    }

    fn api(&mut self, lang_id: isize) -> io::Result<&Api> {
        use std::collections::btree_map::Entry;
        let key = self.api_key(lang_id);
        Ok(match self.dictionaries.entry(key) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let data = Api::load(lang_id, entry.key().1.as_deref())?;
                entry.insert(data)
            }
        })
    }

    fn api_key(&self, lang_id: isize) -> (isize, Option<String>) {
        let name = self
            .custom_language
            .as_ref()
            .filter(|(id, _)| *id == lang_id)
            .map(|(_, name)| name.clone());
        (lang_id, name)
    }

    fn open_list(
        &mut self,
        editor: &Editor,
        lang_id: isize,
        mode: CompletionMode,
        automatic: bool,
        settings: Settings,
    ) -> io::Result<bool> {
        let view = editor.hwnd();
        let caret = caret(view);
        if !can_complete(view, caret) {
            return Ok(false);
        }
        let api = self.api(lang_id)?;
        let (begin, context) = text_range(view, caret.saturating_sub(MAX_WORD_BYTES)..caret)?;
        let word_start = send(view, SCI_WORDSTARTPOSITION, caret, 1) as usize;
        let word_end = send(view, SCI_WORDENDPOSITION, caret, 1) as usize;
        let bare = context
            .get(word_start.saturating_sub(begin)..)
            .unwrap_or_default();
        let prefix = if mode == CompletionMode::Document {
            bare
        } else {
            trailing_word(&context, |ch| api.environment.word_char(ch))
        };
        if prefix.is_empty()
            || prefix.len() >= MAX_WORD_BYTES
            || (begin > 0 && prefix.len() == context.len())
            || (mode != CompletionMode::Language
                && word_end.saturating_sub(word_start) >= MAX_WORD_BYTES)
            || (automatic && prefix.len() < usize::from(settings.trigger_chars.clamp(1, 9)))
        {
            return Ok(false);
        }
        let (document, exclude) = if mode == CompletionMode::Language {
            (String::new(), String::new())
        } else if automatic {
            let length = send(view, SCI_GETLENGTH, 0, 0) as usize;
            (
                text_range(
                    view,
                    caret.saturating_sub(AUTO_WORD_WINDOW)
                        ..caret.saturating_add(AUTO_WORD_WINDOW).min(length),
                )?
                .1,
                text_range(view, word_start..word_end)?.1,
            )
        } else {
            (
                editor
                    .text()
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?,
                text_range(view, word_start..word_end)?.1,
            )
        };
        let limit = if mode == CompletionMode::Language && (!automatic || !settings.brief) {
            api.entries.len()
        } else {
            MAX_CANDIDATES
        };
        let mut choices = candidates(
            api,
            mode,
            prefix,
            &document,
            &exclude,
            settings.ignore_numbers,
            limit,
        );
        let prefix = if choices.is_empty() && !bare.is_empty() && bare != prefix {
            choices = candidates(
                api,
                mode,
                bare,
                &document,
                &exclude,
                settings.ignore_numbers,
                limit,
            );
            bare
        } else {
            prefix
        };
        if choices.is_empty() {
            return Ok(false);
        }
        let ignore_case = api.environment.ignore_case;
        if !automatic && mode == CompletionMode::Document && choices.len() == 1 {
            let word = choices.into_values().next().expect("one candidate");
            self.cancel_tip(view);
            let start = caret - prefix.len();
            send(view, SCI_SETTARGETRANGE, start, caret as isize);
            let length = send(view, SCI_REPLACETARGET, word.len(), word.as_ptr() as isize);
            if let Ok(length) = usize::try_from(length) {
                send(view, SCI_GOTOPOS, start + length, 0);
                return Ok(true);
            }
            return Ok(false);
        }
        let list = CString::new(choices.into_values().collect::<Vec<_>>().join("\n"))
            .expect("validated completion candidates");
        self.show_list(view, prefix.len(), &list, ignore_case)
    }

    fn show_list(
        &mut self,
        view: HWND,
        prefix: usize,
        list: &CString,
        ignore_case: bool,
    ) -> io::Result<bool> {
        self.cancel_tip(view);
        send(view, SCI_AUTOCSETSEPARATOR, b'\n' as usize, 0);
        send(view, SCI_AUTOCSETTYPESEPARATOR, 0x1f, 0);
        send(view, SCI_AUTOCSETIGNORECASE, usize::from(ignore_case), 0);
        send(
            view,
            SCI_AUTOCSETCASEINSENSITIVEBEHAVIOUR,
            usize::from(ignore_case),
            0,
        );
        send(view, SCI_AUTOCSETORDER, SC_ORDER_PERFORMSORT, 0);
        send(view, SCI_AUTOCSETMAXHEIGHT, 8, 0);
        send(view, SCI_AUTOCSETCHOOSESINGLE, 0, 0);
        send(view, SCI_AUTOCSHOW, prefix, list.as_ptr() as isize);
        Ok(send(view, SCI_AUTOCACTIVE, 0, 0) != 0)
    }

    fn update_tip(&mut self, editor: &Editor, lang_id: isize, step: isize) -> io::Result<bool> {
        let view = editor.hwnd();
        let current = caret(view);
        let (begin, context) =
            text_range(view, current.saturating_sub(CALL_CONTEXT_BYTES)..current)?;
        let key = self.api_key(lang_id);
        self.api(lang_id)?;
        let previous = self.tip.take();
        let api = &self.dictionaries[&key];
        let Some((keyword, call)) = call_context(api, lang_id, &context) else {
            self.tip = previous;
            self.cancel_tip(view);
            return Ok(false);
        };
        let anchor = begin + call.position + api.environment.start.len_utf8();
        let previous_index = previous
            .as_ref()
            .filter(|tip| {
                tip.view == view
                    && tip.lang_id == lang_id
                    && tip.language_name == key.1
                    && tip.anchor == anchor
                    && tip.function == keyword.name
            })
            .map(|tip| tip.overload);
        let count = keyword.overloads.len();
        let index =
            (previous_index.unwrap_or(0) as isize + step).rem_euclid(count as isize) as usize;
        let (definition, highlight) = format_tip(keyword, &api.environment, index, call.parameter);
        if previous_index != Some(index) || send(view, SCI_CALLTIPACTIVE, 0, 0) == 0 {
            send(view, SCI_CALLTIPSHOW, anchor, definition.as_ptr() as isize);
            send(view, SCI_CALLTIPSETPOSSTART, anchor, 0);
        }
        send(
            view,
            SCI_CALLTIPSETHLT,
            highlight.start,
            highlight.end as isize,
        );
        let tip = ActiveTip {
            view,
            lang_id,
            language_name: key.1,
            function: keyword.name.clone(),
            anchor,
            overload: index,
        };
        if let Some(other) = previous.filter(|tip| tip.view != view) {
            send(other.view, SCI_CALLTIPCANCEL, 0, 0);
        }
        self.tip = Some(tip);
        Ok(send(view, SCI_CALLTIPACTIVE, 0, 0) != 0)
    }

    fn cancel_tip(&mut self, view: HWND) {
        if self.tip.as_ref().is_some_and(|tip| tip.view == view) {
            self.tip = None;
            send(view, SCI_CALLTIPCANCEL, 0, 0);
        }
    }
}

fn candidates(
    api: &Api,
    mode: CompletionMode,
    prefix: &str,
    document: &str,
    exclude: &str,
    ignore_numbers: bool,
    limit: usize,
) -> BTreeMap<String, String> {
    let key = api.environment.key(prefix);
    let mut choices = BTreeMap::new();
    if mode != CompletionMode::Document {
        for (candidate, entry) in api.entries.range(key.clone()..) {
            if !candidate.starts_with(&key) || choices.len() >= limit {
                break;
            }
            if candidate != &key {
                choices.insert(candidate.clone(), entry.name.clone());
            }
        }
    }
    if mode != CompletionMode::Language
        && choices.len() < MAX_CANDIDATES
        && !(ignore_numbers && prefix.bytes().all(|byte| byte.is_ascii_digit()))
    {
        for word in
            document.split(|ch: char| ch.is_control() || " \t\n\r.,;:\"(){}=<>'+!?[]".contains(ch))
        {
            let word = word.trim_start_matches(|ch| !word_char(ch));
            if word.is_empty()
                || word == exclude
                || word.len() >= MAX_WORD_BYTES
                || word.contains('\x1f')
            {
                continue;
            }
            let candidate = if api.environment.ignore_case {
                Cow::Owned(word.to_lowercase())
            } else {
                Cow::Borrowed(word)
            };
            if candidate != key && candidate.starts_with(&key) {
                choices
                    .entry(candidate.into_owned())
                    .or_insert_with(|| word.to_owned());
                if choices.len() >= MAX_CANDIDATES {
                    break;
                }
            }
        }
    }
    choices
}

fn can_complete(view: HWND, caret: usize) -> bool {
    send(view, SCI_GETREADONLY, 0, 0) == 0 && send(view, SCI_GETANCHOR, 0, 0) as usize == caret
}

fn trailing_word(text: &str, is_word: impl Fn(char) -> bool) -> &str {
    let start = text
        .char_indices()
        .rev()
        .find(|&(_, ch)| !is_word(ch))
        .map_or(0, |(index, ch)| index + ch.len_utf8());
    &text[start..]
}

struct Call {
    opener: char,
    position: usize,
    parameter: usize,
}

fn call_context<'a>(api: &'a Api, lang_id: isize, text: &str) -> Option<(&'a Keyword, Call)> {
    let env = &api.environment;
    let mut frames = Vec::<Call>::new();
    let mut characters = text.char_indices().peekable();
    let mut quote = None;
    let mut escaped = false;
    let mut line_comment = false;
    let mut block_comment = false;
    let slash_comments = matches!(lang_id, 2..=4 | 6 | 19 | 52 | 58 | 81 | 85 | 90);
    let hash_comments = matches!(lang_id, 1 | 21 | 22 | 48 | 53 | 56 | 88 | 91);
    while let Some((position, ch)) = characters.next() {
        let next = characters.peek().map(|&(_, ch)| ch);
        if let Some(delimiter) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == delimiter {
                quote = None;
            }
            continue;
        }
        if line_comment {
            line_comment = !matches!(ch, '\r' | '\n');
            continue;
        }
        if block_comment {
            if ch == '*' && next == Some('/') {
                characters.next();
                block_comment = false;
            }
            continue;
        }
        if (hash_comments && ch == '#') || (slash_comments && ch == '/' && next == Some('/')) {
            line_comment = true;
        } else if slash_comments && ch == '/' && next == Some('*') {
            characters.next();
            block_comment = true;
        } else if matches!(ch, '\'' | '"' | '`') {
            quote = Some(ch);
        } else if ch == env.start || matches!(ch, '[' | '{') {
            frames.push(Call {
                opener: ch,
                position,
                parameter: 0,
            });
        } else if ch == env.stop || matches!(ch, ']' | '}') {
            let expected = if ch == env.stop {
                env.start
            } else if ch == ']' {
                '['
            } else {
                '{'
            };
            if frames.last().is_some_and(|frame| frame.opener == expected) {
                frames.pop();
            }
        } else if ch == env.separator {
            if let Some(frame) = frames.last_mut().filter(|frame| frame.opener == env.start) {
                frame.parameter += 1;
            }
        } else if env.terminal == Some(ch) {
            // A statement delimiter ends incomplete calls at this nesting
            // level, but not a call wrapping an inner braced expression.
            let level = frames.iter().rposition(|frame| frame.opener != env.start);
            frames.truncate(level.map_or(0, |index| index + 1));
        }
    }
    if line_comment || block_comment {
        return None;
    }
    frames
        .into_iter()
        .rev()
        .filter(|frame| frame.opener == env.start)
        .find_map(|frame| {
            let name = trailing_word(text[..frame.position].trim_end(), |ch| env.word_char(ch));
            api.function(name).map(|keyword| (keyword, frame))
        })
}

fn format_tip(
    keyword: &Keyword,
    env: &Environment,
    index: usize,
    parameter: usize,
) -> (CString, Range<usize>) {
    let overload = &keyword.overloads[index];
    let mut text = String::new();
    if keyword.overloads.len() > 1 {
        text.push_str(&format!(
            "\u{1} {} of {} \u{2}\n",
            index + 1,
            keyword.overloads.len()
        ));
    }
    let description = overload
        .description
        .lines()
        .take(10)
        .collect::<Vec<_>>()
        .join("\n");
    let highlight = if let Some((signature, rest, range)) =
        described_signature(keyword, env, overload, &description, parameter)
    {
        let offset = text.len();
        text.push_str(signature);
        text.push_str(rest);
        range.map_or(0..0, |range| (offset + range.start)..(offset + range.end))
    } else {
        if !overload.result.is_empty() {
            text.push_str(&overload.result);
            text.push(' ');
        }
        text.push_str(&keyword.name);
        text.push(env.start);
        let mut highlight = 0..0;
        for (item, argument) in overload.parameters.iter().enumerate() {
            if item > 0 {
                text.push(env.separator);
                text.push(' ');
            }
            let start = text.len();
            text.push_str(argument);
            if item == parameter {
                highlight = start..text.len();
            }
        }
        text.push(env.stop);
        if !description.is_empty() {
            text.push('\n');
            text.push_str(&description);
        }
        highlight
    };
    let text = text.replace('\0', " ");
    (CString::new(text).expect("sanitized call tip"), highlight)
}

fn described_signature<'a>(
    keyword: &Keyword,
    env: &Environment,
    overload: &Overload,
    description: &'a str,
    parameter: usize,
) -> Option<(&'a str, &'a str, Option<Range<usize>>)> {
    // Python's original API puts signatures in descriptions instead of Param nodes.
    if !overload.parameters.is_empty() {
        return None;
    }
    let line = description.lines().next()?;
    let marker = format!("{}{}", keyword.name, env.start);
    let start = line.find(&marker)? + marker.len();
    let mut depth = 0;
    let mut argument_start = start;
    let mut argument = 0;
    let mut highlight = None;
    for (offset, ch) in line[start..].char_indices() {
        let position = start + offset;
        if ch == env.start {
            depth += 1;
        } else if ch == env.stop && depth > 0 {
            depth -= 1;
        } else if depth == 0 && (ch == env.separator || ch == env.stop) {
            if argument == parameter {
                let raw = &line[argument_start..position];
                highlight = Some((argument_start + raw.len() - raw.trim_start().len())..position);
            }
            if ch == env.stop {
                return Some((line, &description[line.len()..], highlight));
            }
            argument += 1;
            argument_start = position + ch.len_utf8();
        }
    }
    None
}

#[repr(C)]
struct TextRange {
    start: isize,
    end: isize,
    buffer: *mut u8,
}

fn text_range(view: HWND, range: Range<usize>) -> io::Result<(usize, String)> {
    let mut buffer = vec![0u8; range.len() + 1];
    let mut request = TextRange {
        start: range.start as isize,
        end: range.end as isize,
        buffer: buffer.as_mut_ptr(),
    };
    let copied = send(view, SCI_GETTEXTRANGEFULL, 0, (&raw mut request) as isize) as usize;
    buffer.truncate(copied.min(range.len()));
    let skip = buffer
        .iter()
        .take_while(|&&byte| byte & 0xc0 == 0x80)
        .count();
    buffer.drain(..skip);
    if let Err(error) = std::str::from_utf8(&buffer) {
        if error.error_len().is_none() {
            buffer.truncate(error.valid_up_to());
        } else {
            return Err(io::Error::new(io::ErrorKind::InvalidData, error));
        }
    }
    Ok((
        range.start + skip,
        String::from_utf8(buffer).expect("validated editor range"),
    ))
}

fn caret(view: HWND) -> usize {
    send(view, SCI_GETCURRENTPOS, 0, 0) as usize
}

fn send(view: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(view, message, wparam, lparam) }
}
