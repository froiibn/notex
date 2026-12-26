//! The preview as an editor: the keyboard, input methods, the clipboard and the caret.
//!
//! The Markdown source is the only document. A key changes it through the model, and the control
//! then shows the new text. Only an input method writes into the control by itself; its text
//! is carried over when the composition ends.
use std::{ops::Range as Span, rc::Rc};

use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    UI::{
        Input::{
            Ime::{CPS_COMPLETE, ImmGetContext, ImmNotifyIME, ImmReleaseContext, NI_COMPOSITIONSTR},
            KeyboardAndMouse::*,
        },
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
    },
};

use super::{
    edit::{Change, Format, Key, List},
    render::{BOLD, CODE, ITALIC, LeafKind, RunKind, STRIKE},
    *,
};

pub const EDIT_COMMAND: u16 = 44192;
/// Paragraph style: the menu, plain text and the six headings.
pub const STYLE_MENU: u16 = 44193;
pub const FIRST_STYLE: u16 = 44194;
pub const LAST_STYLE: u16 = FIRST_STYLE + 6;
pub const FORMAT_BOLD: u16 = 44201;
pub const FORMAT_ITALIC: u16 = 44202;
pub const FORMAT_STRIKE: u16 = 44203;
pub const FORMAT_CODE: u16 = 44204;
pub const FORMAT_LINK: u16 = 44205;
pub const FORMAT_BULLET: u16 = 44206;
pub const FORMAT_NUMBER: u16 = 44207;
pub const FORMAT_TASK: u16 = 44208;
/// The menu of the tools that have no room.
pub const MORE_MENU: u16 = 44209;
/// Posted to the main window when the caret moved into text of another format.
pub const FORMAT_CHANGED: u32 = WM_APP + 64;
/// Larger documents are read here and edited in the source.
pub(super) const MAX_EDIT_BYTES: isize = 1024 * 1024;

const SUBCLASS: usize = 1;
const GT_RAWTEXT: u32 = 4;
const EM_GETTEXTEX: u32 = WM_USER + 94;
const EM_EXGETSEL: u32 = WM_USER + 52;
const EM_REPLACESEL: u32 = 0xc2;
const EM_SCROLLCARET: u32 = 0xb7;
const EM_POSFROMCHAR: u32 = 0xd6;
const EM_CHARFROMPOS: u32 = 0xd7;
const SCI_INSERTTEXT: u32 = 2003;
const SCI_DELETERANGE: u32 = 2645;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_GETREADONLY: u32 = 2140;
const SCI_GETCODEPAGE: u32 = 2137;
const SCI_SCROLLCARET: u32 = 2169;
const SCI_GETDOCPOINTER: u32 = 2357;
const SCI_UNDO: u32 = 2176;
const SCI_REDO: u32 = 2011;
const SCI_REPLACETARGET: u32 = 2194;
const SCI_GETCHARACTERPOINTER: u32 = 2520;
const SCI_SETEMPTYSELECTION: u32 = 2556;
const SCI_SETTARGETRANGE: u32 = 2686;
const SC_CP_UTF8: isize = 65001;

#[repr(C)]
struct GetTextEx {
    bytes: u32,
    flags: u32,
    codepage: u32,
    default_char: *const u8,
    used_default: *mut i32,
}

/// How the control gets from one document to the next.
enum Splice {
    Same,
    Text(Span<usize>, Vec<u16>),
    All,
}

pub(super) fn attach(view: &Rc<View>, window: HWND) -> bool {
    unsafe { SetWindowSubclass(window, Some(view_proc), SUBCLASS, Rc::as_ptr(view) as usize) != 0 }
}

/// Whether the document in `editor` can be edited in the preview.
pub(super) fn can_edit(editor: HWND) -> bool {
    send(editor, SCI_GETREADONLY, 0, 0) == 0
        && send(editor, SCI_GETCODEPAGE, 0, 0) == SC_CP_UTF8
        && send(editor, SCI_GETLENGTH, 0, 0) <= MAX_EDIT_BYTES
}

pub(super) fn document(editor: HWND) -> isize {
    send(editor, SCI_GETDOCPOINTER, 0, 0)
}

