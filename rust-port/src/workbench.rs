use std::{
    cell::Cell,
    io,
    ptr::{null, null_mut},
};

use serde::{Deserialize, Serialize};
use windows_sys::{
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::*,
        UI::{
            Controls::{DRAWITEMSTRUCT, ODT_BUTTON, WM_MOUSELEAVE},
            Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

use crate::ui_text::tr_w;
use crate::{dark_mode::Theme, dpi, svg_icons, tooltips::Tooltips};

#[cfg(test)]
#[path = "workbench/rail_tests.rs"]
mod rail_tests;

pub const MENU: u16 = 44175;
pub const MINIMIZE: u16 = 44176;
pub const MAXIMIZE: u16 = 44177;
pub const CLOSE: u16 = 44178;
pub const PREFERENCES: u16 = 44179;
pub const TOOLBAR_COMMANDS: u16 = 44180;
pub const RECENT_FILES: u16 = 44181;
pub const MENU_OVERFLOW: u16 = 44182;
pub const FILE_PREVIEW: u16 = 44184;
pub const RAIL_COMPARE: u16 = 44185;
pub const RAIL_PREVIEW: u16 = 44186;
pub const RAIL_MACROS: u16 = 44187;
pub const RAIL_OVERFLOW: u16 = 44188;
pub const COMPARE_CLOSE: u16 = 44189;
pub const RAIL_PROTECTION: u16 = 44211;
pub const FILE_PROTECTION: u16 = 44212;
pub const FIRST_TITLE_MENU: u16 = 44300;
pub const LAST_TITLE_MENU: u16 = FIRST_TITLE_MENU + 31;

/// The menu bar also holds the settings that no title bar menu shows, as a disabled item.
pub fn is_shown_menu(bar: HMENU, index: i32) -> bool {
    let state = unsafe { GetMenuState(bar, index as u32, MF_BYPOSITION) };
    state & MF_GRAYED == 0
}

/// A heading of the title bar, or the button that holds the ones that do not fit.
pub fn is_title_menu(command: u16) -> bool {
    command == MENU_OVERFLOW || (FIRST_TITLE_MENU..=LAST_TITLE_MENU).contains(&command)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Palette {
    pub frame: COLORREF,
    pub sidebar: COLORREF,
    pub surface: COLORREF,
    pub control: COLORREF,
    pub hover: COLORREF,
    pub selection: COLORREF,
    pub secondary: COLORREF,
    pub border: COLORREF,
    pub text: COLORREF,
    pub muted: COLORREF,
    pub accent: COLORREF,
}

impl Palette {
    pub fn new(theme: &Theme) -> Self {
        let mut palette = Self::appearance(theme.dark(), theme.high_contrast());
        if theme.dark() && !theme.high_contrast()
            && crate::preferences::extra::with_current(|s| s.dark_tone != 0)
        {
            let colors = theme.colors();
            palette.frame = colors.background;
            palette.sidebar = colors.background;
            palette.surface = colors.pure_background;
            palette.control = colors.softer_background;
            palette.hover = colors.hot_background;
            palette.selection = colors.hot_background;
            palette.border = colors.edge;
            palette.text = colors.text;
            palette.muted = colors.disabled_text;
        }
        palette
    }

    pub fn appearance(dark: bool, high_contrast: bool) -> Self {
        crate::ui_design::palette(dark, high_contrast)
    }
}

pub const fn rgb(color: u32) -> COLORREF {
    (color & 255) << 16 | (color & 0xff00) | (color >> 16 & 255)
}

/// Draws a control in memory and shows the finished picture at once. A control that erases
/// itself on the screen before it draws is seen empty for a moment, which flickers under a
/// moving pointer. What `draw` leaves out keeps what is on the screen.
pub(crate) fn buffered(dc: HDC, bounds: RECT, draw: impl FnOnce(HDC)) {
    use windows_sys::Win32::UI::Controls::{
        BP_PAINTPARAMS, BPBF_COMPATIBLEBITMAP, BPPF_NOCLIP, BeginBufferedPaint, BufferedPaintInit, EndBufferedPaint,
    };
    // Keeps the bitmaps between two paintings. The window thread needs them until the process ends.
    thread_local! { static BUFFERS: bool = unsafe { BufferedPaintInit() } >= 0; }
    let parameters = BP_PAINTPARAMS {
        cbSize: size_of::<BP_PAINTPARAMS>() as u32,
        dwFlags: BPPF_NOCLIP,
        ..Default::default()
    };
    let mut memory: HDC = null_mut();
    let buffer = if BUFFERS.with(|ready| *ready) && bounds.right > bounds.left && bounds.bottom > bounds.top {
        unsafe { BeginBufferedPaint(dc, &bounds, BPBF_COMPATIBLEBITMAP, &parameters, &mut memory) }
    } else {
        0
    };
    if buffer == 0 {
        return draw(dc);
    }
    unsafe {
        let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
        BitBlt(memory, bounds.left, bounds.top, width, height, dc, bounds.left, bounds.top, SRCCOPY);
        SelectObject(memory, GetCurrentObject(dc, OBJ_FONT as u32));
    }
    draw(memory);
    unsafe { EndBufferedPaint(buffer, 1) };
}

pub fn fill(dc: HDC, rect: RECT, color: COLORREF) {
    unsafe {
        let previous = SetDCBrushColor(dc, color);
        FillRect(dc, &rect, GetStockObject(DC_BRUSH));
        SetDCBrushColor(dc, previous);
    }
}

pub fn rounded(dc: HDC, rect: RECT, radius: i32, background: COLORREF, edge: COLORREF) {
    if rect.right <= rect.left || rect.bottom <= rect.top {
        return;
    }
    unsafe {
        let brush = SelectObject(dc, GetStockObject(DC_BRUSH));
        let pen = SelectObject(dc, GetStockObject(DC_PEN));
        let old_fill = SetDCBrushColor(dc, background);
        let old_edge = SetDCPenColor(dc, edge);
        RoundRect(
            dc,
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
            radius,
            radius,
        );
        SetDCPenColor(dc, old_edge);
        SetDCBrushColor(dc, old_fill);
        SelectObject(dc, pen);
        SelectObject(dc, brush);
    }
}

/// A filled box whose corners are blended with what is behind it.
pub fn smooth_box(dc: HDC, rect: RECT, radius: i32, color: COLORREF) {
    let size = 2 * radius;
    if rect.right - rect.left < size || rect.bottom - rect.top < size {
        return fill(dc, rect, color);
    }
    for (left, top) in [
        (rect.left, rect.top),
        (rect.right - size, rect.top),
        (rect.left, rect.bottom - size),
        (rect.right - size, rect.bottom - size),
    ] {
        svg_icons::draw(dc, "disc", RECT { left, top, right: left + size, bottom: top + size }, size, color);
    }
    fill(dc, inset(rect, radius, 0), color);
    fill(dc, inset(rect, 0, radius), color);
}

/// The highlight of a row in the document column, with an outline when it has the keyboard.
pub fn sidebar_highlight(dc: HDC, rect: RECT, color: COLORREF, outline: Option<COLORREF>, dpi: u32) {
    let radius = dpi::scale(crate::ui_design::SIDEBAR_RADIUS, dpi);
    if let Some(outline) = outline {
        smooth_box(dc, rect, radius, outline);
        smooth_box(dc, inset(rect, 1, 1), radius - 1, color);
    } else {
        smooth_box(dc, rect, radius, color);
    }
}

/// The name of a group of rows: smaller and quieter than the rows, without a line.
pub fn sidebar_label(dc: HDC, font: HFONT, text: &[u16], bounds: RECT, color: COLORREF) {
    let mut face = LOGFONTW::default();
    let small = unsafe {
        if GetObjectW(font, std::mem::size_of::<LOGFONTW>() as i32, (&raw mut face).cast()) == 0 {
            null_mut()
        } else {
            face.lfHeight = face.lfHeight * 12 / crate::ui_design::BODY_PX;
            CreateFontIndirectW(&face)
        }
    };
    label(dc, if small.is_null() { font } else { small }, text, bounds, color, DT_LEFT);
    if !small.is_null() {
        unsafe { DeleteObject(small) };
    }
}

pub fn inset(rect: RECT, horizontal: i32, vertical: i32) -> RECT {
    RECT {
        left: rect.left + horizontal,
        right: rect.right - horizontal,
        top: rect.top + vertical,
        bottom: rect.bottom - vertical,
    }
}

pub fn label(
    dc: HDC,
    font: HFONT,
    text: &[u16],
    mut bounds: RECT,
    color: COLORREF,
    alignment: u32,
) {
    if bounds.right <= bounds.left || bounds.bottom <= bounds.top {
        return;
    }
    unsafe {
        let font = if font.is_null() {
            GetStockObject(DEFAULT_GUI_FONT)
        } else {
            font
        };
        let old_font = SelectObject(dc, font);
        let old_mode = SetBkMode(dc, TRANSPARENT as i32);
        let old_text = SetTextColor(dc, color);
        DrawTextW(
            dc,
            text.as_ptr(),
            text.len() as i32,
            &mut bounds,
            alignment | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SetTextColor(dc, old_text);
        SetBkMode(dc, old_mode);
        SelectObject(dc, old_font);
    }
}

pub struct Header {
    tips: Tooltips,
    zoomed: Cell<bool>,
    band: HWND,
    rail: HWND,
    explorer_title: HWND,
    toggle_tabs: HWND,
    tabs_hidden: Cell<bool>,
    tab_labels: [*const u16; 2],
    menu_headings: Vec<MenuHeading>,
    overflow: HWND,
    overflow_start: Cell<Option<usize>>,
    file_actions: [HWND; 3],
    rail_buttons: [RailButton; 9],
    rail_icons: Cell<RailIcons>,
    rail_overflow: HWND,
    rail_visible: Cell<usize>,
    manage: HWND,
    caption: [HWND; 3],
    preview: HWND,
    /// Turns editing in the preview on and off.
    edit: HWND,
    edit_labels: [*const u16; 2],
    editing: Cell<bool>,
    format_row: HWND,
    format_style: HWND,
    format: Vec<HWND>,
    /// Opens a menu with the tools that a narrow preview has no room for.
    format_more: HWND,
    preview_available: Cell<bool>,
    /// In the place of the preview button for a document that a browser shows.
    browser: HWND,
    browser_available: Cell<bool>,
    /// The lock at the right end of the path line, a twin of the one in the rail.
    protection: HWND,
    protection_shown: Cell<Protection>,
    protection_labels: [*const u16; 3],
    preview_open: Cell<bool>,
    preview_labels: [*const u16; 2],
    /// On the divider of the preview: gives it the whole document area and back.
    preview_expand: HWND,
    expand_labels: [*const u16; 2],
    expand_tips: [*const u16; 2],
    comparison: HWND,
    comparison_close: HWND,
    paths: [HWND; 2],
}

struct RailButton {
    window: HWND,
    command: u16,
    label: *const u16,
}

struct MenuHeading {
    window: HWND,
    index: usize,
    label: Vec<u16>,
    width: Cell<i32>,
}

impl MenuHeading {
    fn apply_font(&self, metrics: &dpi::Metrics) {
        metrics.apply_font(self.window);
        let mut size = windows_sys::Win32::Foundation::SIZE::default();
        unsafe {
            let dc = GetDC(self.window);
            if !dc.is_null() {
                let font = SendMessageW(self.window, WM_GETFONT, 0, 0) as HFONT;
                let previous = SelectObject(dc, font);
                GetTextExtentPoint32W(
                    dc,
                    self.label.as_ptr(),
                    (self.label.len() - 1) as i32,
                    &mut size,
                );
                SelectObject(dc, previous);
                ReleaseDC(self.window, dc);
            }
        }
        self.width
            .set((size.cx + metrics.scale(16)).max(metrics.scale(42)));
    }
}

/// Space between two parts of the window that can be dragged.
pub const DIVIDER_WIDTH: i32 = 5;
/// The preview's divider holds a button, which fits between the two sides.
pub const PREVIEW_DIVIDER_WIDTH: i32 = 15;
const CAPSULE_HEIGHT: i32 = 40;
const COMMAND_BAND: usize = 1;
const FILE_HEADER: usize = 2;
const ACTIVITY_RAIL: usize = 3;
const EXPLORER_HEADER: usize = 4;
const COMPARISON_HEADER: usize = 5;
const FORMAT_ROW: usize = 6;
const FORMAT_ROW_HEIGHT: i32 = 33;
const FORMAT_STYLE_WIDTH: i32 = 96;

/// The buttons above a preview that is edited: command, label, icon and the style they show.
/// The lists begin a group of their own.
const FORMAT_BUTTONS: [(u16, *const u16, &str, u8); 8] = {
    use crate::markdown_preview as preview;
    [
        (preview::FORMAT_BOLD, w!("Bold (Ctrl+B)"), "lucide-bold", preview::BOLD),
        (preview::FORMAT_ITALIC, w!("Italic (Ctrl+I)"), "lucide-italic", preview::ITALIC),
        (preview::FORMAT_STRIKE, w!("Strikethrough"), "lucide-strikethrough", preview::STRIKE),
        (preview::FORMAT_CODE, w!("Inline Code"), "lucide-code", preview::CODE),
        (preview::FORMAT_LINK, w!("Link (Ctrl+K)"), "lucide-link", preview::LINK),
        (preview::FORMAT_BULLET, w!("Bulleted List"), "lucide-list", 0),
        (preview::FORMAT_NUMBER, w!("Numbered List"), "lucide-list-ordered", 0),
        (preview::FORMAT_TASK, w!("Task List"), "lucide-list-todo", 0),
    ]
};

/// The names of the paragraph styles: plain text and the six headings.
pub const PARAGRAPH_STYLES: [*const u16; 7] = [
    w!("Body Text"),
    w!("Heading 1"),
    w!("Heading 2"),
    w!("Heading 3"),
    w!("Heading 4"),
    w!("Heading 5"),
    w!("Heading 6"),
];
const EXPLORER_TITLE_HEIGHT: i32 = 30;
const COLOR: *const u16 = w!("notex.ChromeColor");
const TEXT: *const u16 = w!("notex.ChromeText");
const BORDER: *const u16 = w!("notex.ChromeBorder");
const FILE_ACTION_INSET: *const u16 = w!("notex.FileActionInset");
/// Set on a file header whose document is password-protected: it shows a lock.
const FILE_PROTECTED: *const u16 = w!("notex.FileProtected");
const ACTIVE: *const u16 = w!("notex.ActivitySelected");
const DIVIDER_HOT: *const u16 = w!("notex.PreviewDividerHot");
const BUTTON_SUBCLASS: usize = 1;

/// The icons of the activity rail that the user wants to see.
#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct RailIcons {
    pub explorer: bool,
    pub search: bool,
    pub workspace: bool,
    pub outline: bool,
    pub compare: bool,
    pub split: bool,
    pub password: bool,
    pub preview: bool,
    pub macros: bool,
}

impl Default for RailIcons {
    fn default() -> Self {
        let mut icons = Self::from_flags([true; 9]);
        icons.password = false;
        icons
    }
}

impl RailIcons {
    /// In the order of the rail, from the top.
    pub fn flags(self) -> [bool; 9] {
        let Self { explorer, search, workspace, outline, compare, split, password, preview, macros } = self;
        [explorer, search, workspace, outline, compare, split, password, preview, macros]
    }

    pub fn from_flags(flags: [bool; 9]) -> Self {
        let [explorer, search, workspace, outline, compare, split, password, preview, macros] = flags;
        Self { explorer, search, workspace, outline, compare, split, password, preview, macros }
    }
}

/// What the locks in the rail and the path line stand for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Protection {
    None,
    Password,
    /// The document has a password that was not entered yet.
    Locked,
    Unknown,
}

#[derive(Clone, Copy)]
enum ButtonKind {
    ToggleTabs,
    MenuHeading,
    MenuOverflow,
    /// An icon on the surface of the document.
    Surface(&'static str),
    /// A text that opens a menu.
    Choice,
    PreviewExpand,
    TabClose,
    FileAction(usize),
    Rail(&'static str),
    Caption(usize),
}

/// The button on the preview's divider was pulled: the client x where it was pressed, and
/// the point where the pointer is now.
pub const PREVIEW_GRIP: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 63;

struct ButtonState {
    command: usize,
    kind: ButtonKind,
    paint: Cell<(Palette, bool)>,
    /// Where the pointer pressed the button, while it may still become a drag.
    press: Cell<Option<i32>>,
}

fn button_state(window: HWND) -> Option<*const ButtonState> {
    let mut data = 0;
    (unsafe { GetWindowSubclass(window, Some(button_proc), BUTTON_SUBCLASS, &mut data) } != 0)
        .then_some(data as *const ButtonState)
}

impl Header {
    pub fn new(
        owner: HWND,
        instance: HINSTANCE,
        ids: [u16; 5],
        [new_file, open_file]: [u16; 2],
    ) -> io::Result<Self> {
        let band = surface(owner, instance, COMMAND_BAND)?;
        let [search, split, explorer, workspace, outline] = ids;
        let tips = Tooltips::new(owner, instance);
        let create_button = |id, label, kind| {
            let label = tr_w(label);
            let window = button(owner, instance, id, label, kind)?;
            tips.add_button(window, label);
            Ok::<_, io::Error>(window)
        };
        let rail = |command, label, icon| {
            let label = tr_w(label);
            let window = create_button(command, label, ButtonKind::Rail(icon))?;
            Ok::<_, io::Error>(RailButton {
                window,
                command,
                label,
            })
        };
        let tab_labels = [w!("Hide Tabs"), w!("Show Tabs")].map(tr_w);
        let preview_labels = [w!("Open Markdown Preview"), w!("Close Markdown Preview")].map(tr_w);
        let protection_labels = [w!("Set Password"), w!("Password Protection"), w!("Enter Password")].map(tr_w);
        let edit_labels = [w!("Edit in the Preview"), w!("Stop Editing in the Preview")].map(tr_w);
        let expand_labels = [w!("Show Only the Preview"), w!("Show Source and Preview")].map(tr_w);
        let expand_tips = [
            w!("Click to show only the preview, drag to resize"),
            w!("Click to show the source, drag to resize"),
        ].map(tr_w);
        let header = Self {
            tips,
            zoomed: Cell::new(false),
            band,
            rail: surface(owner, instance, ACTIVITY_RAIL)?,
            explorer_title: surface(owner, instance, EXPLORER_HEADER)?,
            toggle_tabs: create_button(explorer, tab_labels[0], ButtonKind::ToggleTabs)?,
            tabs_hidden: Cell::new(false),
            tab_labels,
            menu_headings: Vec::new(),
            overflow: create_button(
                MENU_OVERFLOW,
                w!("More Menus"),
                ButtonKind::MenuOverflow,
            )?,
            overflow_start: Cell::new(None),
            file_actions: [
                create_button(new_file, w!("New File"), ButtonKind::FileAction(0))?,
                create_button(open_file, w!("Open File…"), ButtonKind::FileAction(1))?,
                create_button(RECENT_FILES, w!("Recent Files"), ButtonKind::FileAction(2))?,
            ],
            rail_buttons: [
                rail(explorer, w!("Open Editors"), "lucide-files")?,
                // One entry for every search: the dialog's tabs reach Replace, Find
                // in Files and Mark. Not "Search", the name of the menu.
                rail(
                    search,
                    w!("Find"),
                    "lucide-search",
                )?,
                rail(workspace, w!("Folder as Workspace"), "lucide-folder-tree")?,
                rail(outline, w!("Function List"), "lucide-square-function")?,
                rail(
                    RAIL_COMPARE,
                    w!("Compare Files"),
                    "lucide-git-compare-arrows",
                )?,
                rail(
                    split,
                    w!("Show document in both editors"),
                    "lucide-columns-2",
                )?,
                // The lock is closed while the document has a password.
                rail(RAIL_PROTECTION, w!("Password Protection"), "lock")?,
                rail(
                    RAIL_PREVIEW,
                    w!("Markdown Preview"),
                    "lucide-book-open-text",
                )?,
                rail(
                    RAIL_MACROS,
                    w!("Macros"),
                    "lucide-workflow",
                )?,
            ],
            rail_overflow: create_button(
                RAIL_OVERFLOW,
                w!("More Sidebar Actions"),
                ButtonKind::Rail("lucide-ellipsis-vertical"),
            )?,
            rail_icons: Cell::default(),
            rail_visible: Cell::new(0),
            manage: create_button(
                PREFERENCES,
                w!("Manage"),
                ButtonKind::Rail("lucide-settings"),
            )?,
            caption: [
                create_button(MINIMIZE, w!("Minimize"), ButtonKind::Caption(0))?,
                create_button(MAXIMIZE, w!("Maximize or restore"), ButtonKind::Caption(1))?,
                create_button(CLOSE, w!("Close window"), ButtonKind::Caption(2))?,
            ],
            preview: create_button(FILE_PREVIEW, preview_labels[0], ButtonKind::Surface("preview-eye"))?,
            edit: create_button(crate::markdown_preview::EDIT_COMMAND, edit_labels[0], ButtonKind::Surface("lucide-pencil"))?,
            edit_labels,
            editing: Cell::new(false),
            format_style: create_button(crate::markdown_preview::STYLE_MENU, w!("Paragraph Style"), ButtonKind::Choice)?,
            format: FORMAT_BUTTONS.iter()
                .map(|&(command, label, icon, _)| create_button(command, label, ButtonKind::Surface(icon)))
                .collect::<io::Result<_>>()?,
            format_more: create_button(crate::markdown_preview::MORE_MENU, w!("More Tools"), ButtonKind::Surface("lucide-ellipsis"))?,
            // Below its buttons, so made after them.
            format_row: surface(owner, instance, FORMAT_ROW)?,
            preview_available: Cell::new(false),
            browser: create_button(crate::file_ops::DEFAULT_BROWSER, w!("View in Browser"), ButtonKind::Surface("lucide-globe"))?,
            browser_available: Cell::new(false),
            protection: create_button(FILE_PROTECTION, protection_labels[0], ButtonKind::Surface("lock"))?,
            // Not a state yet, so that the first document names the lock.
            protection_shown: Cell::new(Protection::Unknown),
            protection_labels,
            preview_open: Cell::new(false),
            preview_labels,
            preview_expand: create_button(
                crate::markdown_preview::FULL_COMMAND,
                expand_labels[0],
                ButtonKind::PreviewExpand,
            )?,
            expand_labels,
            expand_tips,
            comparison: surface(owner, instance, COMPARISON_HEADER)?,
            comparison_close: create_button(
                COMPARE_CLOSE,
                w!("Close comparison"),
                ButtonKind::TabClose,
            )?,
            paths: [
                surface(owner, instance, FILE_HEADER)?,
                surface(owner, instance, FILE_HEADER)?,
            ],
        };
        tips.set_button_label(header.caption[1], tr_w(w!("Maximize window")));
        Ok(header)
    }

    pub fn add_title_menus(
        &mut self,
        source: HMENU,
        instance: HINSTANCE,
        metrics: &dpi::Metrics,
    ) -> io::Result<()> {
        let owner = unsafe { GetParent(self.band) };
        for index in 0..unsafe { GetMenuItemCount(source) }.max(0) as usize {
            if index > usize::from(LAST_TITLE_MENU - FIRST_TITLE_MENU) {
                break;
            }
            if self
                .menu_headings
                .iter()
                .any(|heading| heading.index == index)
                || unsafe { GetSubMenu(source, index as i32) }.is_null()
                || !is_shown_menu(source, index as i32)
            {
                continue;
            }
            let mut raw = [0u16; 128];
            let length = unsafe {
                GetMenuStringW(
                    source,
                    index as u32,
                    raw.as_mut_ptr(),
                    raw.len() as i32,
                    MF_BYPOSITION,
                )
            };
            if length == 0 {
                continue;
            }
            let label = title_menu_label(&raw[..length as usize]);
            let window = button(
                owner,
                instance,
                FIRST_TITLE_MENU + index as u16,
                label.as_ptr(),
                ButtonKind::MenuHeading,
            )?;
            self.tips.add_button(window, label.as_ptr());
            let heading = MenuHeading {
                window,
                index,
                label,
                width: Cell::new(0),
            };
            heading.apply_font(metrics);
            self.menu_headings.push(heading);
        }
        Ok(())
    }

    pub fn apply_font(&self, metrics: &dpi::Metrics) {
        for window in [
            self.band,
            self.rail,
            self.toggle_tabs,
            self.overflow,
            self.preview,
            self.browser,
            self.protection,
            self.edit,
            self.format_style,
            self.format_more,
            self.preview_expand,
            self.comparison,
            self.comparison_close,
            self.rail_overflow,
            self.manage,
            self.explorer_title,
        ]
        .into_iter()
        .chain(self.file_actions)
        .chain(self.format.iter().copied())
        .chain(self.rail_buttons.iter().map(|item| item.window))
        .chain(self.caption)
        .chain(self.paths)
        {
            metrics.apply_font(window);
        }
        for heading in &self.menu_headings {
            heading.apply_font(metrics);
        }
    }

    pub fn appearance(&self, theme: &Theme) {
        let palette = Palette::new(theme);
        self.tips.appearance(palette);
        for (window, background) in [
            (self.band, palette.frame),
            (self.rail, palette.frame),
            (self.explorer_title, palette.sidebar),
            (self.paths[0], palette.surface),
            (self.paths[1], palette.surface),
            (self.comparison, palette.surface),
            (self.format_row, palette.surface),
        ] {
            unsafe {
                SetPropW(window, COLOR, (background as usize + 1) as _);
                SetPropW(window, TEXT, (palette.muted as usize + 1) as _);
                SetPropW(window, BORDER, (palette.border as usize + 1) as _);
                InvalidateRect(window, null(), 0);
            }
        }
        unsafe { SetPropW(self.explorer_title, TEXT, (crate::ui_design::sidebar(palette).label as usize + 1) as _) };
        for window in [
            self.toggle_tabs,
            self.overflow,
            self.preview,
            self.browser,
            self.protection,
            self.edit,
            self.format_style,
            self.format_more,
            self.preview_expand,
            self.comparison_close,
            self.rail_overflow,
            self.manage,
        ]
        .into_iter()
        .chain(self.file_actions)
        .chain(self.format.iter().copied())
        .chain(self.rail_buttons.iter().map(|item| item.window))
        .chain(self.caption)
        .chain(self.menu_headings.iter().map(|heading| heading.window))
        {
            unsafe {
                if let Some(state) = button_state(window) {
                    (*state).paint.set((palette, theme.high_contrast()));
                }
                InvalidateRect(window, null(), 0);
            }
        }
    }

    pub fn add_tooltip(&self, button: HWND, title: *const u16) {
        self.tips.add_button(button, title);
    }

    pub fn layout(
        &self,
        children: &mut ChildLayout,
        bounds: RECT,
        dpi: u32,
        visible: bool,
        menu_visible: bool,
        tabs_hidden: bool,
    ) -> RECT {
        let maximized = unsafe { IsZoomed(GetParent(self.band)) } != 0;
        if self.zoomed.replace(maximized) != maximized {
            self.tips.set_button_label(
                self.caption[1],
                tr_w(if maximized {
                    w!("Restore window")
                } else {
                    w!("Maximize window")
                }),
            );
        }
        let scale = |n| dpi::scale(n, dpi);
        let width = (bounds.right - bounds.left).max(0);
        let button_height = if visible {
            scale(36).min((bounds.bottom - bounds.top - 1).max(0))
        } else {
            0
        };
        // The band paints the separator below the buttons' client areas.
        let height = button_height + i32::from(button_height > 0);
        let caption_width = scale(37).min(((width - scale(74)).max(0) / 3).max(scale(17)));
        let y = bounds.top;
        let right = bounds.right;
        children.position(self.band, bounds.left, y, width, height, height > 0, false);
        if self.tabs_hidden.replace(tabs_hidden) != tabs_hidden {
            let label = self.tab_labels[usize::from(tabs_hidden)];
            unsafe { SetWindowTextW(self.toggle_tabs, label) };
            self.tips.set_button_label(self.toggle_tabs, label);
        }
        let menu_right = (right - 3 * caption_width).max(bounds.left);
        let toggle_width = scale(44).min(menu_right - bounds.left);
        children.position(
            self.toggle_tabs,
            bounds.left,
            y,
            toggle_width,
            button_height,
            button_height > 0 && toggle_width > 0,
            true,
        );
        let mut x = bounds.left + toggle_width;
        let menus_shown = button_height > 0 && menu_visible;
        let menus_width: i32 = self
            .menu_headings
            .iter()
            .map(|heading| heading.width.get())
            .sum();
        let available = menu_right - x;
        let overflow_width = if menus_shown && menus_width > available {
            scale(32).min(available)
        } else {
            0
        };
        let mut overflow_start = None;
        for heading in &self.menu_headings {
            let width = heading.width.get();
            let show =
                menus_shown && overflow_start.is_none() && x + width <= menu_right - overflow_width;
            children.position(heading.window, x, y, width, button_height, show, true);
            if show {
                x += width;
            } else if menus_shown && overflow_start.is_none() {
                overflow_start = Some(heading.index);
            }
        }
        self.overflow_start.set(overflow_start);
        children.position(
            self.overflow,
            x,
            y,
            overflow_width,
            button_height,
            overflow_start.is_some() && overflow_width >= scale(16),
            true,
        );
        for (index, button) in self.caption.into_iter().enumerate() {
            let x = (right - (3 - index as i32) * caption_width).max(bounds.left);
            children.position(
                button,
                x,
                y,
                (right - x).min(caption_width),
                button_height,
                button_height > 0,
                true,
            );
        }
        RECT {
            top: y + height,
            ..bounds
        }
    }

    pub fn layout_rail(
        &self,
        children: &mut ChildLayout,
        bounds: RECT,
        dpi: u32,
        visible: bool,
    ) -> RECT {
        let width = if visible {
            dpi::scale(44, dpi).min((bounds.right - bounds.left).max(0))
        } else {
            0
        };
        let height = (bounds.bottom - bounds.top).max(0);
        // The rail owns a one-physical-pixel separator. Sibling owner-drawn
        // buttons must not cover it when their backgrounds are repainted.
        let button_width = (width - 1).max(0);
        let count = self.rail_items().count();
        let button = (height / (count as i32 + 1)).clamp(dpi::scale(34, dpi), dpi::scale(43, dpi));
        let slots = if button_width > 0 {
            (height / button) as usize
        } else {
            0
        };
        let overflow = slots > 1 && slots - 1 < count;
        let shown = slots.saturating_sub(1 + usize::from(overflow)).min(count);
        self.rail_visible.set(shown);
        children.position(
            self.rail,
            bounds.left,
            bounds.top,
            width,
            height,
            width > 0 && height > 0,
            false,
        );
        let mut index = 0;
        for (item, available) in self.rail_buttons.iter().zip(self.rail_available()) {
            children.position(
                item.window,
                bounds.left,
                bounds.top + button * index as i32,
                button_width,
                button,
                available && index < shown,
                true,
            );
            index += usize::from(available);
        }
        children.position(
            self.rail_overflow,
            bounds.left,
            bounds.top + button * shown as i32,
            button_width,
            button,
            overflow,
            true,
        );
        children.position(
            self.manage,
            bounds.left,
            (bounds.bottom - button).max(bounds.top),
            button_width,
            button,
            slots > 0,
            true,
        );
        RECT {
            left: bounds.left + width,
            ..bounds
        }
    }

    pub fn activity(&self, explorer: bool, workspace: bool, outline: bool) {
        for (window, selected) in [
            (self.rail_buttons[0].window, explorer),
            (self.rail_buttons[2].window, workspace),
            (self.rail_buttons[3].window, outline),
        ] {
            set_active(window, selected);
        }
    }

    /// The icons the user chose, without the preview when the document has none.
    fn rail_available(&self) -> [bool; 9] {
        let mut icons = self.rail_icons.get();
        icons.preview &= self.preview_available.get();
        icons.flags()
    }

    /// Takes effect with the next layout.
    pub fn set_rail_icons(&self, icons: RailIcons) {
        self.rail_icons.set(icons);
    }

    fn rail_items(&self) -> impl Iterator<Item = &RailButton> {
        self.rail_buttons
            .iter()
            .zip(self.rail_available())
            .filter_map(|(item, available)| available.then_some(item))
    }

    pub fn hidden_rail_actions(&self) -> impl Iterator<Item = (u16, *const u16)> {
        self.rail_items()
            .skip(self.rail_visible.get())
            .map(|item| (item.command, item.label))
    }

    pub fn rail_anchor(&self, command: u16) -> Option<RECT> {
        let window = self
            .rail_items()
            .find(|item| item.command == command)
            .map(|item| item.window)
            .filter(|&window| unsafe { IsWindowVisible(window) } != 0)
            .unwrap_or(self.rail_overflow);
        let mut rect = RECT::default();
        (unsafe { IsWindowVisible(window) != 0 && GetWindowRect(window, &mut rect) != 0 })
            .then_some(rect)
    }

    pub fn rail_selected(&self, command: u16, selected: bool) {
        if let Some(item) = self
            .rail_buttons
            .iter()
            .find(|item| item.command == command)
        {
            set_active(item.window, selected);
        }
    }

    pub fn caption_at(&self, point: windows_sys::Win32::Foundation::POINT) -> bool {
        let within = |window| {
            let mut rect = RECT::default();
            (unsafe { IsWindowVisible(window) != 0 && GetWindowRect(window, &mut rect) != 0 })
                && (rect.left..rect.right).contains(&point.x)
                && (rect.top..rect.bottom).contains(&point.y)
        };
        within(self.band)
            && ![self.toggle_tabs, self.overflow]
                .into_iter()
                .chain(self.caption)
                .chain(self.menu_headings.iter().map(|heading| heading.window))
                .any(within)
    }

    pub fn menu_anchor(&self, manage: bool) -> RECT {
        let mut rect = RECT::default();
        unsafe {
            GetWindowRect(
                if manage {
                    self.manage
                } else {
                    self.menu_headings
                        .iter()
                        .find(|heading| IsWindowVisible(heading.window) != 0)
                        .map_or(self.toggle_tabs, |heading| heading.window)
                },
                &mut rect,
            );
        }
        rect
    }

    pub fn title_menu_anchor(&self, index: usize) -> Option<RECT> {
        let heading = self
            .menu_headings
            .iter()
            .find(|heading| heading.index == index)?;
        let mut rect = RECT::default();
        (unsafe {
            IsWindowVisible(heading.window) != 0 && GetWindowRect(heading.window, &mut rect) != 0
        })
        .then_some(rect)
    }

    /// Marks the heading whose menu is open.
    pub fn set_title_menu_open(&self, command: u16, open: bool) {
        let window = if command == MENU_OVERFLOW {
            Some(self.overflow)
        } else {
            let index = usize::from(command - FIRST_TITLE_MENU);
            self.menu_headings.iter().find(|heading| heading.index == index).map(|heading| heading.window)
        };
        if let Some(window) = window {
            set_active(window, open);
            // The menu loop paints only when it is idle.
            unsafe { UpdateWindow(window) };
        }
    }

    pub fn overflow_menu(&self) -> Option<(usize, RECT)> {
        let start = self.overflow_start.get()?;
        let mut rect = RECT::default();
        (unsafe {
            IsWindowVisible(self.overflow) != 0 && GetWindowRect(self.overflow, &mut rect) != 0
        })
        .then_some((start, rect))
    }

    pub fn layout_explorer(
        &self,
        children: &mut ChildLayout,
        bounds: RECT,
        dpi: u32,
        visible: bool,
    ) -> i32 {
        let scale = |n| dpi::scale(n, dpi);
        let width = (bounds.right - bounds.left).max(0);
        let available = if visible && width > 0 {
            (bounds.bottom - bounds.top).max(0)
        } else {
            0
        };
        let title = scale(EXPLORER_TITLE_HEIGHT).min(available);
        let row = scale(crate::ui_design::SIDEBAR_ROW);
        let action_count = if width >= scale(78) {
            ((available - title - scale(64)).max(0) / row) as usize
        } else {
            0
        }
        .min(self.file_actions.len());
        let height =
            title + action_count as i32 * row;
        children.position(
            self.explorer_title,
            bounds.left,
            bounds.top,
            width,
            height,
            height > 0 && width > 0,
            false,
        );
        for (index, action) in self.file_actions.into_iter().enumerate() {
            children.position(
                action,
                bounds.left + scale(crate::ui_design::SIDEBAR_INSET),
                bounds.top + title + index as i32 * row,
                width.saturating_sub(2 * scale(crate::ui_design::SIDEBAR_INSET)),
                row,
                index < action_count,
                true,
            );
        }
        height
    }

    pub fn recent_anchor(&self) -> windows_sys::Win32::Foundation::POINT {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(self.file_actions[2], &mut rect) };
        windows_sys::Win32::Foundation::POINT {
            x: rect.left,
            y: rect.bottom,
        }
    }

    pub fn file(&self, pane: usize, text: &str, protected: bool) {
        unsafe {
            if !GetPropW(self.paths[pane], FILE_PROTECTED).is_null() != protected {
                SetPropW(self.paths[pane], FILE_PROTECTED, usize::from(protected) as _);
                InvalidateRect(self.paths[pane], null(), 0);
            }
        }
        let text: Vec<_> = text.encode_utf16().chain([0]).collect();
        let mut previous = [0u16; 512];
        let old_length = unsafe {
            GetWindowTextW(
                self.paths[pane],
                previous.as_mut_ptr(),
                previous.len() as i32,
            )
        } as usize;
        if text.len() == old_length + 1 && text[..old_length] == previous[..old_length] {
            return;
        }
        unsafe {
            SetWindowTextW(self.paths[pane], text.as_ptr());
            InvalidateRect(self.paths[pane], null(), 0);
        }
    }

    /// Puts the button in the gap of `divider`, or at the left edge of `area` when the
    /// preview is alone. It is as wide as the gap, so it covers neither the source's
    /// scroll bar nor the text of the preview.
    pub fn layout_preview_expand(&self, children: &mut ChildLayout, area: RECT, divider: Option<RECT>, dpi: u32, visible: bool) {
        let full = divider.is_none();
        let (left, width) = divider.map_or((area.left, dpi::scale(PREVIEW_DIVIDER_WIDTH, dpi)), |gap| (gap.left, gap.right - gap.left));
        let size = dpi::scale(CAPSULE_HEIGHT, dpi);
        let height = area.bottom - area.top;
        let visible = visible && height >= 2 * size && area.right - area.left >= 4 * width;
        if !unsafe { GetPropW(self.preview_expand, ACTIVE) }.is_null() != full {
            set_active(self.preview_expand, full);
            unsafe { SetWindowTextW(self.preview_expand, self.expand_labels[usize::from(full)]) };
            self.tips.set_button_label(self.preview_expand, self.expand_tips[usize::from(full)]);
        }
        children.position(
            self.preview_expand,
            left,
            area.top + (height - size) / 2,
            width,
            size,
            visible,
            true,
        );
    }

    /// Whether the pointer is on the preview's divider, away from its button.
    pub fn set_preview_divider_hot(&self, hot: bool) {
        if hot == !unsafe { GetPropW(self.preview_expand, DIVIDER_HOT) }.is_null() {
            return;
        }
        unsafe {
            if hot {
                SetPropW(self.preview_expand, DIVIDER_HOT, 1 as _);
            } else {
                RemovePropW(self.preview_expand, DIVIDER_HOT);
            }
        }
        refresh_preview_divider(self.preview_expand);
    }

    /// The line of the preview's divider in `gap` and its color.
    pub fn preview_divider_line(&self, gap: RECT, palette: Palette, dpi: u32) -> (RECT, COLORREF) {
        preview_line(gap, preview_divider_hot(self.preview_expand), palette, dpi)
    }

    pub fn set_file_preview_available(&self, available: bool) -> bool {
        self.preview_available.replace(available) != available
    }

    /// Only for a document without the preview button, whose place it takes.
    pub fn set_browser_available(&self, available: bool) -> bool {
        self.browser_available.replace(available) != available
    }

    /// Shows whether the document has a password, in both locks and in their names.
    pub fn set_protection(&self, protection: Protection) {
        if self.protection_shown.replace(protection) == protection {
            return;
        }
        let label = self.protection_labels[protection as usize];
        let rail = self.rail_buttons.iter().find(|item| item.command == RAIL_PROTECTION);
        for window in rail.map(|item| item.window).into_iter().chain([self.protection]) {
            set_active(window, protection != Protection::None);
            unsafe {
                SetWindowTextW(window, label);
                InvalidateRect(window, null(), 0);
            }
            self.tips.set_button_label(window, label);
        }
    }

    /// The lock in the path line, on the screen.
    pub fn file_protection_anchor(&self) -> RECT {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(self.protection, &mut rect) };
        rect
    }

    pub fn set_file_preview_open(&self, open: bool) {
        if self.preview_open.replace(open) == open {
            return;
        }
        let label = self.preview_labels[usize::from(open)];
        set_active(self.preview, open);
        self.rail_selected(RAIL_PREVIEW, open);
        unsafe {
            SetWindowTextW(self.preview, label);
            InvalidateRect(self.preview, null(), 0);
        }
        self.tips.set_button_label(self.preview, label);
    }

    /// Whether the preview on screen can be edited, which its button and the tools show.
    pub fn set_preview_editing(&self, editing: bool) {
        if self.editing.replace(editing) == editing {
            return;
        }
        let label = self.edit_labels[usize::from(editing)];
        set_active(self.edit, editing);
        unsafe {
            SetWindowTextW(self.edit, label);
            InvalidateRect(self.edit, null(), 0);
        }
        self.tips.set_button_label(self.edit, label);
    }

    /// Places the tools at the top of the preview and returns the room below them.
    pub fn layout_format(&self, bounds: RECT, dpi: u32, visible: bool) -> RECT {
        let scale = |n| dpi::scale(n, dpi);
        let (width, height) = (bounds.right - bounds.left, scale(FORMAT_ROW_HEIGHT));
        let visible = visible && width > 0 && bounds.bottom - bounds.top > 2 * height;
        let place = |window, left, width, visible: bool| {
            if visible {
                move_child(window, left, bounds.top + if window == self.format_row { 0 } else { scale(2) }, width,
                    if window == self.format_row { height } else { height - scale(5) });
            }
            unsafe { ShowWindow(window, if visible { SW_SHOWNA } else { SW_HIDE }) };
        };
        place(self.format_row, bounds.left, width, visible);
        let mut left = bounds.left + scale(8);
        let right = bounds.right - scale(4);
        place(self.format_style, left, scale(FORMAT_STYLE_WIDTH), visible);
        left += scale(FORMAT_STYLE_WIDTH);
        let gap = |index| scale(if index == 0 || index == 5 { 10 } else { 1 });
        let button = scale(29);
        // As many tools as there is room for, with the button for the others in the last place.
        let mut room = left;
        let ends: Vec<_> = (0..self.format.len()).map(|index| { room += gap(index) + button; room }).collect();
        let shown = if room <= right { ends.len() } else { ends.iter().filter(|&&end| end + scale(1) + button <= right).count() };
        for (index, &window) in self.format.iter().enumerate() {
            place(window, ends[index] - button, button, visible && index < shown);
        }
        let end = if shown == 0 { left } else { ends[shown - 1] };
        place(self.format_more, end + scale(1), button, visible && shown < ends.len());
        RECT { top: bounds.top + if visible { height } else { 0 }, ..bounds }
    }

    /// Shows the format at the caret of the preview in the tools.
    pub fn show_format(&self, format: crate::markdown_preview::Format) {
        use crate::markdown_preview::List;
        let list = match format.list {
            None => usize::MAX,
            Some(List::Bullet) => 5,
            Some(List::Number) => 6,
            Some(List::Task) => 7,
        };
        for (index, (&window, (_, _, _, style))) in self.format.iter().zip(FORMAT_BUTTONS).enumerate() {
            set_active(window, format.style & style != 0 || index == list);
        }
        let name = tr_w(PARAGRAPH_STYLES[usize::from(format.heading.min(6))]);
        unsafe {
            SetWindowTextW(self.format_style, name);
            InvalidateRect(self.format_style, null(), 0);
        }
    }

    /// The tools without a visible button: command, label and whether they are on.
    pub fn hidden_formats(&self) -> Vec<(u16, *const u16, bool)> {
        self.format.iter().zip(FORMAT_BUTTONS)
            .filter(|(window, _)| unsafe { GetWindowLongPtrW(**window, GWL_STYLE) } as u32 & WS_VISIBLE == 0)
            .map(|(&window, (command, label, _, _))| (command, label, !unsafe { GetPropW(window, ACTIVE) }.is_null()))
            .collect()
    }

    /// Where the menu of the paragraph styles or of the other tools opens.
    pub fn format_anchor(&self, more: bool) -> windows_sys::Win32::Foundation::POINT {
        let mut bounds = RECT::default();
        unsafe { GetWindowRect(if more { self.format_more } else { self.format_style }, &mut bounds) };
        windows_sys::Win32::Foundation::POINT { x: bounds.left, y: bounds.bottom }
    }

    pub fn layout_comparison(
        &self,
        children: &mut ChildLayout,
        bounds: RECT,
        dpi: u32,
        title: Option<&str>,
    ) -> RECT {
        let height = if title.is_some() {
            dpi::scale(31, dpi).min((bounds.bottom - bounds.top).max(0))
        } else {
            0
        };
        let width = (bounds.right - bounds.left).max(0);
        let button = dpi::scale(29, dpi).min(width);
        let gap = dpi::scale(5, dpi).min((width - button).max(0));
        if let Some(title) = title {
            let text: Vec<_> = title.encode_utf16().chain([0]).collect();
            let mut previous = [0u16; 1024];
            let length = unsafe {
                GetWindowTextW(
                    self.comparison,
                    previous.as_mut_ptr(),
                    previous.len() as i32,
                )
            } as usize;
            unsafe {
                if text[..text.len() - 1] != previous[..length] {
                    SetWindowTextW(self.comparison, text.as_ptr());
                }
                SetPropW(
                    self.comparison,
                    FILE_ACTION_INSET,
                    (button + 2 * gap) as usize as _,
                );
            }
        }
        children.position(
            self.comparison,
            bounds.left,
            bounds.top,
            width,
            height,
            height > 0,
            false,
        );
        children.position(
            self.comparison_close,
            bounds.right - gap - button,
            bounds.top + 1,
            button,
            (height - 2).max(0),
            height > 2 && width > 0,
            true,
        );
        RECT {
            top: bounds.top + height,
            ..bounds
        }
    }

    pub fn layout_file(
        &self,
        children: &mut ChildLayout,
        pane: usize,
        bounds: RECT,
        dpi: u32,
        visible: bool,
        active: bool,
    ) -> RECT {
        let height = if visible {
            dpi::scale(31, dpi).min((bounds.bottom - bounds.top).max(0))
        } else {
            0
        };
        let window = self.paths[pane];
        let width = (bounds.right - bounds.left).max(0);
        let button = dpi::scale(29, dpi);
        let gap = dpi::scale(5, dpi);
        let has_actions = active && height > 2 && width > 2 * button;
        let preview = has_actions && self.preview_available.get();
        let edit = preview && self.preview_open.get() && width > 3 * button;
        // The lock keeps its place at the right end; a narrow pane gives its room to the others.
        let protection = active && height > 2 && width > 4 * button;
        let browser = has_actions && !preview && self.browser_available.get();
        let action_width = (i32::from(protection) + i32::from(preview || browser) + i32::from(edit)) * button;
        let inset = if action_width == 0 {
            gap
        } else {
            action_width + 2 * gap
        };
        unsafe {
            if GetPropW(window, FILE_ACTION_INSET) as usize != inset as usize {
                SetPropW(window, FILE_ACTION_INSET, inset as usize as _);
                InvalidateRect(window, null(), 0);
            }
        }
        children.position(
            window,
            bounds.left,
            bounds.top,
            width,
            height,
            height > 0,
            false,
        );
        if active {
            let right = bounds.right - gap;
            children.position(
                self.protection,
                right - button,
                bounds.top + 1,
                button,
                (height - 2).max(0),
                protection,
                true,
            );
            let right = right - i32::from(protection) * button;
            children.position(
                self.preview,
                right - button,
                bounds.top + 1,
                button,
                (height - 2).max(0),
                preview,
                true,
            );
            children.position(
                self.browser,
                right - button,
                bounds.top + 1,
                button,
                (height - 2).max(0),
                browser,
                true,
            );
            children.position(
                self.edit,
                right - 2 * button,
                bounds.top + 1,
                button,
                (height - 2).max(0),
                edit,
                true,
            );
        }
        RECT {
            top: bounds.top + height,
            ..bounds
        }
    }
}

fn set_active(window: HWND, selected: bool) {
    let was_selected = !unsafe { GetPropW(window, ACTIVE) }.is_null();
    if was_selected != selected {
        unsafe {
            if selected {
                SetPropW(window, ACTIVE, 1 as _);
            } else {
                RemovePropW(window, ACTIVE);
            }
            InvalidateRect(window, null(), 0);
        }
    }
}

fn title_menu_label(raw: &[u16]) -> Vec<u16> {
    let name = String::from_utf16_lossy(raw);
    let display = name
        .strip_suffix(')')
        .and_then(|name| name.rsplit_once("(&"))
        .filter(|(_, key)| key.chars().count() == 1)
        .map_or(name.as_str(), |(title, _)| title.trim_end());
    let mut units = display.encode_utf16().peekable();
    let mut label = Vec::with_capacity(raw.len() + 1);
    while let Some(unit) = units.next() {
        if unit != u16::from(b'&') || units.next_if_eq(&u16::from(b'&')).is_some() {
            label.push(unit);
        }
    }
    label.push(0);
    label
}

// Windows can ask for a button repaint while App is handling a resize or menu.
pub fn draw_button(item: &DRAWITEMSTRUCT) -> bool {
    if item.CtlType != ODT_BUTTON {
        return false;
    }
    let window = item.hwndItem;
    let Some(state) = button_state(window) else {
        return false;
    };
    let (kind, (palette, high_contrast)) = unsafe { ((*state).kind, (*state).paint.get()) };
    buffered(item.hDC, item.rcItem, |dc| {
        draw_button_kind(&DRAWITEMSTRUCT { hDC: dc, ..*item }, kind, palette, high_contrast);
    });
    true
}

fn draw_button_kind(item: &DRAWITEMSTRUCT, kind: ButtonKind, palette: Palette, high_contrast: bool) {
    let window = item.hwndItem;
    if matches!(kind, ButtonKind::PreviewExpand) {
        return draw_preview_expand(item, palette, high_contrast);
    }
    let file_action = matches!(kind, ButtonKind::FileAction(_));
    let menu_heading = matches!(kind, ButtonKind::MenuHeading);
    let rail = matches!(kind, ButtonKind::Rail(_));
    let caption = matches!(kind, ButtonKind::Caption(_));
    let close = matches!(kind, ButtonKind::Caption(2));
    let icon = (!menu_heading).then(|| match kind {
        ButtonKind::ToggleTabs => "lucide-panel-left",
        ButtonKind::MenuOverflow => "lucide-ellipsis",
        ButtonKind::MenuHeading => unreachable!(),
        ButtonKind::Surface("lock") | ButtonKind::Rail("lock") if unsafe { GetPropW(window, ACTIVE) }.is_null() => "lock-open",
        ButtonKind::Surface(icon) => icon,
        ButtonKind::Choice => "chevron-down",
        ButtonKind::PreviewExpand => unreachable!(),
        ButtonKind::TabClose => "lucide-x",
        ButtonKind::FileAction(index) => [
            "lucide-square-pen",
            "lucide-folder-open",
            "lucide-rotate-ccw-clock",
        ][index],
        ButtonKind::Rail(icon) => icon,
        ButtonKind::Caption(index) => [
            "minimize",
            if unsafe { IsZoomed(GetParent(window)) } != 0 {
                "restore"
            } else {
                "maximize"
            },
            "close",
        ][index],
    });
    let dpi = dpi::window_dpi(window);
    let scale = |n| dpi::scale(n, dpi);
    let bounds = item.rcItem;
    let dc = item.hDC;
    let hot = is_hot(item);
    let focused = item.itemState & windows_sys::Win32::UI::Controls::ODS_FOCUS != 0;
    let base = if matches!(kind, ButtonKind::Surface(_) | ButtonKind::Choice | ButtonKind::TabClose) {
        palette.surface
    } else if file_action {
        palette.sidebar
    } else {
        palette.frame
    };
    fill(dc, bounds, base);
    let body = inset(bounds, if file_action { 0 } else { scale(1) }, scale(1));
    let font = unsafe { SendMessageW(item.hwndItem, WM_GETFONT, 0, 0) } as HFONT;
    let sidebar = crate::ui_design::sidebar(palette);
    let selected = !unsafe { GetPropW(window, ACTIVE) }.is_null();
    if file_action && (hot || focused) {
        crate::workbench::sidebar_highlight(dc, body, sidebar.hover, focused.then_some(palette.accent), dpi);
    } else if hot || focused || selected {
        let background = if close && hot {
            rgb(0xc42b32)
        } else if selected {
            palette.secondary
        } else {
            palette.hover
        };
        rounded(
            dc,
            body,
            scale(crate::ui_design::CONTROL_RADIUS),
            background,
            if focused { palette.accent } else { background },
        );
    }
    if selected && rail {
        fill(
            dc,
            RECT {
                right: bounds.left + scale(2),
                top: bounds.top + scale(crate::ui_design::SPACE),
                bottom: bounds.bottom - scale(crate::ui_design::SPACE),
                ..bounds
            },
            palette.accent,
        );
    }
    let action_text = if high_contrast && (hot || focused) {
        unsafe { GetSysColor(COLOR_HIGHLIGHTTEXT) }
    } else if file_action {
        sidebar.text
    } else {
        palette.text
    };
    let icon_color = if file_action {
        if high_contrast { action_text } else { sidebar.icon }
    } else if close && hot {
        rgb(0xffffff)
    } else if selected {
        palette.text
    } else {
        palette.muted
    };
    let choice = matches!(kind, ButtonKind::Choice);
    let icon_bounds = if choice {
        RECT { left: body.right - scale(22), right: body.right - scale(4), ..body }
    } else if file_action {
        RECT {
            left: body.left + scale(crate::ui_design::SIDEBAR_ICON - crate::ui_design::SIDEBAR_INSET),
            right: body.left + scale(crate::ui_design::SIDEBAR_ICON - crate::ui_design::SIDEBAR_INSET + 22),
            ..body
        }
    } else {
        body
    };
    if let Some(icon) = icon {
        svg_icons::draw(
            dc,
            icon,
            icon_bounds,
            scale(if rail {
                23
            } else if caption {
                13
            } else if choice {
                12
            } else if matches!(kind, ButtonKind::ToggleTabs) {
                16
            } else {
                17
            }),
            icon_color,
        );
    }
    if file_action || menu_heading || choice {
        let mut text = [0u16; 128];
        let length = unsafe { GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32) };
        label(
            dc,
            font,
            &text[..length as usize],
            if menu_heading {
                inset(body, scale(4), 0)
            } else if choice {
                RECT { left: body.left + scale(8), right: body.right - scale(22), ..body }
            } else {
                RECT {
                    left: body.left + scale(crate::ui_design::SIDEBAR_TEXT - crate::ui_design::SIDEBAR_INSET),
                    right: body.right - scale(8),
                    ..body
                }
            },
            if menu_heading && !hot && !focused && !selected {
                palette.muted
            } else {
                action_text
            },
            if menu_heading { DT_CENTER } else { DT_LEFT },
        );
    }
    if high_contrast && focused {
        unsafe {
            DrawFocusRect(dc, &body);
        }
    }
}

fn is_hot(item: &DRAWITEMSTRUCT) -> bool {
    item.itemState
        & (windows_sys::Win32::UI::Controls::ODS_HOTLIGHT
            | windows_sys::Win32::UI::Controls::ODS_SELECTED)
        != 0
        || !unsafe { GetPropW(item.hwndItem, w!("notex.ButtonHot")) }.is_null()
}

/// The preview's divider and its button light up together.
fn preview_divider_hot(button: HWND) -> bool {
    !unsafe { GetPropW(button, DIVIDER_HOT) }.is_null()
        || !unsafe { GetPropW(button, w!("notex.ButtonHot")) }.is_null()
        || unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus() } == button
}

