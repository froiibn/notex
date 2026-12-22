use std::{cell::Cell, io, ptr::null};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::HDC;
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use super::result_groups::Groups;
use super::result_listbox as listbox;
use super::{DialogTemplate, add_controls, result_groups_ui as groups_ui, results_dock, send};
use super::{result_theme, result_wrap};
use crate::dpi::Metrics;

#[path = "result_fold_ui.rs"]
mod folding;

pub(crate) const SHOW_DOCUMENT_RESULTS: u16 = 334;
pub(crate) const SHOW_FILE_RESULTS: u16 = 335;

const TITLE: u16 = 603;
const SS_CENTERIMAGE: u32 = 0x0200;
const ALTERNATE: *const u16 = w!("notex.SearchResults.Alternate");

struct Controls {
    status: u16,
    list: u16,
    refine: u16,
    previous: u16,
    open: u16,
    alternate: u16,
}

#[derive(Clone, Copy)]
#[repr(u8)]
pub(crate) enum Kind {
    Document = 1,
    Files = 2,
}

impl Kind {
    fn controls(self) -> &'static Controls {
        match self {
            Self::Document => &Controls {
                status: super::search_results::STATUS,
                list: super::search_results::RESULTS,
                refine: super::REFINE_DOCUMENT_RESULTS,
                previous: super::BACK_DOCUMENT_RESULTS,
                open: super::OPEN_DOCUMENT_MATCH,
                alternate: SHOW_FILE_RESULTS,
            },
            Self::Files => &Controls {
                status: crate::search_files::STATUS,
                list: crate::search_files::RESULTS,
                refine: crate::search_files::REFINE_FILE_RESULTS,
                previous: crate::search_files::BACK_FILE_RESULTS,
                open: crate::search_files::OPEN_FILE_MATCH,
                alternate: SHOW_DOCUMENT_RESULTS,
            },
        }
    }

    fn from_value(value: LPARAM) -> Option<Self> {
        match value {
            1 => Some(Self::Document),
            2 => Some(Self::Files),
            _ => None,
        }
    }
}

pub(crate) struct Panel {
    window: HWND,
    controls: &'static Controls,
    visible: Cell<bool>,
    focus_pending: Cell<bool>,
    font_dpi: Cell<u32>,
    reflow_key: Cell<(i32, u32, bool)>,
    order: Cell<u64>,
    /// The palette the controls were skinned with. A panel is a child window, which the
    /// skin's refresh of top-level dialogs does not reach, so it restyles on layout.
    skin_key: Cell<(u32, u32)>,
}

