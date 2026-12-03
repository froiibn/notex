use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::null;

use windows_sys::Win32::Foundation::{FILETIME, HINSTANCE, HWND, LPARAM, RECT, SYSTEMTIME, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{DEFAULT_GUI_FONT, GetStockObject, InvalidateRect};
use windows_sys::Win32::Storage::FileSystem::FileTimeToLocalFileTime;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Time::FileTimeToSystemTime;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetKeyState, SetFocus, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows_sys::Win32::UI::Shell::PathCompactPathExW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PCWSTR, w};

pub const COMMAND: u16 = 11001;
pub const SORT_FIRST: u16 = 11002;
pub const SORT_LAST: u16 = 11011;
pub const SORT_LABELS: [&str; 10] = [
    "Name A to Z",
    "Name Z to A",
    "Path A to Z",
    "Path Z to A",
    "Type A to Z",
    "Type Z to A",
    "Content Length Ascending",
    "Content Length Descending",
    "Modified Time Ascending",
    "Modified Time Descending",
];
pub const DOCUMENT_FIRST: u16 = 11020;
pub const DOCUMENT_LAST: u16 = 11059;
const COPY_NAME: i32 = 11060;
const COPY_PATH: i32 = 11061;

const LIST: i32 = 7001;
const SAVE: i32 = 7002;
const CLOSE: i32 = 7003;
const SORT: i32 = 7004;
const STATUS: i32 = 7005;
const DIALOG_USER: usize = 2 * std::mem::size_of::<usize>();

pub struct Row {
    pub id: usize,
    pub name: OsString,
    pub folder: OsString,
    pub language: String,
    pub length: usize,
    pub modified_at: Option<u64>,
    pub modified: bool,
    pub read_only: bool,
}

pub struct Snapshot {
    pub rows: Vec<Row>,
    pub active: Option<usize>,
    pub pane_label: &'static str,
    pub can_sort_tabs: bool,
}

pub enum Action {
    Save(Vec<usize>),
    Close(Vec<usize>),
    SortTabs(Vec<usize>),
}

#[derive(Clone, Copy)]
struct Sort {
    column: usize,
    descending: bool,
}

impl Sort {
    fn apply(self, rows: &mut [Row]) {
        // The original uses path as the tiebreaker for otherwise equal rows.
        // Reverse the comparison through the key so duplicate rows stay stable.
        fn by_key<T: Ord>(rows: &mut [Row], descending: bool, mut key: impl FnMut(&Row) -> T) {
            if descending {
                rows.sort_by_cached_key(|row| std::cmp::Reverse(key(row)));
            } else {
                rows.sort_by_cached_key(key);
            }
        }
        let path = |row: &Row| Natural::new(Path::new(&row.folder).join(&row.name));
        match self.column {
            0 => by_key(rows, self.descending, |row| {
                (Natural::new(&row.name), path(row))
            }),
            1 => by_key(rows, self.descending, path),
            2 => by_key(rows, self.descending, |row| {
                (Natural::new(&row.language), path(row))
            }),
            3 => by_key(rows, self.descending, |row| (row.length, path(row))),
            4 => by_key(rows, self.descending, |row| (row.modified_at, path(row))),
            _ => {}
        }
    }
}

pub fn sort_tabs(command: u16, mut snapshot: Snapshot) -> Vec<usize> {
    let offset = usize::from(command - SORT_FIRST);
    Sort {
        column: offset / 2,
        descending: offset % 2 == 1,
    }
    .apply(&mut snapshot.rows);
    snapshot.rows.into_iter().map(|row| row.id).collect()
}