fn refresh_preview_divider(button: HWND) {
    let owner = unsafe { GetParent(button) };
    let mut strip = RECT::default();
    let mut client = RECT::default();
    unsafe {
        InvalidateRect(button, null(), 0);
        GetWindowRect(button, &mut strip);
        MapWindowPoints(null_mut(), owner, (&raw mut strip).cast(), 2);
        GetClientRect(owner, &mut client);
        InvalidateRect(owner, &RECT { left: strip.left, right: strip.right, ..client }, 0);
    }
}

fn preview_line(gap: RECT, hot: bool, palette: Palette, dpi: u32) -> (RECT, COLORREF) {
    let line = crate::divider::line(gap, false);
    if !hot {
        return (line, palette.border);
    }
    let side = (dpi::scale(2, dpi) | 1) / 2;
    (RECT { left: line.left - side, right: line.right + side, ..line }, palette.accent)
}

/// A bar with round ends. An odd width keeps it centered on a line of one pixel.
fn capsule(dc: HDC, center: windows_sys::Win32::Foundation::POINT, width: i32, height: i32, color: COLORREF) {
    let width = (width - 1) | 1;
    let bar = RECT {
        left: center.x - width / 2,
        right: center.x + width / 2 + 1,
        top: center.y - height / 2,
        bottom: center.y - height / 2 + height,
    };
    svg_icons::draw(dc, "disc", RECT { bottom: bar.top + width, ..bar }, width, color);
    svg_icons::draw(dc, "disc", RECT { top: bar.bottom - width, ..bar }, width, color);
    fill(dc, RECT { top: bar.top + width / 2, bottom: bar.bottom - width / 2, ..bar }, color);
}