impl Panel {
    pub(crate) fn create(owner: HWND, kind: Kind) -> io::Result<Self> {
        let controls = kind.controls();
        let instance = unsafe { GetWindowLongPtrW(owner, GWLP_HINSTANCE) } as HINSTANCE;
        let template = DialogTemplate {
            header: DLGTEMPLATE {
                style: WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN | DS_CONTROL as u32,
                dwExtendedStyle: WS_EX_CONTROLPARENT,
                cx: 478,
                cy: 217,
                ..Default::default()
            },
            menu: 0,
            class: 0,
            title: 0,
        };
        let window = unsafe {
            CreateDialogIndirectParamW(
                instance,
                &template.header,
                owner,
                Some(dialog_proc),
                kind as LPARAM,
            )
        };
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        let widgets = [
            (
                TITLE,
                w!("STATIC"),
                w!("Search Results"),
                SS_CENTERIMAGE,
                [7, 7, 95, 13],
            ),
            (controls.status, w!("STATIC"), w!(""), 0, [7, 8, 464, 13]),
            groups_ui::GROUP_CONTROL,
            (
                folding::SUMMARY,
                w!("BUTTON"),
                w!("&Unfold Search Results"),
                WS_TABSTOP | BS_PUSHBUTTON as u32,
                [7, 25, 125, 15],
            ),
            (
                controls.list,
                w!("LISTBOX"),
                w!(""),
                WS_TABSTOP
                    | WS_BORDER
                    | WS_VSCROLL
                    | WS_HSCROLL
                    | LBS_NOTIFY as u32
                    | LBS_EXTENDEDSEL as u32
                    | result_wrap::STYLE
                    | LBS_NOINTEGRALHEIGHT as u32,
                [7, 25, 464, 164],
            ),
            (
                controls.refine,
                w!("BUTTON"),
                w!("&Find in These Results…"),
                WS_TABSTOP | BS_PUSHBUTTON as u32,
                [7, 194, 130, 15],
            ),
            (
                controls.previous,
                w!("BUTTON"),
                w!("&Previous Results"),
                WS_TABSTOP | BS_PUSHBUTTON as u32,
                [144, 194, 101, 15],
            ),
            (
                IDOK as u16,
                w!("BUTTON"),
                w!("&Open"),
                WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
                [329, 194, 66, 15],
            ),
            // A close icon at the top right, as on the other panels; the text stays
            // its name, tooltip and Alt+H.
            (
                IDCANCEL as u16,
                w!("BUTTON"),
                w!("&Hide"),
                WS_TABSTOP | BS_PUSHBUTTON as u32 | BS_ICON as u32,
                [455, 7, 16, 13],
            ),
        ];
        if let Err(error) = add_controls(window, instance, &widgets) {
            unsafe { DestroyWindow(window) };
            return Err(error);
        }
        crate::svg_icons::close_button(item(window, IDCANCEL as u16));
        unsafe { SetWindowTextW(window, w!("Search Results")) };
        send(window, DM_SETDEFID, IDOK as usize, 0);
        folding::initialize(window);
        let list = item(window, controls.list);
        // Owner drawn, so the skin leaves it alone; its border still takes the palette.
        crate::dark_mode::frame_control(list);
        result_wrap::attach_clicks(list);
        result_wrap::schedule(list, groups_ui::wrap_enabled());
        let palette = crate::divider::appearance(owner);
        crate::ui_text::translate_window(window);
        crate::tooltips::apply_buttons(window, palette);
        crate::native_scrollbars::apply(list, super::result_theme::scrollbar_style(palette));
        // The skin was installed in WM_INITDIALOG, before these controls existed.
        crate::dark_mode::style_content_surface(window);
        Ok(Self {
            window,
            controls,
            visible: Cell::new(false),
            focus_pending: Cell::new(false),
            font_dpi: Cell::new(0),
            reflow_key: Cell::new((0, 0, false)),
            order: Cell::new(0),
            skin_key: Cell::new((palette.surface, palette.text)),
        })
    }

    pub(crate) fn hwnd(&self) -> HWND {
        self.window
    }

    pub(crate) fn dialog(&self) -> HWND {
        if unsafe { IsWindowVisible(self.window) } != 0 {
            self.window
        } else {
            std::ptr::null_mut()
        }
    }

    pub(crate) fn visible(&self) -> bool {
        self.visible.get()
    }

    pub(crate) fn order(&self) -> u64 {
        self.order.get()
    }

    pub(crate) fn body_folded(&self) -> bool {
        folding::folded(self.window)
    }

    pub(crate) fn set_body_folded(&self, folded: bool) {
        let list = item(self.window, self.controls.list);
        if !folded || send(list, LB_GETCOUNT, 0, 0) > 0 {
            folding::set(self.window, list, folded);
        }
    }

    pub(crate) fn unfold_results(&self) {
        self.set_body_folded(false);
    }

    pub(crate) fn reset(&self, keep_visible: bool) {
        self.unfold_results();
        if !keep_visible {
            self.order.set(0);
            self.visible.set(false);
            self.focus_pending.set(false);
        }
    }

    pub(crate) fn sync_groups<T>(&self, groups: &Groups<T>, busy: bool) -> io::Result<()> {
        let combo = item(self.window, groups_ui::GROUP);
        let had_groups = send(combo, CB_GETCOUNT, 0, 0) > 0;
        let result = groups_ui::sync(self.window, groups, busy);
        if self.visible() && had_groups != (send(combo, CB_GETCOUNT, 0, 0) > 0) {
            self.request_layout();
        }
        result
    }

