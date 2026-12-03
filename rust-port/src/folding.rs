use std::ptr::null;

use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::InvalidateRect,
    UI::WindowsAndMessaging::{GWL_STYLE, GetWindowLongW, SendMessageW, WM_SETREDRAW, WS_VISIBLE},
};

use crate::editor::Editor;

pub const FOLD_ALL: u16 = 44010;
pub const UNFOLD_ALL: u16 = 44029;
pub const FOLD_CURRENT: u16 = 44030;
pub const UNFOLD_CURRENT: u16 = 44031;
pub const FOLD_FIRST_LEVEL: u16 = 44051;
pub const UNFOLD_FIRST_LEVEL: u16 = 44061;
pub const FOLD_LEVEL_COUNT: u16 = 8;
pub const FOLD_MARGIN: i32 = 1;

// Message and option values match the vendored Scintilla headers.
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_GETENDSTYLED: u32 = 2028;
const SCI_GETLINECOUNT: u32 = 2154;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_SCROLLCARET: u32 = 2169;
const SCI_GETTEXTLENGTH: u32 = 2183;
const SCI_GETFOLDLEVEL: u32 = 2223;
const SCI_GETLASTCHILD: u32 = 2224;
const SCI_GETFOLDPARENT: u32 = 2225;
const SCI_GETFOLDEXPANDED: u32 = 2230;
const SCI_FOLDLINE: u32 = 2237;
const SCI_FOLDCHILDREN: u32 = 2238;
const SCI_CONTRACTEDFOLDNEXT: u32 = 2618;
const SCI_FOLDALL: u32 = 2662;
const SCI_SETAUTOMATICFOLD: u32 = 2663;
const SCI_GETAUTOMATICFOLD: u32 = 2664;
const SCI_GETLEXER: u32 = 4002;
const SCI_COLOURISE: u32 = 4003;
const SC_FOLDLEVELBASE: isize = 0x400;
const SC_FOLDLEVELHEADERFLAG: isize = 0x2000;
const SC_FOLDLEVELNUMBERMASK: isize = 0x0fff;
const SC_AUTOMATICFOLD_CLICK: usize = 2;
const SC_FOLDACTION_CONTRACT: isize = 0;
const SC_FOLDACTION_EXPAND: isize = 1;
const SC_FOLDACTION_TOGGLE: isize = 2;
const SC_FOLDACTION_CONTRACT_EVERY_LEVEL: usize = 4;
const SCMOD_SHIFT: i32 = 1;
const SCMOD_CTRL: i32 = 2;

// Python, Visual Basic, YAML, Haskell, Nimrod and CoffeeScript report
// indentation-based levels instead of contiguous nesting depths.
const INDENTATION_LEXERS: [isize; 6] = [2, 8, 48, 68, 96, 102];
const REDRAW_BATCH_THRESHOLD: usize = 99;

enum Command {
    All(bool),
    Current(bool),
    Level { depth: usize, expanded: bool },
}

fn command(id: u16) -> Option<Command> {
    Some(match id {
        FOLD_ALL => Command::All(false),
        UNFOLD_ALL => Command::All(true),
        FOLD_CURRENT => Command::Current(false),
        UNFOLD_CURRENT => Command::Current(true),
        id if (FOLD_FIRST_LEVEL..FOLD_FIRST_LEVEL + FOLD_LEVEL_COUNT).contains(&id) => {
            Command::Level {
                depth: usize::from(id - FOLD_FIRST_LEVEL) + 1,
                expanded: false,
            }
        }
        id if (UNFOLD_FIRST_LEVEL..UNFOLD_FIRST_LEVEL + FOLD_LEVEL_COUNT).contains(&id) => {
            Command::Level {
                depth: usize::from(id - UNFOLD_FIRST_LEVEL) + 1,
                expanded: true,
            }
        }
        _ => return None,
    })
}

pub fn is_command(id: u16) -> bool {
    command(id).is_some()
}

pub fn handle_command(editor: &Editor, id: u16) -> bool {
    let Some(command) = command(id) else {
        return false;
    };
    let view = editor.hwnd();
    match command {
        Command::All(expanded) => fold_all(view, expanded),
        Command::Current(expanded) => fold_current(view, expanded),
        Command::Level { depth, expanded } => fold_level(view, depth, expanded),
    }
    true
}

/// Ask Scintilla to notify the application instead of consuming fold clicks.
/// Reapply after changing the language, which also configures the fold margin.
pub fn enable_margin_notifications(editor: &Editor) {
    let view = editor.hwnd();
    let flags = send(view, SCI_GETAUTOMATICFOLD, 0, 0) as usize;
    if flags & SC_AUTOMATICFOLD_CLICK != 0 {
        send(
            view,
            SCI_SETAUTOMATICFOLD,
            flags & !SC_AUTOMATICFOLD_CLICK,
            0,
        );
    }
}

pub fn margin_click(editor: &Editor, position: isize, modifiers: i32) -> bool {
    let Ok(position) = usize::try_from(position) else {
        return false;
    };
    let view = editor.hwnd();
    let line = send(view, SCI_LINEFROMPOSITION, position, 0) as usize;
    if !is_header(level(view, line)) {
        return false;
    }
    if modifiers & SCMOD_SHIFT != 0 {
        send(view, SCI_FOLDCHILDREN, line, SC_FOLDACTION_EXPAND);
    } else if modifiers & SCMOD_CTRL != 0 {
        send(view, SCI_FOLDCHILDREN, line, SC_FOLDACTION_TOGGLE);
    } else {
        send(view, SCI_FOLDLINE, line, SC_FOLDACTION_TOGGLE);
    }
    true
}