/// A short handle on the line, which grows into a capsule while the divider is hot.
fn draw_preview_expand(item: &DRAWITEMSTRUCT, palette: Palette, high_contrast: bool) {
    let (dc, bounds, dpi) = (item.hDC, item.rcItem, dpi::window_dpi(item.hwndItem));
    let hot = preview_divider_hot(item.hwndItem);
    fill(dc, bounds, palette.surface);
    if unsafe { GetPropW(item.hwndItem, ACTIVE) }.is_null() {
        let (line, color) = preview_line(bounds, hot, palette, dpi);
        fill(dc, line, color);
    }
    let center = windows_sys::Win32::Foundation::POINT { x: crate::divider::line(bounds, false).left, y: (bounds.top + bounds.bottom) / 2 };
    if !hot {
        capsule(dc, center, dpi::scale(3, dpi) | 1, dpi::scale(28, dpi), crate::ui_design::input_border(palette));
        return;
    }
    capsule(dc, center, bounds.right - bounds.left, bounds.bottom - bounds.top, palette.accent);
    let size = dpi::scale(12, dpi) | 1;
    let icon = RECT {
        left: center.x - size / 2,
        right: center.x + size / 2 + 1,
        ..bounds
    };
    let color = if high_contrast { unsafe { GetSysColor(COLOR_HIGHLIGHTTEXT) } } else { rgb(0xffffff) };
    svg_icons::draw(dc, "lucide-chevrons-left-right", icon, size, color);
}