pub fn refresh_menu(
    menu: HMENU,
    documents: impl Iterator<Item = (OsString, bool, bool)>,
) -> io::Result<()> {
    for id in DOCUMENT_FIRST..=DOCUMENT_LAST {
        unsafe { DeleteMenu(menu, u32::from(id), MF_BYCOMMAND) };
    }
    for (id, (name, modified, checked)) in (DOCUMENT_FIRST..=DOCUMENT_LAST).zip(documents) {
        let label = menu_label(usize::from(id - DOCUMENT_FIRST), &name, modified);
        let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
        if unsafe { AppendMenuW(menu, flags, usize::from(id), label.as_ptr()) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

fn menu_label(position: usize, name: &OsStr, modified: bool) -> Vec<u16> {
    let ordinal = position + 1;
    let mut prefix = String::new();
    if ordinal >= 10 {
        prefix.push_str(&(ordinal / 10).to_string());
    }
    prefix.push('&');
    prefix.push_str(&(ordinal % 10).to_string());
    prefix.push_str(": ");
    let name = wide(name);
    let mut compact = [0; 61];
    let visible = if unsafe {
        PathCompactPathExW(compact.as_mut_ptr(), name.as_ptr(), compact.len() as u32, 0)
    } != 0
    {
        &compact[..compact
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(compact.len())]
    } else {
        &name[..(name.len() - 1).min(60)]
    };
    let mut label: Vec<u16> = prefix.encode_utf16().collect();
    for &unit in visible {
        if unit == u16::from(b'&') {
            label.push(unit);
        }
        label.push(unit);
    }
    if modified {
        label.push(u16::from(b'*'));
    }
    label.push(0);
    label
}

struct Natural(Vec<u16>);

impl Natural {
    fn new(value: impl AsRef<OsStr>) -> Self {
        Self(
            value
                .as_ref()
                .encode_wide()
                .map(|unit| match unit {
                    65..=90 => unit + 32,
                    _ => unit,
                })
                .collect(),
        )
    }
}

impl Ord for Natural {
    fn cmp(&self, other: &Self) -> Ordering {
        fn digits(units: &[u16]) -> usize {
            units
                .iter()
                .take_while(|&&unit| matches!(unit, 48..=57))
                .count()
        }

        fn significant(digits: &[u16]) -> &[u16] {
            &digits[digits.iter().take_while(|&&unit| unit == 48).count()..]
        }

        let (mut left, mut right) = (self.0.as_slice(), other.0.as_slice());
        while let (Some((&a, tail_left)), Some((&b, tail_right))) =
            (left.split_first(), right.split_first())
        {
            let order = if matches!((a, b), (48..=57, 48..=57)) {
                let (a, rest_left) = left.split_at(digits(left));
                let (b, rest_right) = right.split_at(digits(right));
                (left, right) = (rest_left, rest_right);
                let (value_a, value_b) = (significant(a), significant(b));
                value_a
                    .len()
                    .cmp(&value_b.len())
                    .then_with(|| value_a.cmp(value_b))
                    .then_with(|| b.len().cmp(&a.len()))
            } else {
                (left, right) = (tail_left, tail_right);
                a.cmp(&b)
            };
            if order != Ordering::Equal {
                return order;
            }
        }
        left.len().cmp(&right.len())
    }
}

impl PartialOrd for Natural {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Natural {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Natural {}

struct View {
    snapshot: Snapshot,
    sort: Option<Sort>,
}

type Apply<'a> = dyn FnMut(HWND, Action) -> io::Result<Snapshot> + 'a;

struct Dialog<'a> {
    view: RefCell<View>,
    apply: RefCell<&'a mut Apply<'a>>,
    busy: Cell<bool>,
    selected: Cell<Option<usize>>,
    failure: RefCell<Option<io::Error>>,
    min_width: Cell<i32>,
    min_height: Cell<i32>,
}

#[repr(C, align(4))]
struct Template {
    header: DLGTEMPLATE,
    menu: u16,
    class: u16,
    title: u16,
}

pub fn show(
    owner: HWND,
    snapshot: Snapshot,
    mut apply: impl FnMut(HWND, Action) -> io::Result<Snapshot>,
) -> io::Result<Option<usize>> {
    let controls = INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_LISTVIEW_CLASSES,
    };
    if unsafe { InitCommonControlsEx(&controls) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let template = Template {
        header: DLGTEMPLATE {
            style: WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | DS_CENTER as u32,
            cx: 440,
            cy: 225,
            ..Default::default()
        },
        menu: 0,
        class: 0,
        title: 0,
    };
    let dialog = Dialog {
        view: RefCell::new(View {
            snapshot,
            sort: None,
        }),
        apply: RefCell::new(&mut apply),
        busy: Cell::new(false),
        selected: Cell::new(None),
        failure: RefCell::new(None),
        min_width: Cell::new(0),
        min_height: Cell::new(0),
    };
    let result = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            &template.header,
            owner,
            Some(dialog_proc),
            (&raw const dialog) as LPARAM,
        )
    };
    if let Some(error) = dialog.failure.into_inner() {
        return Err(error);
    }
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(dialog.selected.get())
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    if message == WM_INITDIALOG {
        let dialog = unsafe { &*(lparam as *const Dialog<'_>) };
        unsafe { SetWindowLongPtrW(window, DIALOG_USER as _, lparam as _) };
        if let Err(error) = initialize(window, dialog) {
            *dialog.failure.borrow_mut() = Some(error);
            unsafe { EndDialog(window, 0) };
        } else {
            crate::dark_mode::style_dialog(window);
        }
        return 0;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, DIALOG_USER as _) } as *const Dialog<'_>;
    let Some(dialog) = (unsafe { pointer.as_ref() }) else {
        return 0;
    };
    match message {
        WM_COMMAND if !dialog.busy.get() => match i32::from(wparam as u16) {
            IDOK => activate(window, dialog),
            IDCANCEL => {
                unsafe { EndDialog(window, 0) };
                1
            }
            command @ (SAVE | CLOSE | SORT) => {
                perform(window, dialog, command);
                1
            }
            command @ (COPY_NAME | COPY_PATH) => {
                copy_selection(window, dialog, command == COPY_PATH);
                1
            }
            _ => 0,
        },
        WM_CLOSE => {
            if !dialog.busy.get() {
                unsafe { EndDialog(window, 0) };
            }
            1
        }
        WM_GETMINMAXINFO => {
            if let Some(info) = unsafe { (lparam as *mut MINMAXINFO).as_mut() } {
                info.ptMinTrackSize.x = info.ptMinTrackSize.x.max(dialog.min_width.get());
                info.ptMinTrackSize.y = info.ptMinTrackSize.y.max(dialog.min_height.get());
            }
            1
        }
        WM_SIZE => {
            layout(window);
            1
        }
        WM_NOTIFY if !dialog.busy.get() => notify(window, dialog, lparam),
        WM_CONTEXTMENU if !dialog.busy.get() && wparam as HWND == item(window, LIST) => {
            if let Err(error) = copy_menu(window, dialog, lparam) {
                report_error(window, error);
            }
            1
        }
        WM_NCDESTROY => {
            unsafe { SetWindowLongPtrW(window, DIALOG_USER as _, 0) };
            0
        }
        _ => 0,
    }
}

fn initialize(window: HWND, dialog: &Dialog<'_>) -> io::Result<()> {
    let instance = unsafe { GetModuleHandleW(null()) };
    let list = child(
        window,
        instance,
        LIST,
        WC_LISTVIEWW,
        w!(""),
        WS_TABSTOP | WS_BORDER | LVS_REPORT | LVS_SHOWSELALWAYS,
    )?;
    send(
        list,
        LVM_SETEXTENDEDLISTVIEWSTYLE,
        0,
        (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize,
    );
    child(window, instance, STATUS, w!("STATIC"), w!(""), 0)?;
    for (id, text, kind) in [
        (IDOK, w!("&Activate"), BS_DEFPUSHBUTTON),
        (SAVE, w!("&Save"), BS_PUSHBUTTON),
        (CLOSE, w!("&Close window(s)"), BS_PUSHBUTTON),
        (SORT, w!("Sort &tabs"), BS_PUSHBUTTON),
        (IDCANCEL, w!("&OK"), BS_PUSHBUTTON),
    ] {
        child(
            window,
            instance,
            id,
            w!("BUTTON"),
            text,
            WS_TABSTOP | kind as u32,
        )?;
    }
    send(window, DM_SETDEFID, IDOK as usize, 0);
    let column_units = [91, 91, 45, 48, 74];
    for (index, (title, width)) in ["Name", "Path", "Type", "Content Length", "Modified Time"]
        .into_iter()
        .zip(column_units)
        .enumerate()
    {
        let mut text = wide(title);
        let mut column = LVCOLUMNW {
            mask: LVCF_TEXT | LVCF_WIDTH,
            pszText: text.as_mut_ptr(),
            cx: units(window, width, 0).right,
            ..Default::default()
        };
        if send(list, LVM_INSERTCOLUMNW, index, (&raw mut column) as LPARAM) < 0 {
            return Err(io::Error::other("Could not create the window list columns"));
        }
    }
    let mut bounds = RECT::default();
    if unsafe { GetWindowRect(window, &mut bounds) } != 0 {
        dialog.min_width.set(bounds.right - bounds.left);
        dialog.min_height.set(bounds.bottom - bounds.top);
    }
    layout(window);
    let active = dialog.view.borrow().snapshot.active;
    let selection: HashSet<_> = active.into_iter().collect();
    render(window, dialog, &selection)?;
    unsafe { SetFocus(list) };
    Ok(())
}

fn child(
    window: HWND,
    instance: HINSTANCE,
    id: i32,
    class: PCWSTR,
    text: PCWSTR,
    style: u32,
) -> io::Result<HWND> {
    let child = unsafe {
        CreateWindowExW(
            0,
            class,
            text,
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            0,
            0,
            window,
            id as HMENU,
            instance,
            null(),
        )
    };
    if child.is_null() {
        return Err(io::Error::last_os_error());
    }
    let font = unsafe { GetStockObject(DEFAULT_GUI_FONT) };
    send(child, WM_SETFONT, font as usize, 0);
    Ok(child)
}

fn units(window: HWND, x: i32, y: i32) -> RECT {
    let mut rect = RECT {
        right: x,
        bottom: y,
        ..Default::default()
    };
    unsafe { MapDialogRect(window, &mut rect) };
    rect
}

fn layout(window: HWND) {
    let mut client = RECT::default();
    unsafe { GetClientRect(window, &mut client) };
    let margins = units(window, 7, 7);
    let buttons = units(window, 70, 14);
    let (mx, my, bw, bh) = (margins.right, margins.bottom, buttons.right, buttons.bottom);
    let bottom = client.bottom - my - bh;
    let button_x = client.right - mx - bw;
    let list_width = button_x - 2 * mx;
    let place = |id, x, y, width: i32, height: i32| {
        let control = item(window, id);
        if !control.is_null() {
            unsafe { MoveWindow(control, x, y, width.max(0), height.max(0), 1) };
        }
    };
    place(LIST, mx, my, list_width, bottom - 2 * my);
    place(STATUS, mx, bottom, list_width, bh);
    for (index, id) in [IDOK, SAVE, CLOSE, SORT].into_iter().enumerate() {
        place(id, button_x, my + index as i32 * (bh + my), bw, bh);
    }
    place(IDCANCEL, button_x, bottom, bw, bh);
}

fn notify(window: HWND, dialog: &Dialog<'_>, lparam: LPARAM) -> isize {
    let Some(header) = (unsafe { (lparam as *const NMHDR).as_ref() }) else {
        return 0;
    };
    if header.idFrom != LIST as usize {
        return 0;
    }
    match header.code {
        LVN_ITEMCHANGED => update_buttons(window, dialog),
        NM_DBLCLK => {
            let notification = unsafe { &*(lparam as *const NMITEMACTIVATE) };
            if notification.iItem >= 0 {
                return activate(window, dialog);
            }
        }
        LVN_COLUMNCLICK => {
            let notification = unsafe { &*(lparam as *const NMLISTVIEW) };
            if let Ok(column @ 0..=4) = usize::try_from(notification.iSubItem) {
                let selected = selected_ids(window, dialog).into_iter().collect();
                let sort = dialog.view.borrow().sort;
                sort_rows(
                    window,
                    dialog,
                    Sort {
                        column,
                        descending: sort
                            .is_some_and(|sort| sort.column == column && !sort.descending),
                    },
                    &selected,
                );
            }
        }
        LVN_KEYDOWN => {
            let notification = unsafe { &*(lparam as *const NMLVKEYDOWN) };
            let key = notification.wVKey;
            if unsafe { GetKeyState(i32::from(VK_CONTROL)) } < 0 {
                match key {
                    key if key == u16::from(b'A')
                        && unsafe { GetKeyState(i32::from(VK_MENU)) } >= 0
                        && unsafe { GetKeyState(i32::from(VK_SHIFT)) } >= 0 =>
                    {
                        set_item_state(
                            item(window, LIST),
                            usize::MAX,
                            LVIS_SELECTED,
                            LVIS_SELECTED,
                        );
                    }
                    key if key == u16::from(b'C') => copy_selection(window, dialog, true),
                    _ => {}
                }
            }
        }
        _ => {}
    }
    0
}

fn copy_menu(window: HWND, dialog: &Dialog<'_>, position: LPARAM) -> io::Result<()> {
    let menu = crate::dark_mode::create_popup_menu();
    if menu.is_null() {
        return Err(io::Error::last_os_error());
    }
    let flags = if selected_ids(window, dialog).is_empty() {
        MF_STRING | MF_GRAYED
    } else {
        MF_STRING
    };
    let result = (|| {
        for (id, label) in [
            (COPY_NAME, w!("Copy Name(s)")),
            (COPY_PATH, w!("Copy Pathname(s)")),
        ] {
            if unsafe { AppendMenuW(menu, flags, id as usize, label) } == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        let (mut x, mut y) = (
            i32::from(position as i16),
            i32::from((position >> 16) as i16),
        );
        if (x, y) == (-1, -1) {
            let mut bounds = RECT::default();
            unsafe { GetWindowRect(item(window, LIST), &mut bounds) };
            (x, y) = (bounds.left, bounds.top);
        }
        dialog.busy.set(true);
        let command = unsafe {
            TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                x,
                y,
                0,
                window,
                null(),
            )
        };
        dialog.busy.set(false);
        Ok(command)
    })();
    unsafe { DestroyMenu(menu) };
    if let command @ (COPY_NAME | COPY_PATH) = result? {
        copy_selection(window, dialog, command == COPY_PATH);
    }
    Ok(())
}

fn copy_selection(window: HWND, dialog: &Dialog<'_>, paths: bool) {
    let selected: HashSet<_> = selected_ids(window, dialog).into_iter().collect();
    let text = {
        let view = dialog.view.borrow();
        let mut text = OsString::new();
        for row in view
            .snapshot
            .rows
            .iter()
            .filter(|row| selected.contains(&row.id))
        {
            if paths {
                text.push(Path::new(&row.folder).join(&row.name));
            } else {
                text.push(&row.name);
            }
            text.push("\r\n");
        }
        text
    };
    if !text.is_empty()
        && let Err(error) = crate::navigation::write_clipboard_os(window, &text)
    {
        report_error(window, error);
    }
}

fn perform(window: HWND, dialog: &Dialog<'_>, command: i32) {
    let ids = selected_ids(window, dialog);
    let selected = ids.iter().copied().collect();
    let action = match command {
        SAVE if !ids.is_empty() => Action::Save(ids),
        CLOSE if !ids.is_empty() => Action::Close(ids),
        SORT if dialog.view.borrow().snapshot.can_sort_tabs => {
            if dialog.view.borrow().sort.is_none() {
                sort_rows(
                    window,
                    dialog,
                    Sort {
                        column: 0,
                        descending: false,
                    },
                    &selected,
                );
            }
            Action::SortTabs(
                dialog
                    .view
                    .borrow()
                    .snapshot
                    .rows
                    .iter()
                    .map(|row| row.id)
                    .collect(),
            )
        }
        _ => return,
    };
    dialog.busy.set(true);
    let result = (dialog.apply.borrow_mut())(window, action);
    dialog.busy.set(false);
    match result {
        Ok(mut snapshot) => {
            if command == CLOSE && snapshot.rows.is_empty() {
                unsafe { EndDialog(window, 0) };
                return;
            }
            if let Some(sort) = dialog.view.borrow().sort {
                sort.apply(&mut snapshot.rows);
            }
            dialog.view.borrow_mut().snapshot = snapshot;
            if let Err(error) = render(window, dialog, &selected) {
                report_error(window, error);
            }
        }
        Err(error) => report_error(window, error),
    }
    unsafe { SetFocus(item(window, LIST)) };
}

fn activate(window: HWND, dialog: &Dialog<'_>) -> isize {
    if let [id] = selected_ids(window, dialog).as_slice() {
        dialog.selected.set(Some(*id));
        unsafe { EndDialog(window, 1) };
    }
    1
}

fn sort_rows(window: HWND, dialog: &Dialog<'_>, sort: Sort, selected: &HashSet<usize>) {
    {
        let mut view = dialog.view.borrow_mut();
        sort.apply(&mut view.snapshot.rows);
        view.sort = Some(sort);
    }
    if let Err(error) = render(window, dialog, selected) {
        report_error(window, error);
    }
}

fn render(window: HWND, dialog: &Dialog<'_>, selected: &HashSet<usize>) -> io::Result<()> {
    let list = item(window, LIST);
    dialog.busy.set(true);
    send(list, WM_SETREDRAW, 0, 0);
    let result = render_rows(window, list, &dialog.view.borrow(), selected);
    send(list, WM_SETREDRAW, 1, 0);
    dialog.busy.set(false);
    unsafe { InvalidateRect(list, null(), 0) };
    update_buttons(window, dialog);
    result
}

fn render_rows(window: HWND, list: HWND, view: &View, selected: &HashSet<usize>) -> io::Result<()> {
    let snapshot = &view.snapshot;
    let title = wide(format!(
        "Windows - Total documents: {}",
        snapshot.rows.len()
    ));
    let status = wide(snapshot.pane_label);
    unsafe {
        SetWindowTextW(window, title.as_ptr());
        SetWindowTextW(item(window, STATUS), status.as_ptr());
        ShowWindow(
            item(window, SORT),
            if snapshot.can_sort_tabs {
                SW_SHOW
            } else {
                SW_HIDE
            },
        );
    }
    send(list, LVM_DELETEALLITEMS, 0, 0);
    let has_selected = snapshot.rows.iter().any(|row| selected.contains(&row.id));
    let mut focused = None;
    for (index, row) in snapshot.rows.iter().enumerate() {
        let mut name = row.name.clone();
        if row.modified {
            name.push("*");
        } else if row.read_only {
            name.push(" [Read Only]");
        }
        let mut text = wide(name);
        let mut item = LVITEMW {
            mask: LVIF_TEXT,
            iItem: index as i32,
            pszText: text.as_mut_ptr(),
            ..Default::default()
        };
        if send(list, LVM_INSERTITEMW, 0, (&raw mut item) as LPARAM) < 0 {
            return Err(io::Error::other(
                "Could not add a document to the window list",
            ));
        }
        for (column, mut text) in [
            wide(&row.folder),
            wide(&row.language),
            wide(row.length.to_string()),
            wide(local_time(row.modified_at)),
        ]
        .into_iter()
        .enumerate()
        {
            item.iSubItem = column as i32 + 1;
            item.pszText = text.as_mut_ptr();
            send(list, LVM_SETITEMTEXTW, index, (&raw mut item) as LPARAM);
        }
        if selected.contains(&row.id)
            || !has_selected
                && (snapshot.active == Some(row.id) || snapshot.active.is_none() && index == 0)
        {
            let first = focused.is_none();
            focused.get_or_insert(index);
            let state = LVIS_SELECTED | if first { LVIS_FOCUSED } else { 0 };
            set_item_state(list, index, state, LVIS_SELECTED | LVIS_FOCUSED);
        }
    }
    if let Some(index) = focused {
        send(list, LVM_ENSUREVISIBLE, index, 0);
    }
    update_arrows(list, view.sort);
    Ok(())
}

fn update_arrows(list: HWND, sort: Option<Sort>) {
    let header = send(list, LVM_GETHEADER, 0, 0) as HWND;
    for index in 0..5 {
        let mut item = HDITEMW {
            mask: HDI_FORMAT,
            ..Default::default()
        };
        let pointer = (&raw mut item) as LPARAM;
        if send(header, HDM_GETITEMW, index, pointer) != 0 {
            item.fmt &= !(HDF_SORTUP | HDF_SORTDOWN);
            if let Some(sort) = sort.filter(|sort| sort.column == index) {
                item.fmt |= if sort.descending {
                    HDF_SORTDOWN
                } else {
                    HDF_SORTUP
                };
            }
            send(header, HDM_SETITEMW, index, (&raw const item) as LPARAM);
        }
    }
}

fn update_buttons(window: HWND, dialog: &Dialog<'_>) {
    let count = send(item(window, LIST), LVM_GETSELECTEDCOUNT, 0, 0);
    let sort = dialog.view.borrow().snapshot.rows.len() > 1;
    for (id, enabled) in [
        (IDOK, count == 1),
        (SAVE, count > 0),
        (CLOSE, count > 0),
        (SORT, sort),
    ] {
        unsafe { EnableWindow(item(window, id), i32::from(enabled)) };
    }
}

fn selected_ids(window: HWND, dialog: &Dialog<'_>) -> Vec<usize> {
    let list = item(window, LIST);
    let mut indices = Vec::new();
    let mut previous = usize::MAX;
    while let Ok(index) = usize::try_from(send(
        list,
        LVM_GETNEXTITEM,
        previous,
        LVNI_SELECTED as LPARAM,
    )) {
        indices.push(index);
        previous = index;
    }
    let view = dialog.view.borrow();
    indices
        .into_iter()
        .filter_map(|index| view.snapshot.rows.get(index).map(|row| row.id))
        .collect()
}

fn set_item_state(list: HWND, index: usize, state: u32, state_mask: u32) {
    let item = LVITEMW {
        state,
        stateMask: state_mask,
        ..Default::default()
    };
    send(list, LVM_SETITEMSTATE, index, (&raw const item) as LPARAM);
}

fn local_time(ticks: Option<u64>) -> String {
    let Some(ticks) = ticks.filter(|ticks| *ticks != 0) else {
        return String::new();
    };
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut local = FILETIME::default();
    let mut time = SYSTEMTIME::default();
    if unsafe {
        FileTimeToLocalFileTime(&file, &mut local) == 0
            || FileTimeToSystemTime(&local, &mut time) == 0
    } {
        return String::new();
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond
    )
}

fn report_error(owner: HWND, error: io::Error) {
    let message = wide(error.to_string());
    unsafe { crate::confirmation::message_box(owner, message.as_ptr(), w!("Windows"), MB_OK | MB_ICONERROR) };
}

fn wide(value: impl AsRef<OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain(Some(0)).collect()
}

fn item(window: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(window, id) }
}

fn send(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}