    pub(crate) fn completed(&self, action: WPARAM) {
        unsafe { PostMessageW(GetParent(self.window), results_dock::MESSAGE, action, 0) };
    }

    pub(crate) fn promote(&self, focus: bool) {
        self.order.set(crate::results_navigation::next_order());
        self.show(focus);
    }

    pub(crate) fn set_alternate_available(&self, available: bool) {
        unsafe {
            let current = !GetPropW(self.window, ALTERNATE).is_null();
            if available != current {
                if available {
                    SetPropW(self.window, ALTERNATE, self.window);
                } else {
                    RemovePropW(self.window, ALTERNATE);
                }
            }
        }
    }

    pub(crate) fn show(&self, focus: bool) {
        self.visible.set(true);
        self.focus_pending.set(focus);
        self.request_layout();
    }

    fn request_layout(&self) {
        unsafe {
            PostMessageW(
                GetParent(self.window),
                results_dock::MESSAGE,
                results_dock::LAYOUT,
                0,
            )
        };
    }

    pub(crate) fn toggle_focus(&self, editor: HWND) {
        if self.contains_focus() {
            unsafe { SetFocus(editor) };
        } else {
            self.show(true);
        }
    }

    pub(crate) fn hide(&self, editor: HWND) {
        if self.contains_focus() {
            unsafe { SetFocus(editor) };
        }
        self.visible.set(false);
        self.focus_pending.set(false);
    }

    pub(crate) fn contains_focus(&self) -> bool {
        let focus = unsafe { GetFocus() };
        focus == self.window || unsafe { IsChild(self.window, focus) } != 0
    }

    pub(crate) fn layout(&self, bounds: Option<RECT>, metrics: &Metrics) {
        let Some(bounds) = bounds else {
            unsafe { ShowWindow(self.window, SW_HIDE) };
            return;
        };
        let controls = self.controls;
        let palette = crate::divider::appearance(unsafe { GetParent(self.window) });
        let skin = (palette.surface, palette.text);
        if self.skin_key.replace(skin) != skin {
            crate::dark_mode::style_content_surface(self.window);
            crate::tooltips::apply_buttons(self.window, palette);
        }
        crate::native_scrollbars::apply(
            item(self.window, controls.list),
            super::result_theme::scrollbar_style(palette),
        );
        if self.font_dpi.replace(metrics.dpi()) != metrics.dpi() {
            for id in [
                TITLE,
                groups_ui::GROUP,
                folding::SUMMARY,
                controls.status,
                controls.list,
                controls.refine,
                controls.previous,
                IDOK as u16,
                IDCANCEL as u16,
            ] {
                metrics.apply_font(item(self.window, id));
            }
        }
        self.layout_controls(bounds, metrics);
        results_dock::place(self.window, bounds);
        if self.focus_pending.replace(false) {
            let list = item(self.window, controls.list);
            let target = if folding::folded(self.window) {
                folding::summary(self.window)
            } else if send(list, LB_GETCOUNT, 0, 0) > 0 {
                list
            } else if enabled(self.window, controls.previous) {
                item(self.window, controls.previous)
            } else {
                item(self.window, IDCANCEL as u16)
            };
            unsafe { SetFocus(target) };
        }
    }