struct Placement {
    window: HWND,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    flags: u32,
}

/// Positions of the main window's sibling controls for one resize step.
pub(crate) struct ChildLayout {
    owner: HWND,
    positions: Vec<Placement>,
}

impl ChildLayout {
    pub fn new(owner: HWND) -> Self {
        Self {
            owner,
            positions: Vec::with_capacity(28),
        }
    }

    #[expect(clippy::too_many_arguments, reason = "Native adapter keeps pointer ownership and call arguments explicit")]
    pub fn position(
        &mut self,
        window: HWND,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        visible: bool,
        foreground: bool,
    ) {
        let shown = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32 & WS_VISIBLE != 0;
        if !shown && !visible {
            return;
        }
        let width = width.max(0);
        let height = height.max(0);
        let mut flags = SWP_NOACTIVATE | SWP_DEFERERASE;
        if !foreground || !visible {
            flags |= SWP_NOZORDER;
        }
        if !visible {
            flags |= SWP_HIDEWINDOW | SWP_NOMOVE | SWP_NOSIZE;
        } else if !shown {
            flags |= SWP_SHOWWINDOW;
        } else {
            let mut current = RECT::default();
            if unsafe { GetWindowRect(window, &mut current) } != 0 {
                unsafe { MapWindowPoints(null_mut(), self.owner, (&raw mut current).cast(), 2) };
                if current.left == x
                    && current.top == y
                    && current.right - current.left == width
                    && current.bottom - current.top == height
                {
                    return;
                }
            }
        }
        self.positions.push(Placement {
            window,
            x,
            y,
            width,
            height,
            flags,
        });
    }

