use std::{
    ffi::c_void,
    io,
    ptr::{null, null_mut},
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering},
    },
};

use serde::{Deserialize, Serialize};
mod dialog_controls;
#[cfg(test)]
mod component_tests;
use windows_sys::{
    Win32::{
        Foundation::{COLORREF, ERROR_SUCCESS, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_NONE,
                DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
                DWMWCP_ROUNDSMALL, DwmSetWindowAttribute,
            },
            Gdi::*,
        },
        System::{
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            Memory::{
                MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
                PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_READONLY, PAGE_READWRITE, PAGE_WRITECOPY,
                VirtualQuery,
            },
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
            Threading::GetCurrentThreadId,
        },
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            Controls::*,
            Input::KeyboardAndMouse::IsWindowEnabled,
            Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

const MAIN_BACKGROUND: *const u16 = w!("notex.MainBackground");
/// The status bar part under the mouse, plus one; none when absent.
const STATUS_HOVER: *const u16 = w!("notex.StatusHover");
const DIALOG_SUBCLASS: usize = 0x4e_44;
const CONTENT_COLORS: *const u16 = w!("notex.Component.ContentColors");
static DIALOG_DARK: AtomicBool = AtomicBool::new(false);
static DIALOG_HIGH_CONTRAST: AtomicBool = AtomicBool::new(false);
static DIALOG_STYLE: AtomicU64 = AtomicU64::new(0);

pub fn erase_main_background(window: HWND, dc: HDC) -> bool {
    let color = unsafe { GetPropW(window, MAIN_BACKGROUND) } as usize;
    let mut bounds = RECT::default();
    if color == 0 || dc.is_null() || unsafe { GetClientRect(window, &mut bounds) } == 0 {
        return false;
    }
    crate::workbench::fill(dc, bounds, (color - 1) as COLORREF);
    true
}

pub fn remove_main_background(window: HWND) {
    unsafe { RemovePropW(window, MAIN_BACKGROUND) };
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Light,
    Dark,
    FollowWindows,
}

/// Default black tone and field order from the legacy plugin ABI.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct Colors {
    pub background: COLORREF,
    pub softer_background: COLORREF,
    pub hot_background: COLORREF,
    pub pure_background: COLORREF,
    pub error_background: COLORREF,
    pub text: COLORREF,
    pub darker_text: COLORREF,
    pub disabled_text: COLORREF,
    pub link_text: COLORREF,
    pub edge: COLORREF,
    pub hot_edge: COLORREF,
    pub disabled_edge: COLORREF,
}

const PALETTE: Colors = Colors {
    background: colorref(0x202020),
    softer_background: colorref(0x383838),
    hot_background: colorref(0x454545),
    pure_background: colorref(0x202020),
    error_background: colorref(0xb00000),
    text: colorref(0xe0e0e0),
    darker_text: colorref(0xc0c0c0),
    disabled_text: colorref(0x808080),
    link_text: colorref(0xffff00),
    edge: colorref(0x646464),
    hot_edge: colorref(0x9b9b9b),
    disabled_edge: colorref(0x484848),
};

const fn colorref(rgb: u32) -> COLORREF {
    ((rgb & 0xff) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 0xff)
}

fn preference_palette() -> Colors {
    let (tone,custom)=crate::preferences::extra::with_current(|s|(s.dark_tone,s.dark_colours));
    if tone==32 { return Colors {background:colorref(custom[0]),softer_background:colorref(custom[1]),hot_background:colorref(custom[2]),pure_background:colorref(custom[3]),error_background:colorref(custom[4]),text:colorref(custom[5]),darker_text:colorref(custom[6]),disabled_text:colorref(custom[7]),link_text:colorref(custom[8]),edge:colorref(custom[9]),hot_edge:colorref(custom[10]),disabled_edge:colorref(custom[11])}; }
    let offset=colorref(match tone {1=>0x100000,2=>0x001000,3=>0x000020,4=>0x100020,5=>0x002020,6=>0x202000,_=>0});
    if tone==0{return PALETTE;}
    Colors {background:PALETTE.background+offset,softer_background:PALETTE.softer_background+offset,hot_background:PALETTE.hot_background+offset,pure_background:PALETTE.pure_background+offset,edge:PALETTE.edge+colorref(0x1c1c1c)+offset,hot_edge:PALETTE.hot_edge+offset,disabled_edge:PALETTE.disabled_edge+offset,..PALETTE}
}

pub struct Theme {
    mode: Mode,
    system: SystemAppearance,
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct SystemAppearance {
    dark: bool,
    high_contrast: bool,
}

impl Theme {
    pub fn new(mode: Mode) -> io::Result<Self> {
        Ok(Self {
            mode,
            system: SystemAppearance::read(),
        })
    }

    pub fn dark(&self) -> bool {
        !self.system.high_contrast
            && match self.mode {
                Mode::Light => false,
                Mode::Dark => true,
                Mode::FollowWindows => self.system.dark,
            }
    }

    pub fn colors(&self) -> Colors {
        preference_palette()
    }

    pub fn high_contrast(&self) -> bool {
        self.system.high_contrast
    }

    pub fn set_mode(&mut self, mode: Mode, window: HWND) -> bool {
        let previous = (self.mode, self.system, self.dark());
        self.mode = mode;
        self.system = SystemAppearance::read();
        if (previous.0, previous.1) != (self.mode, self.system) {
            self.apply_window(window);
        }
        previous.2 != self.dark()
    }