fn source(editor: HWND) -> &'static [u8] {
    let length = send(editor, SCI_GETLENGTH, 0, 0).max(0) as usize;
    let text = send(editor, SCI_GETCHARACTERPOINTER, 0, 0) as *const u8;
    if text.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(text, length) } }
}

fn common_prefix<T: PartialEq>(left: &[T], right: &[T]) -> usize {
    left.iter().zip(right).take_while(|(left, right)| left == right).count()
}

fn common_suffix<T: PartialEq>(left: &[T], right: &[T]) -> usize {
    left.iter().rev().zip(right.iter().rev()).take_while(|(left, right)| left == right).count()
}

impl View {
    /// The text as the control holds it, with the marks of table rows.
    pub fn text(&self) -> Vec<u16> {
        let window = self.window.get();
        let mut text = vec![0_u16; send(window, WM_GETTEXTLENGTH, 0, 0).max(0) as usize * 2 + 4096];
        loop {
            let get = GetTextEx {
                bytes: (text.len() * 2) as u32,
                flags: GT_RAWTEXT,
                codepage: 1200,
                default_char: null(),
                used_default: null_mut(),
            };
            let count = send(window, EM_GETTEXTEX, &raw const get as usize, text.as_mut_ptr() as isize).max(0) as usize;
            if count + 1 < text.len() {
                text.truncate(count);
                return text;
            }
            text = vec![0; text.len() * 2];
        }
    }

    pub fn selected(&self) -> Span<usize> {
        let mut range = Range::default();
        send(self.window.get(), EM_EXGETSEL, 0, &raw mut range as isize);
        let length = self.page.borrow().as_ref().map_or(0, |page| page.model.frame.text.len());
        let end = (range.last.max(0) as usize).min(length);
        (range.first.max(0) as usize).min(end)..end
    }

    pub fn select(&self, range: &Span<usize>) {
        let range = Range { first: range.start as i32, last: range.end as i32 };
        send(self.window.get(), EM_EXSETSEL, 0, &raw const range as isize);
    }

    fn model<T>(&self, read: impl FnOnce(&Model) -> T) -> Option<T> {
        self.page.borrow().as_ref().map(|page| read(&page.model))
    }

    /// Whether the editor still holds the document on screen. Another one follows shortly after
    /// a change of tabs, and nothing may be written into it before.
    fn current(&self) -> bool {
        self.document.get() == document(self.editor.get())
    }

    /// Runs an edit on the selection. Returns whether it changed anything.
    fn edit(&self, edit: impl FnOnce(&Model, Span<usize>) -> Option<Change>) -> bool {
        if self.busy.get() || !self.current() {
            return false;
        }
        self.sync();
        self.follow_source(None);
        let selection = self.selected();
        let Some(change) = self.model(|model| edit(model, selection)).flatten() else {
            return false;
        };
        self.apply(change, false);
        true
    }

    /// Takes over a change: into the source, and into the control unless the text is there.
    fn apply(&self, change: Change, written: bool) {
        let Change { model, selection } = change;
        // The editor tells the application about the change before the control has it. Nothing
        // may take the difference for text of an input method meanwhile.
        let outer = self.busy.replace(true);
        let Some(old) = self.page.borrow_mut().as_mut().map(|page| std::mem::replace(&mut page.model, model)) else {
            self.busy.set(outer);
            return;
        };
        let Some((edit, caret)) = self.model(|model| {
            let (from, to) = (old.source.as_bytes(), model.source.as_bytes());
            let edit = (from != to).then(|| {
                let mut start = common_prefix(from, to);
                while !old.source.is_char_boundary(start) || !model.source.is_char_boundary(start) {
                    start -= 1;
                }
                let mut same = common_suffix(&from[start..], &to[start..]);
                while !old.source.is_char_boundary(from.len() - same) || !model.source.is_char_boundary(to.len() - same) {
                    same -= 1;
                }
                (start..from.len() - same, to[start..to.len() - same].to_vec())
            });
            (edit, model.source_at(selection.start))
        }) else {
            self.busy.set(outer);
            return;
        };
        if let Some((range, mut text)) = edit {
            let editor = self.editor.get();
            // Single insertions and deletions join in the undo history, so that one step takes
            // back what was typed in one go. A replacement is a step of its own.
            if range.is_empty() && !text.contains(&0) {
                text.push(0);
                send(editor, SCI_INSERTTEXT, range.start, text.as_ptr() as isize);
            } else if text.is_empty() {
                send(editor, SCI_DELETERANGE, range.start, range.len() as isize);
            } else {
                send(editor, SCI_SETTARGETRANGE, range.start, range.end as isize);
                send(editor, SCI_REPLACETARGET, text.len(), text.as_ptr() as isize);
            }
            send(editor, SCI_SETEMPTYSELECTION, caret, 0);
            send(editor, SCI_SCROLLCARET, 0, 0);
            self.own_edit.set(true);
        }
        self.show(&old, &selection, written);
        self.busy.set(outer);
    }