    pub fn apply(self) {
        if self.positions.is_empty() {
            return;
        }
        let mut batch = unsafe { BeginDeferWindowPos(self.positions.len() as i32) };
        for p in &self.positions {
            if batch.is_null() {
                break;
            }
            batch = unsafe {
                DeferWindowPos(
                    batch, p.window, HWND_TOP, p.x, p.y, p.width, p.height, p.flags,
                )
            };
        }
        if !batch.is_null() && unsafe { EndDeferWindowPos(batch) } != 0 {
            return;
        }
        for p in self.positions {
            unsafe { SetWindowPos(p.window, HWND_TOP, p.x, p.y, p.width, p.height, p.flags) };
        }
    }
}

// Leave invalidated areas queued for painting after the parent finishes layout.
pub(crate) fn move_child(window: HWND, x: i32, y: i32, width: i32, height: i32) {
    unsafe {
        SetWindowPos(
            window,
            null_mut(),
            x,
            y,
            width.max(0),
            height.max(0),
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_DEFERERASE,
        );
    }
}

pub(crate) fn paint_resize(owner: HWND) {
    // Continuous mouse input can defer WM_PAINT. Paint the accumulated dirty
    // regions after layout, without erasing or invalidating the entire tree.
    // While a message sent by another process is handled, WM_DRAWITEM and custom draw
    // are refused, and painting now would validate those controls without drawing them.
    // Their dirty regions then wait for the message loop.
    if unsafe { InSendMessageEx(null()) } != ISMEX_NOSEND {
        return;
    }
    unsafe { RedrawWindow(owner, null(), null_mut(), RDW_UPDATENOW | RDW_ALLCHILDREN) };
}