    /// Reapply the frame and report whether the caller should refresh its controls.
    pub fn handle_system_message(&mut self, window: HWND, message: u32) -> bool {
        if !matches!(
            message,
            WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED
        ) {
            return false;
        }
        let previous = self.system;
        self.system = SystemAppearance::read();
        let refresh = previous != self.system || message != WM_SETTINGCHANGE;
        if refresh {
            self.apply_window(window);
        }
        refresh
    }

    pub fn apply_window(&self, window: HWND) -> bool {
        self.set_process_menu_mode();
        self.apply_frame(window)
    }

    fn apply_frame(&self, window: HWND) -> bool {
        const OLD_WINDOWS_10_DARK_MODE: u32 = 19;
        let dark = i32::from(self.dark());
        let immersive = set_dwm(window, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, &dark)
            || set_dwm(window, OLD_WINDOWS_10_DARK_MODE, &dark);
        // Explicit caption colors are supported on Windows 11. Use them when
        // overriding the system appearance, keeping OS colors for contrast mode.
        let (caption, text) = match (self.mode, self.system.dark, self.system.high_contrast) {
            (Mode::Dark, _, false) => (preference_palette().background, preference_palette().text),
            (Mode::Light, true, false) => unsafe {
                (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT))
            },
            _ => (DWMWA_COLOR_DEFAULT, DWMWA_COLOR_DEFAULT),
        };
        let caption_applied = set_dwm(window, DWMWA_CAPTION_COLOR as u32, &caption);
        set_dwm(window, DWMWA_TEXT_COLOR as u32, &text);
        let border = if self.dark() {
            crate::workbench::Palette::new(self).border
        } else {
            DWMWA_COLOR_DEFAULT
        };
        set_dwm(window, DWMWA_BORDER_COLOR as u32, &border);
        unsafe {
            RedrawWindow(
                window,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ERASE | RDW_FRAME,
            )
        };
        immersive || caption_applied
    }