    fn layout_controls(&self, bounds: RECT, metrics: &Metrics) {
        let scale = |value| metrics.scale(value);
        let width = bounds.right - bounds.left;
        let height = bounds.bottom - bounds.top;
        // The spacing unit of 4 and the panels' close button of 20 (UI_DESIGN.md).
        let pad = scale(4);
        let row = scale(23);
        let inner = (width - 2 * pad).max(0);
        let close_width = scale(20).min(inner);
        let close_x = width - pad - close_width;
        let header_width = (close_x - 2 * pad).max(0);
        let group = item(self.window, groups_ui::GROUP);
        let has_groups = send(group, CB_GETCOUNT, 0, 0) > 0;
        let title_width = scale(if has_groups { 254 } else { 110 }).min(header_width);
        let move_control = |id, x, y, width: i32, height: i32| {
            crate::workbench::move_child(item(self.window, id), x, y, width, height);
        };
        move_control(TITLE, pad, pad, title_width, row);
        move_control(groups_ui::GROUP, pad, pad, title_width, scale(165));
        unsafe {
            ShowWindow(group, if has_groups { SW_SHOWNA } else { SW_HIDE });
            ShowWindow(
                item(self.window, TITLE),
                if has_groups { SW_HIDE } else { SW_SHOWNA },
            );
        }
        // The status reads as its own text, two units from the title or the combo box.
        move_control(
            self.controls.status,
            pad + title_width + 2 * pad,
            pad,
            (header_width - title_width - 2 * pad).max(0),
            row,
        );
        let close_top = pad + (row - close_width).max(0) / 2;
        move_control(IDCANCEL as u16, close_x, close_top, close_width, close_width.min(row));
        let list_top = row + 2 * pad;
        let buttons_top = height - row - pad;
        move_control(
            self.controls.list,
            pad,
            list_top,
            inner,
            buttons_top - list_top - pad,
        );
        move_control(folding::SUMMARY, pad, list_top, scale(180).min(inner), row);
        let wrapped = groups_ui::wrap_enabled();
        let key = (inner, metrics.dpi(), wrapped);
        if self.reflow_key.replace(key) != key {
            result_wrap::schedule(item(self.window, self.controls.list), wrapped);
        }
        let mut x = pad;
        for (id, preferred) in [
            (self.controls.refine, 148),
            (self.controls.previous, 113),
            (IDOK as u16, 66),
        ] {
            let button_width = scale(preferred).min((width - x - pad).max(0));
            move_control(id, x, buttons_top, button_width, row);
            x += button_width + pad;
        }
    }
}

fn item(dialog: HWND, id: u16) -> HWND {
    unsafe { GetDlgItem(dialog, i32::from(id)) }
}

fn enabled(dialog: HWND, command: u16) -> bool {
    unsafe { IsWindowEnabled(item(dialog, command)) != 0 }
}