fn button(
    owner: HWND,
    instance: HINSTANCE,
    id: u16,
    label: *const u16,
    kind: ButtonKind,
) -> io::Result<HWND> {
    let button = unsafe {
        CreateWindowExW(
            0,
            w!("BUTTON"),
            label,
            WS_CHILD | WS_TABSTOP | WS_CLIPSIBLINGS | BS_OWNERDRAW as u32,
            0,
            0,
            0,
            0,
            owner,
            usize::from(id) as HMENU,
            instance,
            null(),
        )
    };
    if button.is_null() {
        return Err(io::Error::last_os_error());
    }
    let state = Box::new(ButtonState {
        command: usize::from(id),
        kind,
        paint: Cell::new((Palette::appearance(false, false), false)),
        press: Cell::new(None),
    });
    let state = Box::into_raw(state);
    if unsafe { SetWindowSubclass(button, Some(button_proc), BUTTON_SUBCLASS, state as usize) } == 0
    {
        unsafe {
            drop(Box::from_raw(state));
            DestroyWindow(button);
        }
        return Err(io::Error::other("Could not initialize workspace button"));
    }
    Ok(button)
}

/// The button on the preview's divider moves the divider when it is dragged. Pulling it
/// further than a click may move hands the mouse to the main window, and the button then
/// sees neither a click nor the release.
fn drag_preview_expand(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    press: &Cell<Option<i32>>,
) -> Option<LRESULT> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetFocus};
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDC_SIZEWE, LoadCursorW, SM_CXDRAG, SetCursor, WM_CAPTURECHANGED, WM_SETCURSOR};
    let x = i32::from(lparam as i16);
    match message {
        WM_SETCURSOR => {
            unsafe { SetCursor(LoadCursorW(null_mut(), IDC_SIZEWE)) };
            return Some(1);
        }
        WM_LBUTTONDOWN => press.set(Some(x)),
        WM_LBUTTONUP | WM_CAPTURECHANGED => press.set(None),
        WM_MOUSEMOVE
            if wparam & 1 != 0
                && press.get().is_some_and(|start| (x - start).abs() > unsafe { GetSystemMetrics(SM_CXDRAG) })
                && unsafe { GetCapture() } == window =>
        {
            let owner = unsafe { GetParent(window) };
            let mut points = [press.take().unwrap_or(x), x].map(|x| POINT { x, y: i32::from((lparam >> 16) as i16) });
            unsafe {
                MapWindowPoints(window, owner, points.as_mut_ptr(), 2);
                ReleaseCapture();
                SetFocus(owner);
                let [start, now] = points;
                let at = (now.x & 0xffff) | (now.y << 16);
                SendMessageW(owner, PREVIEW_GRIP, start.x as usize, at as isize);
            }
            return Some(0);
        }
        _ => {}
    }
    None
}