    pub fn apply_main_window(&self, window: HWND) {
        let palette = crate::workbench::Palette::new(self);
        unsafe {
            SetPropW(window, MAIN_BACKGROUND, (palette.surface as usize + 1) as _);
        }
        self.apply_window(window);
        DIALOG_DARK.store(self.dark(), Ordering::Relaxed);
        DIALOG_HIGH_CONTRAST.store(self.high_contrast(), Ordering::Relaxed);
        let signature = [palette.frame,palette.surface,palette.control,palette.text,
            palette.muted,palette.border,palette.accent,palette.hover,palette.selection,
            u32::from(self.high_contrast())].into_iter()
            .fold(0xcbf29ce484222325u64, |hash,color| (hash ^ u64::from(color)).wrapping_mul(0x100000001b3));
        if DIALOG_STYLE.swap(signature, Ordering::Relaxed) != signature {
            unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(refresh_dialog), 0) };
        }
        if !self.high_contrast() {
            set_dwm(window, DWMWA_CAPTION_COLOR as u32, &palette.frame);
            set_dwm(window, DWMWA_TEXT_COLOR as u32, &palette.text);
        }
        unsafe {
            DrawMenuBar(window);
        }
    }

    pub fn apply_plugin_theme(&self, window: HWND, flags: u32) -> u32 {
        const SUBCLASS_CHILDREN: u32 = 2;
        const THEME_CHILDREN: u32 = 4;
        const TITLE_BAR: u32 = 8;
        const THEME_DIRECTLY: u32 = 16;
        if window.is_null()
            || unsafe { GetWindowThreadProcessId(window, null_mut()) != GetCurrentThreadId() }
        {
            return 0;
        }
        let mut applied = 0;
        if flags & (THEME_CHILDREN | SUBCLASS_CHILDREN) != 0 && self.theme_plugin_children(window) {
            applied |= THEME_CHILDREN;
        }
        let style = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32;
        if flags & TITLE_BAR != 0 && style & WS_CAPTION == WS_CAPTION && self.apply_window(window) {
            applied |= TITLE_BAR;
        }
        if flags & THEME_DIRECTLY != 0 && self.theme_explorer(window) {
            applied |= THEME_DIRECTLY;
        }
        applied
    }

    pub fn apply_status_bar(&self, window: HWND) -> bool {
        if class_name(window) != "msctls_statusbar32" {
            return false;
        }
        let applied = unsafe {
            SetWindowSubclass(
                window,
                Some(status_proc),
                STATUS_SUBCLASS,
                usize::from(self.dark()) | (usize::from(self.high_contrast()) << 1),
            ) != 0
        };
        unsafe { RedrawWindow(window, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE) };
        applied
    }

    pub fn apply_toolbar(&self, window: HWND) -> bool {
        if class_name(window) != "ToolbarWindow32" {
            return false;
        }
        let applied = self.theme_explorer(window);
        self.theme_explorer(control(window, TB_GETTOOLTIPS, 0, 0) as HWND);
        unsafe { RedrawWindow(window, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE) };
        applied
    }

    pub fn draw_toolbar(&self, draw: &mut NMTBCUSTOMDRAW) -> Option<LRESULT> {
        if self.high_contrast() {
            return None;
        }
        let palette = crate::workbench::Palette::new(self);
        let stage = draw.nmcd.dwDrawStage;
        let dc = draw.nmcd.hdc;
        let bounds = draw.nmcd.rc;
        match stage {
            CDDS_PREPAINT => {
                crate::workbench::fill(dc, bounds, palette.frame);
                Some(CDRF_NOTIFYITEMDRAW as isize)
            }
            CDDS_ITEMPREPAINT => {
                let state = draw.nmcd.uItemState;
                let disabled = state & (CDIS_DISABLED | CDIS_GRAYED) != 0;
                let foreground = if disabled {
                    palette.muted
                } else {
                    palette.text
                };
                draw.clrText = foreground;
                draw.clrTextHighlight = foreground;
                draw.clrBtnFace = palette.frame;
                draw.clrBtnHighlight = palette.secondary;
                draw.clrHighlightHotTrack = palette.hover;
                draw.nStringBkMode = TRANSPARENT as i32;
                draw.nHLStringBkMode = TRANSPARENT as i32;
                let mut flags = TBCDRF_USECDCOLORS;
                if state & (CDIS_HOT | CDIS_CHECKED | CDIS_SELECTED) != 0 {
                    let saved = unsafe { SaveDC(dc) };
                    if saved != 0 {
                        let hot = state & CDIS_HOT != 0;
                        let background = if hot {
                            palette.hover
                        } else {
                            palette.selection
                        };
                        crate::workbench::rounded(
                            dc,
                            crate::workbench::inset(bounds, 1, 2),
                            7,
                            background,
                            background,
                        );
                        unsafe {
                            RestoreDC(dc, saved);
                        }
                        draw.nmcd.uItemState &= !(CDIS_HOT | CDIS_CHECKED | CDIS_SELECTED);
                        flags |= TBCDRF_NOBACKGROUND;
                    }
                }
                Some(flags as isize)
            }
            _ => None,
        }
    }

    /// # Safety
    /// The lParam must come from synchronous User32 non-client menu painting.
    pub unsafe fn draw_menu_message(
        &self,
        window: HWND,
        message: u32,
        lparam: LPARAM,
    ) -> Option<LRESULT> {
        if self.high_contrast() || lparam == 0 {
            return None;
        }
        let palette = crate::workbench::Palette::new(self);
        let menu = unsafe { GetMenu(window) };
        if menu.is_null() {
            return None;
        }
        match message {
            WM_UAHDRAWMENU => {
                let args = unsafe { read_menu_args::<UahMenu>(lparam) }?;
                if args.menu != menu || args.dc.is_null() {
                    return None;
                }
                let mut info = MENUBARINFO {
                    cbSize: size_of::<MENUBARINFO>() as u32,
                    ..Default::default()
                };
                let mut bounds = RECT::default();
                if unsafe { GetMenuBarInfo(window, OBJID_MENU, 0, &mut info) } == 0
                    || unsafe { GetWindowRect(window, &mut bounds) } == 0
                {
                    return None;
                }
                let bar = RECT {
                    left: info.rcBar.left - bounds.left,
                    top: info.rcBar.top - bounds.top - 1,
                    right: info.rcBar.right - bounds.left,
                    bottom: info.rcBar.bottom - bounds.top,
                };
                crate::workbench::fill(args.dc, bar, palette.frame);
                Some(0)
            }
            WM_UAHDRAWMENUITEM => {
                let args = unsafe { read_menu_args::<UahDrawItem>(lparam) }?;
                if args.menu.menu != menu || args.menu.dc.is_null() || args.position < 0 {
                    return None;
                }
                let extended = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
                let rtl = extended & (WS_EX_LAYOUTRTL | WS_EX_RTLREADING) != 0;
                draw_menu_item(&args, rtl, palette).then_some(0)
            }
            _ => None,
        }
    }

    pub fn apply_control(&self, window: HWND) -> bool {
        let palette = crate::workbench::Palette::new(self);
        match class_name(window).as_str() {
            "SysListView32" => {
                self.theme_explorer(window);
                let header = control(window, LVM_GETHEADER, 0, 0) as HWND;
                if !header.is_null() { dialog_controls::install(header, "sysheader32", self); }
                let (background, text) = (palette.surface, palette.text);
                unsafe {
                    SendMessageW(window, LVM_SETBKCOLOR, 0, background as isize);
                    SendMessageW(window, LVM_SETTEXTCOLOR, 0, text as isize);
                    SendMessageW(window, LVM_SETTEXTBKCOLOR, 0, CLR_NONE as isize);
                }
            }
            "SysTreeView32" => {
                self.theme_explorer(window);
                let (background, text, line) = (palette.surface, palette.text, palette.border);
                unsafe {
                    SendMessageW(window, TVM_SETBKCOLOR, 0, background as isize);
                    SendMessageW(window, TVM_SETTEXTCOLOR, 0, text as isize);
                    SendMessageW(window, TVM_SETLINECOLOR, 0, line as isize);
                }
            }
            "SysTabControl32" | "SysHeader32" | "Button" | "Edit" | "ComboBox" | "ListBox" => {
                self.theme_explorer(window);
                dialog_controls::install(window, &class_name(window).to_ascii_lowercase(), self);
            }
            _ => return false,
        }
        unsafe { RedrawWindow(window, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE) };
        true
    }

    pub fn apply_child_controls(&self, parent: HWND) {
        unsafe extern "system" fn each(window: HWND, data: isize) -> i32 {
            let theme = unsafe { &*(data as *const Theme) };
            dialog_controls::install(window, &class_name(window).to_ascii_lowercase(), theme);
            theme.apply_control(window);
            1
        }
        unsafe { EnumChildWindows(parent, Some(each), self as *const Self as isize) };
    }

    fn theme_explorer(&self, window: HWND) -> bool {
        if window.is_null() {
            return false;
        }
        let dark = self.dark();
        if let Some(api) = ux_theme() {
            unsafe { (api.allow_window)(window, dark) };
        }
        let class = if dark {
            w!("DarkMode_Explorer")
        } else {
            null()
        };
        unsafe { SetWindowTheme(window, class, null()) >= 0 }
    }

    fn theme_plugin_children(&self, parent: HWND) -> bool {
        struct Scan<'a> {
            theme: &'a Theme,
            applied: bool,
        }
        unsafe extern "system" fn each(window: HWND, data: isize) -> i32 {
            let scan = unsafe { &mut *(data as *mut Scan<'_>) };
            let class = class_name(window).to_ascii_lowercase();
            let themed = match class.as_str() {
                "syslistview32" => {
                    scan.theme
                        .theme_explorer(control(window, LVM_GETTOOLTIPS, 0, 0) as HWND);
                    scan.theme.apply_control(window)
                }
                "systreeview32" => {
                    scan.theme
                        .theme_explorer(control(window, TVM_GETTOOLTIPS, 0, 0) as HWND);
                    scan.theme.apply_control(window)
                }
                "toolbarwindow32" => scan
                    .theme
                    .theme_explorer(control(window, TB_GETTOOLTIPS, 0, 0) as HWND),
                "button" => {
                    let style = unsafe { GetWindowLongW(window, GWL_STYLE) };
                    let push = style & BS_PUSHLIKE != 0
                        || matches!(
                            style & BS_TYPEMASK,
                            BS_PUSHBUTTON | BS_DEFPUSHBUTTON | BS_SPLITBUTTON | BS_DEFSPLITBUTTON
                        );
                    push && scan.theme.theme_explorer(window)
                }
                "edit" | "listbox" | "tooltips_class32" => scan.theme.theme_explorer(window),
                name if name.starts_with("richedit") => scan.theme.theme_explorer(window),
                _ => false,
            };
            scan.applied |= themed;
            1
        }
        let mut scan = Scan {
            theme: self,
            applied: false,
        };
        unsafe { EnumChildWindows(parent, Some(each), &raw mut scan as isize) };
        scan.applied
    }

    fn set_process_menu_mode(&self) {
        static PREFERRED: AtomicI32 = AtomicI32::new(-1);
        let Some(api) = ux_theme() else {
            return;
        };
        let preferred = if self.system.high_contrast {
            0
        } else if self.dark() {
            2
        } else {
            3
        };
        if PREFERRED.swap(preferred, Ordering::Relaxed) != preferred {
            unsafe {
                (api.set_preferred)(preferred);
                (api.flush_menus)();
            }
        }
    }
}