    /// Brings the control from `old` to the present document.
    fn show(&self, old: &Model, selection: &Span<usize>, written: bool) {
        self.style.set(None);
        let splice = self.model(|model| splice(old, model));
        match splice {
            Some(Splice::Same) if !written => {}
            Some(Splice::Text(..)) if written => {}
            Some(Splice::Text(range, mut text)) => {
                text.push(0);
                self.select(&range);
                send(self.window.get(), EM_REPLACESEL, 0, text.as_ptr() as isize);
            }
            _ => self.repaint(),
        }
        self.select(selection);
        send(self.window.get(), EM_SCROLLCARET, 0, 0);
        self.selection.set((selection.start, selection.end));
        self.report();
    }

    /// Puts the selection back after the document was drawn again.
    pub fn restore(&self, old: Option<&Model>, selection: Span<usize>) {
        let Some(old) = old.filter(|_| self.live.get()) else { return };
        let range = self.model(|model| carry(old, model, &selection)).unwrap_or_default();
        self.select(&range);
        self.selection.set((range.start, range.end));
        self.report();
    }

    fn repaint(&self) {
        if let Err(error) = self.paint_page(true) {
            eprintln!("Could not render Markdown preview: {error}");
        }
    }

    /// Carries over text that an input method wrote into the control.
    pub fn sync(&self) {
        if self.busy.get() || self.composing.get() || !self.live.get() || !self.current() {
            return;
        }
        let shown = self.text();
        let Some(Some((range, text))) = self.model(|model| {
            let old = &model.frame.text;
            (*old != shown).then(|| {
                let mut caret = Range::default();
                send(self.window.get(), EM_EXGETSEL, 0, &raw mut caret as isize);
                let after = shown.len().saturating_sub(caret.last.max(0) as usize).min(old.len());
                let same = common_suffix(old, &shown).min(after);
                let start = common_prefix(&old[..old.len() - same], &shown[..shown.len() - same]);
                (start..old.len() - same, shown[start..shown.len() - same].to_vec())
            })
        }) else {
            return;
        };
        let text = String::from_utf16_lossy(&text);
        let change = self.model(|model| model.type_text(range, &text, self.style.get())).flatten();
        match change {
            Some(change) => self.apply(change, true),
            None => self.repaint(),
        }
        if self.model(|model| model.frame.text != self.text()) == Some(true) {
            let selection = self.selected();
            self.repaint();
            self.select(&selection);
        }
    }

    /// Ends a composition, so that a command finds all text in the source.
    pub fn flush(&self) {
        if !self.live.get() {
            return;
        }
        if self.composing.get() {
            let window = self.window.get();
            unsafe {
                let context = ImmGetContext(window);
                if !context.is_null() {
                    ImmNotifyIME(context, NI_COMPOSITIONSTR, CPS_COMPLETE, 0);
                    ImmReleaseContext(window, context);
                }
            }
            self.composing.set(false);
        }
        self.sync();
    }

    /// Shows the source again when it is not the one on screen, with the caret at `caret`.
    fn follow_source(&self, caret: Option<usize>) {
        let editor = self.editor.get();
        let text = source(editor);
        if self.model(|model| model.source.as_bytes() == text) != Some(false) {
            return;
        }
        let Ok(text) = String::from_utf8(text.to_vec()) else { return };
        let Some(Some(old)) = self.page.borrow_mut().as_mut().map(|page| {
            let settings = page.model.settings.clone();
            Some(std::mem::replace(&mut page.model, Model::new(text, settings)))
        }) else {
            return;
        };
        let selection = self.selected();
        let range = self.model(|model| match caret.map(|caret| model.display_at(caret)) {
            Some(at) => at..at,
            None => carry(&old, model, &selection),
        }).unwrap_or_default();
        let outer = self.busy.replace(true);
        self.show(&old, &range, false);
        self.busy.set(outer);
    }