unsafe extern "system" fn button_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    let expand = matches!(unsafe { &(*(data as *const ButtonState)).kind }, ButtonKind::PreviewExpand);
    if expand
        && let Some(result) = drag_preview_expand(window, message, wparam, lparam, unsafe { &(*(data as *const ButtonState)).press })
    {
        return result;
    }
    match message {
        WM_ERASEBKGND => return 1,
        WM_MOUSEMOVE => {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
            };
            if unsafe { GetPropW(window, w!("notex.ButtonHot")) }.is_null() {
                let mut events = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                unsafe {
                    if TrackMouseEvent(&mut events) != 0 {
                        SetPropW(window, w!("notex.ButtonHot"), 1 as _);
                        InvalidateRect(window, null(), 0);
                        if expand {
                            refresh_preview_divider(window);
                        }
                    }
                }
            }
        }
        WM_MOUSELEAVE => unsafe {
            RemovePropW(window, w!("notex.ButtonHot"));
            InvalidateRect(window, null(), 0);
            if expand {
                refresh_preview_divider(window);
            }
        },
        WM_SETFOCUS | WM_KILLFOCUS if expand => {
            let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
            refresh_preview_divider(window);
            return result;
        }
        BM_CLICK => {
            unsafe {
                let command = (*(data as *const ButtonState)).command;
                PostMessageW(GetParent(window), WM_COMMAND, command, 0);
            }
            return 0;
        }
        WM_NCDESTROY => unsafe {
            RemovePropW(window, w!("notex.ButtonHot"));
            RemovePropW(window, ACTIVE);
            RemovePropW(window, DIVIDER_HOT);
            RemoveWindowSubclass(window, Some(button_proc), subclass);
            drop(Box::from_raw(data as *mut ButtonState));
        },
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