pub fn style_dialog(window: HWND) {
    crate::preferences::extra::native::apply_dialog_font(window, false);
    style_surface(window);
}

/// App-owned custom panel containers share the dialog skin without replacing
/// their already configured workbench/editor fonts.
pub fn style_surface(window: HWND) {
    if window.is_null() { return; }
    crate::ui_text::translate_window(window);
    if unsafe { SetWindowSubclass(window, Some(dialog_proc), DIALOG_SUBCLASS, 0) } != 0 {
        crate::svg_icons::set_dialog_brand(window, None);
        let style = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32;
        if style & WS_CAPTION == WS_BORDER {
            unsafe { SetWindowSubclass(window, Some(control_frame_proc), DIALOG_SUBCLASS, 0) };
        }
        apply_dialog(window);
    }
}

/// Gives a bordered control the skin does not take over, such as an owner-drawn list, a
/// one-pixel border in the palette's border colour. A dialog turns `WS_BORDER` into a
/// two-pixel client edge whose inner light line nothing would repaint, so it goes back
/// to a plain border first.
pub fn frame_control(window: HWND) {
    if window.is_null() {
        return;
    }
    unsafe {
        let extended = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        if extended & WS_EX_CLIENTEDGE != 0 {
            SetWindowLongW(window, GWL_EXSTYLE, (extended & !WS_EX_CLIENTEDGE) as i32);
            let style = GetWindowLongW(window, GWL_STYLE) as u32;
            SetWindowLongW(window, GWL_STYLE, (style | WS_BORDER) as i32);
            SetWindowPos(window, null_mut(), 0, 0, 0, 0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        SetWindowSubclass(window, Some(control_frame_proc), DIALOG_SUBCLASS, 0);
    }
}

/// Search results and validation fields supply semantic content colors.
/// Ordinary dialogs and system message boxes must use the shared palette.
pub fn style_content_surface(window: HWND) {
    if window.is_null() { return; }
    unsafe { SetPropW(window,CONTENT_COLORS,1usize as _); }
    style_surface(window);
}

/// Two immutable process-lifetime brushes: native menus borrow their brush and
/// may outlive the caller which created a popup. No per-hover GDI allocation.
fn menu_brush(dark: bool) -> HBRUSH {
    static BRUSHES: OnceLock<[usize; 2]> = OnceLock::new();
    let values = BRUSHES.get_or_init(|| [false,true].map(|dark| {
        let palette = crate::ui_design::palette(dark,false);
        (unsafe { CreateSolidBrush(palette.control) }) as usize
    }));
    values[usize::from(dark)] as HBRUSH
}

pub fn style_menu(menu: HMENU, theme: &Theme) {
    if menu.is_null() { return; }
    let brush = if theme.high_contrast() { null_mut() } else { menu_brush(theme.dark()) };
    let info = MENUINFO { cbSize:size_of::<MENUINFO>() as u32,
        fMask:MIM_BACKGROUND|MIM_APPLYTOSUBMENUS,hbrBack:brush,..Default::default() };
    unsafe { SetMenuInfo(menu,&info); }
}

pub fn create_popup_menu() -> HMENU {
    let menu = unsafe { CreatePopupMenu() };
    style_menu(menu,&dialog_theme());
    menu
}

// Custom popups paint a client border so the same colors work without DWM attributes.
pub fn style_popup(window: HWND, list: HWND) {
    set_dwm(window, DWMWA_BORDER_COLOR as u32, &DWMWA_COLOR_NONE);
    set_dwm(
        window,
        DWMWA_WINDOW_CORNER_PREFERENCE as u32,
        &DWMWCP_ROUNDSMALL,
    );
    dialog_theme().theme_explorer(list);
}

pub fn popup_background(dc: HDC, bounds: RECT, palette: crate::workbench::Palette) {
    crate::workbench::fill(dc, bounds, palette.control);
    frame(dc, &bounds, palette.border);
}

fn frame(dc: HDC, bounds: &RECT, color: COLORREF) {
    unsafe {
        let previous = SetDCBrushColor(dc, color);
        FrameRect(dc, bounds, GetStockObject(DC_BRUSH));
        SetDCBrushColor(dc, previous);
    }
}

fn dialog_theme() -> Theme {
    Theme {
        mode: if DIALOG_DARK.load(Ordering::Relaxed) {
            Mode::Dark
        } else {
            Mode::Light
        },
        system: SystemAppearance {
            dark: false,
            high_contrast: DIALOG_HIGH_CONTRAST.load(Ordering::Relaxed),
        },
    }
}

pub(super) fn component_palette() -> crate::workbench::Palette {
    crate::workbench::Palette::new(&dialog_theme())
}

pub(super) fn custom_components() -> bool {
    !DIALOG_HIGH_CONTRAST.load(Ordering::Relaxed)
}

unsafe extern "system" fn refresh_dialog(window: HWND, _: LPARAM) -> i32 {
    let mut data = 0;
    if unsafe { GetWindowSubclass(window, Some(dialog_proc), DIALOG_SUBCLASS, &mut data) } != 0 {
        apply_dialog(window);
    }
    1
}

fn apply_dialog(window: HWND) {
    unsafe extern "system" fn child(window: HWND, data: LPARAM) -> i32 {
        let theme = unsafe { &*(data as *const Theme) };
        let class = class_name(window).to_ascii_lowercase();
        dialog_controls::install(window, &class, theme);
        match class.as_str() {
            "syslistview32" | "systreeview32" => {
                theme.apply_control(window);
            }
            "edit" | "listbox" | "combobox" | "button" | "systabcontrol32" | "sysheader32" => {
                theme.theme_explorer(window);
            }
            _ => return 1,
        }
        let style = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32;
        if matches!(
            class.as_str(),
            "syslistview32" | "systreeview32" | "listbox"
        ) || class == "edit" && style & ES_MULTILINE as u32 != 0
        {
            let palette = crate::workbench::Palette::new(theme);
            let background = if matches!(class.as_str(), "edit" | "listbox") {
                palette.control
            } else { palette.surface };
            crate::native_scrollbars::apply(
                window,
                crate::native_scrollbars::Style::new(background, palette),
            );
        }
        if class != "edit" && style & WS_BORDER != 0 {
            unsafe { SetWindowSubclass(window, Some(control_frame_proc), DIALOG_SUBCLASS, 0) };
        }
        1
    }
    let theme = dialog_theme();
    theme.apply_frame(window);
    crate::tooltips::apply_buttons(window, crate::workbench::Palette::new(&theme));
    unsafe {
        EnumChildWindows(window, Some(child), (&raw const theme) as LPARAM);
        RedrawWindow(
            window,
            null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN,
        );
    }
}

/// Semantic content colors (search hits, validation feedback, user overrides)
/// take precedence over the shared chrome. Ask only the original app dialog
/// procedure, so falling back does not recurse through the skin subclass.
fn content_color(window: HWND, message:u32, wparam:WPARAM, lparam:LPARAM) -> Option<LRESULT> {
    if unsafe{GetPropW(window,CONTENT_COLORS)}.is_null() || class_name(window)!="#32770" { return None; }
    let raw=unsafe { GetWindowLongPtrW(window,size_of::<isize>() as i32) };
    if raw==0 { return None; }
    let proc=unsafe { std::mem::transmute::<isize,DLGPROC>(raw) }?;
    let result=unsafe { proc(window,message,wparam,lparam) };
    (result!=0).then_some(result)
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    _: usize,
) -> LRESULT {
    if matches!(message, WM_DPICHANGED | WM_DPICHANGED_AFTERPARENT) {
        let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
        let dpi = (message == WM_DPICHANGED).then_some((wparam & 0xffff) as u32);
        crate::svg_icons::set_dialog_brand(window, dpi);
        return result;
    }
    if message == WM_NCDESTROY {
        unsafe { RemovePropW(window,CONTENT_COLORS); }
        unsafe { RemoveWindowSubclass(window, Some(dialog_proc), subclass) };
    }
    if custom_components() {
        let palette = component_palette();
        let dc = wparam as HDC;
        match message {
            // A STATIC used as a panel container (Document Map, Character Panel)
            // paints its whole client with the brush its parent gives for static
            // text, which is the light system colour around the panel's title row.
            WM_PAINT if is_static_container(window) => {
                let mut paint = PAINTSTRUCT::default();
                let dc = unsafe { BeginPaint(window, &mut paint) };
                if !dc.is_null() {
                    crate::workbench::fill(dc, paint.rcPaint, palette.surface);
                }
                unsafe { EndPaint(window, &paint) };
                return 0;
            }
            WM_ERASEBKGND if !dc.is_null() => {
                let mut rect = RECT::default();
                unsafe { GetClientRect(window, &mut rect) };
                if let Some(brush)=content_color(window,WM_CTLCOLORDLG,wparam,0) {
                    unsafe { FillRect(dc,&rect,brush as HBRUSH); }
                } else { crate::workbench::fill(dc, rect, palette.surface); }
                return 1;
            }
            WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT
            | WM_CTLCOLORLISTBOX
                if !dc.is_null() =>
            {
                if let Some(color)=content_color(window,message,wparam,lparam) { return color; }
                let child = lparam as HWND;
                // A read-only edit without a frame is selectable text on the
                // dialog surface, not an input field.
                let input = matches!(message, WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX)
                    || message == WM_CTLCOLORSTATIC
                        && class_name(child).eq_ignore_ascii_case("Edit")
                        && unsafe {
                            GetWindowLongW(child, GWL_STYLE) as u32 & WS_BORDER != 0
                                || GetWindowLongW(child, GWL_EXSTYLE) as u32 & WS_EX_CLIENTEDGE != 0
                        };
                let background = if input {
                    palette.control
                } else {
                    palette.surface
                };
                let text = if child.is_null() || unsafe { IsWindowEnabled(child) } != 0 {
                    if class_name(child) == "SysLink" { palette.accent } else { palette.text }
                } else {
                    palette.muted
                };
                unsafe {
                    SetBkColor(dc, background);
                    SetTextColor(dc, text);
                    SetDCBrushColor(dc, background);
                    return GetStockObject(DC_BRUSH) as LRESULT;
                }
            }
            _ => {}
        }
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// An empty text STATIC holds other controls and draws nothing of its own.
fn is_static_container(window: HWND) -> bool {
    class_name(window).eq_ignore_ascii_case("static")
        // SS_TYPEMASK and SS_LEFT
        && unsafe { GetWindowLongW(window, GWL_STYLE) } as u32 & 0x1f == 0
        && unsafe { GetWindowTextLengthW(window) } == 0
}

unsafe extern "system" fn control_frame_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    _: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(window, Some(control_frame_proc), subclass) };
    }
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    if matches!(message, WM_NCPAINT | WM_PAINT) && custom_components() {
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(window, &mut rect) } != 0 {
            let dc = unsafe { GetWindowDC(window) };
            if !dc.is_null() {
                rect.right -= rect.left;
                rect.bottom -= rect.top;
                rect.left = 0;
                rect.top = 0;
                let brush = unsafe { CreateSolidBrush(component_palette().border) };
                if !brush.is_null() {
                    unsafe {
                        FrameRect(dc, &rect, brush);
                        DeleteObject(brush);
                    }
                }
                unsafe { ReleaseDC(window, dc) };
            }
        }
    }
    result
}