    /// Takes the last edit of the source back, or makes it again.
    pub fn undo(&self, redo: bool) {
        self.flush();
        if !self.current() {
            return;
        }
        let editor = self.editor.get();
        send(editor, if redo { SCI_REDO } else { SCI_UNDO }, 0, 0);
        send(editor, SCI_SCROLLCARET, 0, 0);
        self.own_edit.set(true);
        self.follow_source(Some(send(editor, SCI_GETCURRENTPOS, 0, 0).max(0) as usize));
    }

    /// Keeps the caret in text, and drops an empty paragraph that was left without a word.
    fn moved(&self) {
        if self.busy.get() || !self.live.get() || self.composing.get() {
            return;
        }
        let selection = self.selected();
        let before = self.selection.replace((selection.start, selection.end));
        if before == (selection.start, selection.end) {
            return;
        }
        self.style.set(None);
        let settled = self.model(|model| {
            let pending = model.pending()?;
            if model.leaf_at(selection.start) == model.leaf_at(pending) {
                return None;
            }
            let settled = model.settled()?;
            let place = |at: usize| settled.display_at(model.source_at(model.snap(at, at > before.0)));
            let start = place(selection.start);
            let end = if selection.is_empty() { start } else { place(selection.end).max(start) };
            (settled.frame.text != model.frame.text).then_some(Change { model: settled, selection: start..end })
        });
        if let Some(Some(change)) = settled {
            self.apply(change, false);
            return;
        }
        if selection.is_empty() {
            let at = self.model(|model| model.snap(selection.start, selection.start > before.0)).unwrap_or(selection.start);
            if at != selection.start {
                self.select(&(at..at));
                self.selection.set((at, at));
            }
        }
        self.report();
    }

    fn report(&self) {
        let (start, end) = self.selection.get();
        let mut format = self.model(|model| model.format(&(start..end))).unwrap_or_default();
        if let Some(style) = self.style.get() {
            format.style = style;
        }
        if self.format.replace(format) != format {
            let owner = unsafe { GetParent(self.window.get()) };
            unsafe { PostMessageW(owner, FORMAT_CHANGED, 0, 0) };
        }
    }

    /// The selection, or the word at the caret, that a style applies to.
    fn styled_range(&self) -> Span<usize> {
        let selection = self.selected();
        if selection.is_empty() { self.model(|model| model.word(selection.start)).unwrap_or(selection) } else { selection }
    }

    fn toggle_style(&self, style: u8) -> bool {
        let (caret, range) = (self.selected(), self.styled_range());
        if range.is_empty() {
            // The next text gets the style.
            let editable = self.model(|model| model.leaf_kind(range.start).is_some_and(|kind| kind != LeafKind::Code)) == Some(true);
            if editable {
                let now = self.style.get().or_else(|| self.model(|model| model.style_at(range.start))).unwrap_or_default();
                self.style.set(Some(now ^ style));
                self.report();
            }
            return editable;
        }
        self.edit(|model, _| model.toggle_style(range, style).map(|change| Change { selection: if caret.is_empty() { caret } else { change.selection }, ..change }))
    }

    /// The text that a link would cover, and the address it has now.
    pub fn link(&self) -> Option<(Span<usize>, String)> {
        let selection = self.selected();
        if let Some(link) = self.model(|model| model.link(selection.start)).flatten().filter(|(range, _)| selection.is_empty() || range.contains(&selection.start) && selection.end <= range.end) {
            return Some(link);
        }
        let range = self.styled_range();
        let editable = self.model(|model| model.leaf_kind(model.snap(range.start, true)).is_some_and(|kind| kind != LeafKind::Code)) == Some(true);
        editable.then_some((range, String::new()))
    }

    pub fn set_link(&self, range: Span<usize>, url: &str) -> bool {
        let url = url.trim();
        self.edit(|model, _| match (range.is_empty(), url.is_empty()) {
            (true, true) => None,
            (true, false) => model.insert_link(range.start, url),
            (false, empty) => model.set_link(range, (!empty).then_some(url)),
        })
    }