fn surface(owner: HWND, instance: HINSTANCE, kind: usize) -> io::Result<HWND> {
    let window = unsafe {
        CreateWindowExW(
            0,
            w!("STATIC"),
            null(),
            WS_CHILD | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            owner,
            null_mut(),
            instance,
            null(),
        )
    };
    if window.is_null() {
        return Err(io::Error::last_os_error());
    }
    if unsafe { SetWindowSubclass(window, Some(surface_proc), kind, 0) } == 0 {
        unsafe {
            DestroyWindow(window);
        }
        return Err(io::Error::other("Could not create workspace header"));
    }
    if kind == COMMAND_BAND || kind == FORMAT_ROW {
        unsafe {
            SetWindowPos(
                window,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
    unsafe {
        SendMessageW(
            window,
            WM_SETFONT,
            GetStockObject(DEFAULT_GUI_FONT) as usize,
            0,
        );
    }
    Ok(window)
}

unsafe extern "system" fn surface_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    kind: usize,
    _: usize,
) -> LRESULT {
    match message {
        WM_NCHITTEST if kind == COMMAND_BAND => return HTTRANSPARENT as isize,
        WM_ERASEBKGND => return 1,
        WM_SETFONT => {
            unsafe {
                SetWindowLongPtrW(window, GWLP_USERDATA, wparam as isize);
            }
            return unsafe { DefSubclassProc(window, message, wparam, lparam) };
        }
        WM_GETFONT => return unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) },
        // The static control paints new text at once, on the system's light control
        // color, before this procedure paints the surface: switching documents made the
        // file header flash. Only keep the text and let WM_PAINT draw it.
        WM_SETTEXT => {
            let result = unsafe { DefWindowProcW(window, message, wparam, lparam) };
            unsafe { InvalidateRect(window, null(), 0) };
            return result;
        }
        // The width decides where the text is shortened, so the part that was already
        // visible changes too and Windows only repaints the part that is new.
        WM_SIZE if kind == FILE_HEADER || kind == COMPARISON_HEADER => {
            unsafe { InvalidateRect(window, null(), 0) };
        }
        WM_PAINT | WM_PRINTCLIENT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = if message == WM_PAINT {
                unsafe { BeginPaint(window, &mut paint) }
            } else {
                wparam as HDC
            };
            if !dc.is_null() && message == WM_PAINT {
                let mut bounds = RECT::default();
                unsafe { GetClientRect(window, &mut bounds) };
                buffered(dc, bounds, |dc| paint_surface(window, dc, kind));
            } else if !dc.is_null() {
                paint_surface(window, dc, kind);
            }
            if message == WM_PAINT {
                unsafe {
                    EndPaint(window, &paint);
                }
            }
            return 0;
        }
        WM_NCDESTROY => unsafe {
            for property in [COLOR, TEXT, BORDER, FILE_ACTION_INSET, FILE_PROTECTED] {
                RemovePropW(window, property);
            }
            RemoveWindowSubclass(window, Some(surface_proc), kind);
        },
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

fn paint_surface(window: HWND, dc: HDC, kind: usize) {
    let mut bounds = RECT::default();
    unsafe {
        GetClientRect(window, &mut bounds);
    }
    let color =
        |property| (unsafe { GetPropW(window, property) } as usize).saturating_sub(1) as u32;
    let dpi = dpi::window_dpi(window);
    let scale = |n| dpi::scale(n, dpi);
    fill(dc, bounds, color(COLOR));
    // The document column separates its parts by space, not by lines.
    if kind != EXPLORER_HEADER {
        fill(
            dc,
            RECT {
                top: bounds.bottom - 1,
                ..bounds
            },
            color(BORDER),
        );
    }
    let font = unsafe { SendMessageW(window, WM_GETFONT, 0, 0) } as HFONT;
    if kind == ACTIVITY_RAIL {
        fill(
            dc,
            RECT {
                left: bounds.right - 1,
                ..bounds
            },
            color(BORDER),
        );
    } else if kind == EXPLORER_HEADER {
        sidebar_label(
            dc,
            font,
            tr_w(w!("EXPLORER")).slice_to_nul(),
            RECT {
                left: scale(crate::ui_design::SIDEBAR_LABEL),
                right: bounds.right - scale(8),
                bottom: scale(EXPLORER_TITLE_HEIGHT).min(bounds.bottom),
                ..bounds
            },
            color(TEXT),
        );
    } else if kind == FILE_HEADER || kind == COMPARISON_HEADER {
        let mut text = [0u16; 512];
        let length =
            unsafe { GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32) } as usize;
        let foreground = color(TEXT);
        let action_inset = unsafe { GetPropW(window, FILE_ACTION_INSET) } as i32;
        svg_icons::draw(
            dc,
            if kind == COMPARISON_HEADER {
                "lucide-git-compare-arrows"
            } else if !unsafe { GetPropW(window, FILE_PROTECTED) }.is_null() {
                "lock"
            } else {
                "file"
            },
            RECT {
                left: scale(8),
                right: scale(28),
                ..bounds
            },
            scale(16),
            foreground,
        );
        label(
            dc,
            font,
            &text[..length],
            RECT {
                left: scale(34),
                right: bounds.right - action_inset,
                ..bounds
            },
            foreground,
            DT_LEFT,
        );
    }
}

trait WideLiteral {
    fn slice_to_nul(self) -> &'static [u16];
}

impl WideLiteral for *const u16 {
    fn slice_to_nul(self) -> &'static [u16] {
        // Only called for statically allocated, NUL-terminated w! literals and their translations.
        unsafe {
            let mut len = 0;
            while *self.add(len) != 0 {
                len += 1;
            }
            std::slice::from_raw_parts(self, len)
        }
    }
}