const WM_UAHDRAWMENU: u32 = 0x0091;
const WM_UAHDRAWMENUITEM: u32 = 0x0092;
const STATUS_SUBCLASS: usize = 0x4e_53;

pub fn is_menu_draw_message(message: u32) -> bool {
    matches!(message, WM_UAHDRAWMENU | WM_UAHDRAWMENUITEM)
}

// Leading fields of the User32 UAH structures used by the legacy editor.
#[repr(C)]
#[derive(Clone, Copy)]
struct UahMenu {
    menu: HMENU,
    dc: HDC,
    flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct UahDrawItem {
    draw: DRAWITEMSTRUCT,
    menu: UahMenu,
    position: i32,
}

unsafe fn read_menu_args<T: Copy>(lparam: LPARAM) -> Option<T> {
    const READABLE: u32 = PAGE_READONLY
        | PAGE_READWRITE
        | PAGE_WRITECOPY
        | PAGE_EXECUTE_READ
        | PAGE_EXECUTE_READWRITE
        | PAGE_EXECUTE_WRITECOPY;
    let pointer = lparam as *const T;
    if pointer.is_null() || !pointer.is_aligned() {
        return None;
    }
    let mut region = MEMORY_BASIC_INFORMATION::default();
    if unsafe {
        VirtualQuery(
            pointer.cast(),
            &mut region,
            size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    } == 0
        || region.State != MEM_COMMIT
        || region.Protect & PAGE_GUARD != 0
        || region.Protect & READABLE == 0
    {
        return None;
    }
    let end = (pointer as usize).checked_add(size_of::<T>())?;
    let region_end = (region.BaseAddress as usize).checked_add(region.RegionSize)?;
    (end <= region_end).then(|| unsafe { pointer.read() })
}

fn draw_menu_item(args: &UahDrawItem, rtl: bool, palette: crate::workbench::Palette) -> bool {
    let mut text = [0u16; 512];
    let length = unsafe {
        GetMenuStringW(
            args.menu.menu,
            args.position as u32,
            text.as_mut_ptr(),
            text.len() as i32,
            MF_BYPOSITION,
        )
    };
    if length == 0 {
        return false;
    }
    let state = args.draw.itemState;
    let foreground = if state & (ODS_GRAYED | ODS_DISABLED | ODS_INACTIVE) != 0 {
        palette.muted
    } else {
        palette.text
    };
    let background = if state & ODS_SELECTED != 0 {
        palette.selection
    } else if state & ODS_HOTLIGHT != 0 {
        palette.hover
    } else {
        palette.frame
    };
    let hidden_mnemonic = if state & ODS_NOACCEL != 0 {
        DT_HIDEPREFIX
    } else {
        0
    };
    let direction = if rtl { DT_RTLREADING } else { 0 };
    let mut bounds = args.draw.rcItem;
    let dc = args.menu.dc;
    let saved = unsafe { SaveDC(dc) };
    if saved == 0 {
        return false;
    }
    fill_color(dc, &bounds, background);
    unsafe {
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, foreground);
        DrawTextW(
            dc,
            text.as_ptr(),
            length,
            &mut bounds,
            DT_SINGLELINE | DT_CENTER | DT_VCENTER | hidden_mnemonic | direction,
        );
        RestoreDC(dc, saved);
    }
    true
}

fn fill_color(dc: HDC, bounds: &RECT, color: COLORREF) {
    unsafe {
        SetDCBrushColor(dc, color);
        FillRect(dc, bounds, GetStockObject(DC_BRUSH));
    }
}

unsafe extern "system" fn status_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    let palette = crate::workbench::Palette::appearance(data & 1 != 0, data & 2 != 0);
    match message {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(window, &mut paint) };
            if !dc.is_null() {
                let mut bounds = RECT::default();
                unsafe { GetClientRect(window, &mut bounds) };
                crate::workbench::buffered(dc, bounds, |dc| paint_status(window, dc, palette, data & 2 != 0));
            }
            unsafe { EndPaint(window, &paint) };
            return 0;
        }
        WM_PRINTCLIENT if wparam != 0 => {
            paint_status(window, wparam as HDC, palette, data & 2 != 0);
            return 0;
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE => {
            let part = if message == WM_MOUSEMOVE {
                let point = windows_sys::Win32::Foundation::POINT { x: i32::from(lparam as i16), y: i32::from((lparam >> 16) as i16) };
                crate::status_bar::CLICKABLE.into_iter().find(|&part| {
                    let mut bounds = RECT::default();
                    control(window, SB_GETRECT, part, &raw mut bounds as isize) != 0
                        && unsafe { PtInRect(&bounds, point) } != 0
                })
            } else {
                None
            };
            let value = part.map_or(0, |part| part + 1);
            if unsafe { GetPropW(window, STATUS_HOVER) } as usize != value {
                unsafe {
                    SetPropW(window, STATUS_HOVER, value as _);
                    InvalidateRect(window, null(), 0);
                }
            }
            if message == WM_MOUSEMOVE {
                use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                unsafe { TrackMouseEvent(&mut track) };
            }
        }
        WM_NCDESTROY => unsafe {
            RemovePropW(window, STATUS_HOVER);
            RemoveWindowSubclass(window, Some(status_proc), subclass);
        },
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

fn paint_status(window: HWND, dc: HDC, palette: crate::workbench::Palette, high_contrast: bool) {
    let mut client = RECT::default();
    let saved = unsafe { SaveDC(dc) };
    if saved == 0 {
        return;
    }
    unsafe { GetClientRect(window, &mut client) };
    fill_color(dc, &client, palette.frame);
    let mut border = client;
    border.bottom = border.top + 1;
    fill_color(dc, &border, palette.border);
    let font = control(window, WM_GETFONT, 0, 0) as HFONT;
    unsafe {
        SelectObject(
            dc,
            if font.is_null() {
                GetStockObject(DEFAULT_GUI_FONT)
            } else {
                font
            },
        );
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, palette.muted);
    }
    let parts = control(window, SB_GETPARTS, 0, 0).max(0) as usize;
    if control(window, SB_ISSIMPLE, 0, 0) != 0 {
        paint_status_part(window, dc, 255, client, None, palette, high_contrast);
    } else {
        let hover = (unsafe { GetPropW(window, STATUS_HOVER) } as usize).checked_sub(1);
        for part in 0..parts.min(255) {
            let mut bounds = RECT::default();
            if control(window, SB_GETRECT, part, &raw mut bounds as isize) == 0 {
                continue;
            }
            bounds.top = client.top + 1;
            bounds.bottom = client.bottom;
            paint_status_part(window, dc, part, bounds, hover, palette, high_contrast);
        }
    }
    unsafe { RestoreDC(dc, saved) };
}