unsafe extern "system" fn dialog_proc(
    dialog: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    if message == WM_INITDIALOG {
        crate::dark_mode::style_content_surface(dialog);
        if Kind::from_value(lparam).is_some()
            && unsafe { GetWindowLongPtrW(dialog, GWLP_USERDATA) } == 0
        {
            unsafe { SetWindowLongPtrW(dialog, GWLP_USERDATA, lparam as _) };
        }
        return 0;
    }
    if message == WM_NCDESTROY {
        unsafe { RemovePropW(dialog, ALTERNATE) };
        folding::cleanup(dialog);
        return 0;
    }
    let Some(kind) =
        Kind::from_value(unsafe { GetWindowLongPtrW(dialog, GWLP_USERDATA) } as LPARAM)
    else {
        return 0;
    };
    let controls = kind.controls();
    let command = wparam as u16;
    if message == WM_CLOSE || message == WM_COMMAND && command == IDCANCEL as u16 {
        unsafe {
            PostMessageW(
                GetParent(dialog),
                results_dock::MESSAGE,
                results_dock::HIDE,
                dialog as LPARAM,
            )
        };
        return 1;
    }
    let list = item(dialog, controls.list);
    if message == result_wrap::REFLOW {
        result_wrap::reflow(list, groups_ui::wrap_enabled());
        return 1;
    }
    if message == WM_DESTROY {
        result_wrap::cleanup(list);
    }
    // Only the list shows the theme's search result colours; the panel around it, its
    // title, status, buttons and combo box are drawn by the shared skin like other panels.
    if message == WM_CTLCOLORLISTBOX
        && lparam as HWND == list
        && wparam != 0
        && let Some(theme) = result_theme::custom()
    {
        return result_theme::control_color(wparam as HDC, theme.body) as isize;
    }
    if matches!(message, WM_DRAWITEM | WM_MEASUREITEM)
        && command == controls.list
        && lparam != 0
        && unsafe { InSendMessageEx(std::ptr::null_mut()) } == ISMEX_NOSEND
    {
        let handled = if message == WM_DRAWITEM {
            let info = unsafe { &*(lparam as *const DRAWITEMSTRUCT) };
            info.hwndItem == list && result_wrap::draw(info, groups_ui::wrap_enabled())
        } else {
            let info = unsafe { &mut *(lparam as *mut MEASUREITEMSTRUCT) };
            result_wrap::measure(dialog, info)
        };
        if handled {
            unsafe { SetWindowLongPtrW(dialog, DWLP_MSGRESULT as i32, 1) };
            return 1;
        }
    }
    if message == WM_COMMAND {
        if command == folding::SUMMARY {
            folding::set(dialog, list, false);
            return 1;
        }
        if matches!(command, listbox::FOLD_ALL | listbox::UNFOLD_ALL) {
            post_command(dialog, command);
            return 1;
        }
        if command == groups_ui::GROUP {
            let notification = wparam >> 16;
            let group = item(dialog, groups_ui::GROUP);
            if notification == CBN_SELENDOK as usize
                || notification == CBN_SELCHANGE as usize
                    && send(group, CB_GETDROPPEDSTATE, 0, 0) == 0
            {
                let selected = send(group, CB_GETCURSEL, 0, 0);
                if selected >= 0 {
                    let action = match kind {
                        Kind::Document => groups_ui::SELECT_DOCUMENT,
                        Kind::Files => groups_ui::SELECT_FILES,
                    };
                    unsafe {
                        PostMessageW(GetParent(dialog), results_dock::MESSAGE, action, selected)
                    };
                }
            }
            return 1;
        }
        if [controls.refine, controls.previous].contains(&command) {
            if enabled(dialog, command) {
                post_command(dialog, command);
            }
            return 1;
        }
        if command == IDOK as u16 || command == controls.list && wparam >> 16 == LBN_DBLCLK as usize
        {
            if !folding::folded(dialog)
                && let Some(selected) = listbox::selection(list).primary_or_caret()
            {
                let action = if listbox::file_group(list, selected).is_some() {
                    listbox::TOGGLE_FILE_GROUP
                } else {
                    controls.open
                };
                post_command(dialog, action);
            }
            return 1;
        }
    }
    if message == WM_CONTEXTMENU
        && (wparam as HWND == list || wparam as HWND == folding::summary(dialog))
    {
        let alternate =
            unsafe { !GetPropW(dialog, ALTERNATE).is_null() }.then_some(controls.alternate);
        show_context_menu(
            dialog,
            list,
            lparam,
            [controls.refine, controls.previous],
            alternate,
        );
        return 1;
    }
    0
}

pub(super) fn activate_file_marker(list: HWND, row: usize) -> bool {
    let dialog = unsafe { GetParent(list) };
    if enabled(dialog, IDOK as u16)
        && send(list, LB_GETCARETINDEX, 0, 0) == row as isize
        && send(list, LB_GETSEL, row, 0) > 0
    {
        // Native mouse selection has completed. Fold this row before another click can change it.
        send(
            unsafe { GetParent(dialog) },
            results_dock::MESSAGE,
            usize::from(listbox::TOGGLE_FILE_GROUP),
            dialog as LPARAM,
        );
        true
    } else {
        false
    }
}

fn post_command(dialog: HWND, command: u16) {
    unsafe {
        let owner = GetParent(dialog);
        if listbox::is_action(command) {
            PostMessageW(
                owner,
                results_dock::MESSAGE,
                usize::from(command),
                dialog as LPARAM,
            );
        } else {
            PostMessageW(owner, WM_COMMAND, usize::from(command), 0);
        }
    }
}