    pub fn run(&self, command: u16) -> bool {
        if !self.live.get() {
            return false;
        }
        self.flush();
        match command {
            FORMAT_BOLD => self.toggle_style(BOLD),
            FORMAT_ITALIC => self.toggle_style(ITALIC),
            FORMAT_STRIKE => self.toggle_style(STRIKE),
            FORMAT_CODE => self.toggle_style(CODE),
            FORMAT_BULLET => self.edit(|model, range| model.set_list(range, List::Bullet)),
            FORMAT_NUMBER => self.edit(|model, range| model.set_list(range, List::Number)),
            FORMAT_TASK => self.edit(|model, range| model.set_list(range, List::Task)),
            FIRST_STYLE..=LAST_STYLE => {
                let level = (command - FIRST_STYLE) as u8;
                self.edit(|model, range| {
                    let same = level > 0 && model.format(&range).heading == level;
                    if same { None } else { model.set_heading(range, level) }
                })
            }
            _ => false,
        }
    }

    fn paste(&self) {
        let owner = self.window.get();
        if let Ok(Some(text)) = crate::navigation::read_clipboard(owner) {
            self.edit(|model, range| model.paste(range, &text));
        }
    }

    /// Checks or clears the box of a task that was clicked.
    fn click_task(&self, lparam: LPARAM) -> bool {
        let window = self.window.get();
        let point = POINT { x: i32::from(lparam as i16), y: i32::from((lparam >> 16) as i16) };
        let at = send(window, EM_CHARFROMPOS, 0, &raw const point as isize).max(0) as usize;
        let hit = self.model(|model| {
            let run = model.frame.runs.iter().find(|run| run.kind == RunKind::Task && run.at <= at && at < run.end())?;
            let place = |at: usize| {
                let mut place = POINT::default();
                send(window, EM_POSFROMCHAR, &raw mut place as usize, at as isize);
                place
            };
            let (start, end) = (place(run.at), place(run.end()));
            let line = dpi::scale(28, dpi::window_dpi(window));
            (start.x <= point.x && point.x < end.x && start.y <= point.y && point.y < start.y + line).then_some(run.at)
        });
        let Some(Some(at)) = hit else { return false };
        unsafe { SetFocus(window) };
        self.edit(|model, _| model.toggle_task(at))
    }

    /// A click in the empty room below a table, code or an image that ends the document gives a
    /// paragraph to go on in.
    fn click_below(&self, lparam: LPARAM) -> bool {
        let window = self.window.get();
        let closed = self.model(|model| {
            let leaf = model.frame.leaves.last()?;
            let closed = !matches!(leaf.kind, LeafKind::Paragraph | LeafKind::Heading(_)) && model.pending().is_none();
            closed.then_some(model.frame.text.len())
        });
        let Some(Some(end)) = closed else { return false };
        let mut place = POINT::default();
        send(window, EM_POSFROMCHAR, &raw mut place as usize, end as isize);
        if i32::from((lparam >> 16) as i16) < place.y + dpi::scale(32, dpi::window_dpi(window)) {
            return false;
        }
        unsafe { SetFocus(window) };
        self.edit(|model, _| model.append())
    }