/// The warning color of status notes: amber that keeps contrast on the status bar.
/// In high contrast, the system text color.
fn status_warning(palette: crate::workbench::Palette, high_contrast: bool) -> COLORREF {
    let frame = palette.frame;
    let luminance = ((frame & 255) * 299 + (frame >> 8 & 255) * 587 + (frame >> 16 & 255) * 114) / 1000;
    if high_contrast {
        palette.text
    } else if luminance < 128 {
        0x007bc0e5
    } else {
        0x00006aa8
    }
}

/// Paints one part: its text in the muted color and, under the mouse, a rounded hover
/// background as wide as the text. The size part draws its notes after the size, with a
/// warning sign and color for warnings.
fn paint_status_part(
    window: HWND,
    dc: HDC,
    part: usize,
    bounds: RECT,
    hover: Option<usize>,
    palette: crate::workbench::Palette,
    high_contrast: bool,
) {
    let info = control(window, SB_GETTEXTLENGTHW, part, 0) as u32;
    let format = info >> 16;
    let length = (info & 0xffff) as usize;
    if length == 0 || format & SBT_OWNERDRAW != 0 {
        return;
    }
    let mut text = vec![0u16; length + 1];
    control(window, SB_GETTEXTW, part, text.as_mut_ptr() as isize);
    let text = String::from_utf16_lossy(&text[..length]);
    let rtl = if format & SBT_RTLREADING != 0 {
        DT_RTLREADING
    } else {
        0
    };
    let dpi = crate::dpi::window_dpi(window);
    let padding = crate::dpi::scale(crate::status_bar::PADDING, dpi);
    let mut segments = text.split(crate::status_bar::NOTE);
    let main = segments.next().unwrap_or("");
    if hover == Some(part) && !main.is_empty() {
        let inset = crate::dpi::scale(3, dpi);
        let width = crate::status_bar::text_width(dc, main) + 2 * padding;
        let background = RECT {
            left: bounds.left + inset,
            top: bounds.top + inset,
            right: (bounds.left + width - inset).min(bounds.right - inset),
            bottom: bounds.bottom - inset,
        };
        crate::workbench::rounded(dc, background, crate::dpi::scale(4, dpi), palette.hover, palette.hover);
    }
    let draw = |text: &str, left: i32, color: COLORREF| -> i32 {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut area = RECT { left, right: bounds.right - padding, ..bounds };
        if area.right <= area.left || wide.is_empty() {
            return left;
        }
        unsafe {
            SetTextColor(dc, color);
            DrawTextW(
                dc,
                wide.as_ptr(),
                wide.len() as i32,
                &mut area,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX | rtl,
            );
        }
        left + crate::status_bar::text_width(dc, text)
    };
    let mut left = draw(main, bounds.left + padding, palette.muted);
    for note in segments.filter(|note| !note.is_empty()) {
        left += 2 * padding;
        let (note, color) = match note.strip_prefix(crate::status_bar::WARNING) {
            Some(warning) => {
                let color = status_warning(palette, high_contrast);
                let size = crate::dpi::scale(14, dpi);
                if left + size < bounds.right - padding {
                    let icon = RECT { left, right: left + size, ..bounds };
                    crate::svg_icons::draw(dc, "warning", icon, size, color);
                }
                left += size + crate::dpi::scale(5, dpi);
                (warning, color)
            }
            None => (note, palette.muted),
        };
        left = draw(note, left, color);
    }
}