/// The fold contraction state belongs to a view, including a cloned document.
pub fn capture(editor: &Editor) -> Vec<usize> {
    let view = editor.hwnd();
    let mut lines = Vec::new();
    let mut start = 0;
    while let Ok(line) = usize::try_from(send(view, SCI_CONTRACTEDFOLDNEXT, start, 0)) {
        if line < start {
            break;
        }
        lines.push(line);
        start = line + 1;
    }
    lines
}

/// Restore the exact contracted headers after the lexer has been configured.
/// Stale line numbers (for example, after an external edit) are skipped.
pub fn restore(editor: &Editor, collapsed: &[usize]) {
    let view = editor.hwnd();
    let current = capture(editor);
    if current == collapsed {
        return;
    }
    if !collapsed.is_empty() {
        ensure_styled(view);
    }
    let _batch = RedrawBatch::new(view, current.len().max(collapsed.len()));
    if !current.is_empty() {
        send(view, SCI_FOLDALL, SC_FOLDACTION_EXPAND as usize, 0);
    }
    let count = line_count(view);
    for &line in collapsed {
        if line < count && is_header(level(view, line)) {
            set_fold(view, line, false);
        }
    }
}

fn fold_all(view: HWND, expanded: bool) {
    let action = if expanded {
        SC_FOLDACTION_EXPAND
    } else {
        SC_FOLDACTION_CONTRACT
    };
    send(
        view,
        SCI_FOLDALL,
        action as usize | SC_FOLDACTION_CONTRACT_EVERY_LEVEL,
        0,
    );
    if expanded {
        send(view, SCI_SCROLLCARET, 0, 0);
    }
}

fn fold_current(view: HWND, expanded: bool) {
    ensure_styled(view);
    let position = send(view, SCI_GETCURRENTPOS, 0, 0).max(0) as usize;
    let line = send(view, SCI_LINEFROMPOSITION, position, 0).max(0) as usize;
    let header = if is_header(level(view, line)) {
        Some(line)
    } else {
        usize::try_from(send(view, SCI_GETFOLDPARENT, line, 0)).ok()
    };
    if let Some(header) = header {
        let expanded=if crate::preferences::extra::with_current(|s|s.fold_toggle){send(view,SCI_GETFOLDEXPANDED,header,0)==0}else{expanded};
        set_fold(view, header, expanded);
    }
}

fn fold_level(view: HWND, requested: usize, expanded: bool) {
    ensure_styled(view);
    let count = line_count(view);
    let _batch = RedrawBatch::new(view, count);
    let indent_based = INDENTATION_LEXERS.contains(&send(view, SCI_GETLEXER, 0, 0));
    let mut indent_stack = Vec::new();
    let mut line = 0;
    while line < count {
        let current = level(view, line);
        if is_header(current) {
            let number = current & SC_FOLDLEVELNUMBERMASK;
            if indent_based {
                while indent_stack.last().is_some_and(|&parent| number <= parent) {
                    indent_stack.pop();
                }
                indent_stack.push(number);
                if indent_stack.len() == requested {
                    set_fold(view, line, expanded);
                    if let Ok(last) = usize::try_from(send(view, SCI_GETLASTCHILD, line, -1)) {
                        line = line.max(last);
                    }
                }
            } else if number - SC_FOLDLEVELBASE + 1 == requested as isize {
                set_fold(view, line, expanded);
            }
        }
        line += 1;
    }
    if expanded {
        send(view, SCI_SCROLLCARET, 0, 0);
    }
}

fn ensure_styled(view: HWND) {
    let length = send(view, SCI_GETTEXTLENGTH, 0, 0);
    if send(view, SCI_GETENDSTYLED, 0, 0) < length && send(view, SCI_GETLEXER, 0, 0) != 0 {
        send(view, SCI_COLOURISE, 0, -1);
    }
}

fn set_fold(view: HWND, line: usize, expanded: bool) {
    if (send(view, SCI_GETFOLDEXPANDED, line, 0) != 0) != expanded {
        send(
            view,
            SCI_FOLDLINE,
            line,
            if expanded {
                SC_FOLDACTION_EXPAND
            } else {
                SC_FOLDACTION_CONTRACT
            },
        );
    }
}

fn level(view: HWND, line: usize) -> isize {
    send(view, SCI_GETFOLDLEVEL, line, 0)
}

fn line_count(view: HWND) -> usize {
    send(view, SCI_GETLINECOUNT, 0, 0).max(0) as usize
}

fn is_header(level: isize) -> bool {
    level & SC_FOLDLEVELHEADERFLAG != 0
}

fn send(view: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(view, message, wparam, lparam) }
}

struct RedrawBatch(Option<HWND>);

impl RedrawBatch {
    fn new(view: HWND, count: usize) -> Self {
        let visible = unsafe { GetWindowLongW(view, GWL_STYLE) as u32 & WS_VISIBLE != 0 };
        if count > REDRAW_BATCH_THRESHOLD && visible {
            send(view, WM_SETREDRAW, 0, 0);
            Self(Some(view))
        } else {
            Self(None)
        }
    }
}

impl Drop for RedrawBatch {
    fn drop(&mut self) {
        if let Some(view) = self.0 {
            send(view, WM_SETREDRAW, 1, 0);
            unsafe { InvalidateRect(view, null(), 1) };
        }
    }
}