    /// Handles a message while the preview is edited. `None` leaves it to the control.
    pub fn input(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        let down = |key: VIRTUAL_KEY| unsafe { GetKeyState(key.into()) } < 0;
        match message {
            WM_KEYDOWN if !self.composing.get() => {
                let (control, shift, alt) = (down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU));
                let key = match wparam as u16 {
                    VK_RETURN if control => Key::Below,
                    VK_RETURN if shift => Key::Line,
                    VK_RETURN => Key::Enter,
                    VK_BACK if control => Key::BackspaceWord,
                    VK_BACK => Key::Backspace,
                    VK_DELETE if shift && !control => {
                        self.cut();
                        return Some(0);
                    }
                    VK_DELETE if control => Key::DeleteWord,
                    VK_DELETE => Key::Delete,
                    VK_TAB if shift => Key::BackTab,
                    VK_TAB => Key::Tab,
                    VK_INSERT if shift => {
                        self.paste();
                        return Some(0);
                    }
                    VK_INSERT if !control => return Some(0),
                    VK_INSERT | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT => return None,
                    // The source editor has these keys itself, so they are no commands of the
                    // application. Its other keys do nothing here.
                    VK_Z | VK_Y | VK_X | VK_V if control && !alt => {
                        match wparam as u16 {
                            VK_Z => self.undo(shift),
                            VK_Y => self.undo(true),
                            VK_X => self.cut(),
                            _ => self.paste(),
                        }
                        return Some(0);
                    }
                    // The control has formats of its own on these keys, which Markdown has not.
                    letter if control && !alt && letter != u16::from(b'C') && letter != u16::from(b'A') => return Some(0),
                    _ => return None,
                };
                self.edit(|model, range| model.key(key, range));
                Some(0)
            }
            WM_CHAR | WM_UNICHAR if self.composing.get() => None,
            WM_CHAR => {
                let unit = wparam as u16;
                if unit < 32 || unit == 127 {
                    return Some(0);
                }
                let units = match unit {
                    0xd800..0xdc00 => {
                        self.high.set(unit);
                        return Some(0);
                    }
                    0xdc00..0xe000 => vec![self.high.take(), unit],
                    _ => vec![unit],
                };
                let text = String::from_utf16(&units).ok()?;
                let style = self.style.get();
                self.edit(|model, range| model.input(range, &text, style));
                Some(0)
            }
            WM_IME_STARTCOMPOSITION => {
                self.sync();
                self.follow_source(None);
                // The input method writes over the selection. More than one paragraph goes first.
                let style = self.style.get();
                let selection = self.selected();
                if self.model(|model| model.leaf_at(selection.start) == model.leaf_at(selection.end)) == Some(false) {
                    self.edit(|model, range| model.type_text(range, "", None));
                } else if let Some(at) = self.model(|model| model.snap(selection.start, true)).filter(|&at| at != selection.start) {
                    self.select(&(at..at));
                }
                self.style.set(style);
                self.composing.set(true);
                None
            }
            WM_CUT => {
                self.cut();
                Some(0)
            }
            WM_CLEAR => {
                self.edit(|model, range| if range.is_empty() { None } else { model.type_text(range, "", None) });
                Some(0)
            }
            WM_PASTE => {
                self.paste();
                Some(0)
            }
            WM_UNDO => {
                self.undo(false);
                Some(1)
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if self.click_task(lparam) || self.click_below(lparam) => Some(0),
            _ => None,
        }
    }

    fn cut(&self) {
        if !self.selected().is_empty() {
            send(self.window.get(), WM_COPY, 0, 0);
            self.edit(|model, range| model.type_text(range, "", None));
        }
    }
}

/// Where a selection is after the source was changed elsewhere.
fn carry(old: &Model, new: &Model, selection: &Span<usize>) -> Span<usize> {
    let (from, to) = (old.source.as_bytes(), new.source.as_bytes());
    let start = common_prefix(from, to);
    let same = common_suffix(&from[start..], &to[start..]);
    let place = |at: usize| {
        let at = old.source_at(at.min(old.frame.text.len()));
        let mut at = if at <= start { at } else { (at + to.len()).saturating_sub(from.len()).max(to.len() - same) };
        while !new.source.is_char_boundary(at) {
            at -= 1;
        }
        new.display_at(at)
    };
    let start = place(selection.start);
    start..if selection.is_empty() { start } else { place(selection.end).max(start) }
}