fn class_name(window: HWND) -> String {
    let mut class = [0u16; 40];
    let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) }.max(0);
    String::from_utf16_lossy(&class[..length as usize])
}

fn control(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}

struct UxTheme {
    allow_window: unsafe extern "system" fn(HWND, bool) -> bool,
    set_preferred: unsafe extern "system" fn(i32) -> i32,
    flush_menus: unsafe extern "system" fn(),
}

fn ux_theme() -> Option<&'static UxTheme> {
    static API: OnceLock<Option<UxTheme>> = OnceLock::new();
    API.get_or_init(|| {
        type GetVersion = unsafe extern "system" fn(*mut u32, *mut u32, *mut u32);
        let ntdll = unsafe { GetModuleHandleW(w!("ntdll.dll")) };
        let raw = unsafe { GetProcAddress(ntdll, c"RtlGetNtVersionNumbers".as_ptr().cast()) }?;
        let version =
            unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, GetVersion>(raw) };
        let (mut major, mut minor, mut build) = (0, 0, 0);
        unsafe { version(&mut major, &mut minor, &mut build) };
        // UxTheme ordinal 135 had a different signature on Windows 10 1809.
        if (major, minor) != (10, 0) || build & 0x0fff_ffff < 18362 {
            return None;
        }
        let module = unsafe { GetModuleHandleW(w!("uxtheme.dll")) };
        let address =
            |ordinal| unsafe { GetProcAddress(module, std::ptr::without_provenance(ordinal)) };
        Some(UxTheme {
            allow_window: unsafe {
                std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "system" fn(HWND, bool) -> bool,
                >(address(133)?)
            },
            set_preferred: unsafe {
                std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "system" fn(i32) -> i32,
                >(address(135)?)
            },
            flush_menus: unsafe {
                std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "system" fn(),
                >(address(136)?)
            },
        })
    })
    .as_ref()
}

fn set_dwm<T>(window: HWND, attribute: u32, value: &T) -> bool {
    unsafe {
        DwmSetWindowAttribute(
            window,
            attribute,
            (value as *const T).cast::<c_void>(),
            size_of::<T>() as u32,
        ) >= 0
    }
}

impl SystemAppearance {
    fn read() -> Self {
        let mut contrast = HIGHCONTRASTW {
            cbSize: size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        let high_contrast = unsafe {
            SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                contrast.cbSize,
                (&raw mut contrast).cast(),
                0,
            ) != 0
        } && contrast.dwFlags & HCF_HIGHCONTRASTON != 0;
        Self {
            dark: windows_dark(),
            high_contrast,
        }
    }
}

fn windows_dark() -> bool {
    let mut value = 1u32;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &raw mut size,
        )
    };
    status == ERROR_SUCCESS && size == size_of::<u32>() as u32 && value == 0
}