fn show_context_menu(
    dialog: HWND,
    list: HWND,
    position: LPARAM,
    commands: [u16; 2],
    alternate: Option<u16>,
) {
    let menu = crate::dark_mode::create_popup_menu();
    if menu.is_null() {
        return;
    }
    for (id, text) in commands
        .into_iter()
        .zip([w!("Find in these search results…"), w!("Previous Results")])
    {
        let state = if enabled(dialog, id) {
            MF_STRING
        } else {
            MF_STRING | MF_GRAYED
        };
        unsafe { AppendMenuW(menu, state, usize::from(id), text) };
    }
    if let Some(id) = alternate {
        let text = if id == SHOW_FILE_RESULTS {
            w!("Show File or Project Results")
        } else {
            w!("Show Document Results")
        };
        unsafe {
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, usize::from(id), text);
        }
    }
    unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, null()) };
    folding::append_actions(menu, dialog, list);
    groups_ui::append_actions(menu, dialog, true);
    let folded = folding::folded(dialog);
    let selection = listbox::selection(list);
    let selected = !folded && !selection.rows().is_empty();
    let source_target = !folded && (selected || selection.caret().is_some());
    let count = send(list, LB_GETCOUNT, 0, 0);
    let have_rows = !folded && count > 0;
    let copy_lines = source_target || folded && count > 0;
    let remove_label = if selected {
        w!("Remove Selected Results\tDelete")
    } else {
        w!("Remove Result at Caret\tDelete")
    };
    let can_group = have_rows && enabled(dialog, IDOK as u16);
    let show_group_state = (if can_group {
        MF_STRING
    } else {
        MF_STRING | MF_GRAYED
    }) | if listbox::file_group(list, 0).is_some() {
        MF_CHECKED
    } else {
        0
    };
    let file = selection
        .primary()
        .and_then(|row| listbox::file_group(list, row));
    let fold_group_state = if can_group && file.is_some() {
        MF_STRING
    } else {
        MF_STRING | MF_GRAYED
    };
    let fold_group_label = if file == Some(true) {
        w!("Unfold Selected File Group")
    } else {
        w!("Fold Selected File Group")
    };
    unsafe {
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(
            menu,
            show_group_state,
            usize::from(listbox::SHOW_FILE_GROUPS),
            w!("Show File Groups"),
        );
        AppendMenuW(
            menu,
            fold_group_state,
            usize::from(listbox::TOGGLE_FILE_GROUP),
            fold_group_label,
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
    }
    for (id, label, enabled) in [
        (listbox::COPY_ROWS, w!("Copy\tCtrl+C"), selected),
        (listbox::COPY_LINES, w!("Copy Selected Line(s)"), copy_lines),
        (
            listbox::COPY_PATHS,
            w!("Copy Selected Pathname(s)"),
            source_target,
        ),
        (listbox::SELECT_ALL, w!("Select All\tCtrl+A"), have_rows),
        (
            listbox::OPEN_PATHS,
            w!("Open Selected Pathname(s)"),
            source_target,
        ),
        (
            listbox::REMOVE_SELECTED,
            remove_label,
            source_target && enabled(dialog, IDOK as u16),
        ),
    ] {
        let state = if enabled {
            MF_STRING
        } else {
            MF_STRING | MF_GRAYED
        };
        unsafe { AppendMenuW(menu, state, usize::from(id), label) };
    }
    groups_ui::append_display_actions(menu);
    let (mut x, mut y) = (
        i32::from(position as i16),
        i32::from((position >> 16) as i16),
    );
    if (x, y) == (-1, -1) {
        let mut bounds = RECT::default();
        let anchor = if folded {
            folding::summary(dialog)
        } else {
            list
        };
        unsafe { GetWindowRect(anchor, &mut bounds) };
        (x, y) = (bounds.left, bounds.top);
    }
    crate::ui_text::translate_menu(menu);
    let command = unsafe {
        let command = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            x,
            y,
            0,
            dialog,
            null(),
        );
        DestroyMenu(menu);
        command
    } as u16;
    if commands.contains(&command)
        || alternate == Some(command)
        || matches!(
            command,
            groups_ui::CLEAR_ALL
                | groups_ui::TOGGLE_PURGE
                | groups_ui::TOGGLE_WRAP
                | groups_ui::TOGGLE_LINE_GROUPING
        )
        || listbox::is_action(command)
    {
        post_command(dialog, command);
    }
}