/// Finds the text that has to change in the control, if nothing but text changed.
fn splice(old: &Model, new: &Model) -> Splice {
    let (from, to) = (&old.frame, &new.frame);
    if from.rtf == to.rtf && from.text == to.text {
        return Splice::Same;
    }
    let start = common_prefix(&from.text, &to.text);
    let same = common_suffix(&from.text[start..], &to.text[start..]);
    let (cut, added) = (start..from.text.len() - same, start..to.text.len() - same);
    let plain = |units: &[u16]| units.iter().all(|&unit| unit >= 32 && !(0xfff0..=0xffff).contains(&unit));
    if !plain(&from.text[cut.clone()]) || !plain(&to.text[added.clone()]) {
        return Splice::All;
    }
    // The control gives new text the format of the character before it.
    let Some(leaf) = new.leaf_at(start).map(|leaf| &to.leaves[leaf]) else { return Splice::All };
    let style = new.shown_style(start);
    let inherits = added.is_empty()
        || start > leaf.text.start && new.shown_style(start - 1) == style && to.text[start - 1] >= 32
        || !cut.is_empty() && cut.len() == added.len() && old.shown_style(start) == style;
    if !inherits || added.clone().any(|at| new.shown_style(at) != style) {
        return Splice::All;
    }
    let code = |units: &[u16]| {
        let mut text = String::new();
        units.iter().for_each(|&unit| render::rtf_unit(&mut text, unit));
        text
    };
    let (gone, typed) = (code(&from.text[cut.clone()]), code(&to.text[added.clone()]));
    let (left, right) = (from.rtf.as_bytes(), to.rtf.as_bytes());
    let first = common_prefix(left, right);
    let fits = (first.saturating_sub(typed.len().max(gone.len()) + 12)..=first).rev().any(|at| {
        left[at..].starts_with(gone.as_bytes()) && right[at..].starts_with(typed.as_bytes()) && left[at + gone.len()..] == right[at + typed.len()..]
    });
    if fits { Splice::Text(cut, to.text[added].to_vec()) } else { Splice::All }
}

unsafe extern "system" fn view_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    let default = || unsafe { DefSubclassProc(window, message, wparam, lparam) };
    if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(window, Some(view_proc), subclass) };
        return default();
    }
    // The owner keeps the view until the window is gone. This one lasts through the message.
    let view = unsafe {
        Rc::increment_strong_count(data as *const View);
        Rc::from_raw(data as *const View)
    };
    if !view.live.get() {
        return default();
    }
    if let Some(result) = view.input(message, wparam, lparam) {
        return result;
    }
    let result = default();
    match message {
        WM_IME_ENDCOMPOSITION => {
            view.composing.set(false);
            view.sync();
        }
        WM_IME_COMPOSITION | WM_IME_CHAR if !view.composing.get() => view.sync(),
        WM_KILLFOCUS => view.sync(),
        WM_KEYDOWN | WM_LBUTTONUP | WM_SETFOCUS => view.moved(),
        WM_MOUSEMOVE if wparam & 1 != 0 => view.moved(),
        _ => {}
    }
    result
}

impl Preview {
    /// Whether the document can be changed here at present.
    pub fn live(&self) -> bool {
        self.view.live.get()
    }

    pub fn editable(editor: &Editor) -> bool {
        can_edit(editor.hwnd())
    }

    /// Lets the preview change its document, or only show it.
    pub fn set_editing(&self, editing: bool) {
        if !editing {
            self.view.flush();
        }
        if self.view.editing.replace(editing) != editing {
            self.view.dirty.set(true);
        }
    }

    pub fn run(&self, command: u16) -> bool {
        self.view.run(command)
    }

    pub fn link(&self) -> Option<(Span<usize>, String)> {
        self.view.link().filter(|_| self.live())
    }

    pub fn set_link(&self, range: Span<usize>, url: &str) -> bool {
        self.view.set_link(range, url)
    }

    pub fn undo(&self, redo: bool) {
        self.view.undo(redo);
    }

    pub fn flush(&self) {
        self.view.flush();
    }

    pub fn format(&self) -> Format {
        self.view.format.get()
    }

    /// Reports once that the preview itself changed the source.
    pub fn take_own_edit(&self) -> bool {
        self.view.own_edit.take()
    }
}

/// The command of a shortcut that belongs to the preview while it is edited. 0 stands for a key
/// that the preview handles itself, whatever command it has elsewhere.
pub fn shortcut(message: &MSG) -> Option<u16> {
    let down = |key: VIRTUAL_KEY| unsafe { GetKeyState(key.into()) } < 0;
    if message.message != WM_KEYDOWN || !down(VK_CONTROL) || down(VK_SHIFT) || down(VK_MENU) {
        return None;
    }
    match message.wParam as u8 {
        b'B' => Some(FORMAT_BOLD),
        b'I' => Some(FORMAT_ITALIC),
        b'K' => Some(FORMAT_LINK),
        13 => Some(0),
        _ => None,
    }
}
