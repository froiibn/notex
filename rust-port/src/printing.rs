use std::cell::Cell;
use std::io;
use std::ops::{Range, RangeInclusive};
use std::path::{Path, PathBuf};
use std::ptr::null;

use windows_sys::Win32::Foundation::{
    ERROR_CANCELLED, ERROR_PRINT_CANCELLED, GlobalFree, HGLOBAL, HINSTANCE, HWND, RECT, SIZE,
    SYSTEMTIME, SetLastError,
};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, DEFAULT_CHARSET, DeleteDC, DeleteObject, ETO_CLIPPED, ExtTextOutW, GetDeviceCaps,
    GetTextExtentPoint32W, GetTextMetricsW, HDC, HFONT, HORZRES, LOGPIXELSX, LOGPIXELSY, MM_TEXT,
    PHYSICALHEIGHT, PHYSICALOFFSETX, PHYSICALOFFSETY, PHYSICALWIDTH, RestoreDC, SP_USERABORT,
    SaveDC, SelectObject, SetBkMode, SetMapMode, SetTextAlign, SetTextColor, TA_LEFT, TA_TOP,
    TEXTMETRICW, TRANSPARENT, VERTRES,
};
use windows_sys::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, PAGESETUPDLGW, PD_NOSELECTION, PD_NOWARNING, PD_PAGENUMS, PD_PRINTTOFILE,
    PD_RETURNDC, PD_RETURNDEFAULT, PD_SELECTION, PD_USEDEVMODECOPIESANDCOLLATE, PDERR_NODEFAULTPRN,
    PDERR_NODEVICES, PRINTDLGW, PSD_INHUNDREDTHSOFMILLIMETERS, PSD_MARGINS, PSD_NOWARNING,
    PageSetupDlgW, PrintDlgW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GWLP_HINSTANCE, GetWindowLongPtrW, SW_HIDE, SendMessageW, ShowWindow,
};
use windows_sys::core::{PCWSTR, w};

use crate::editor::Editor;
use crate::preferences::extra::Print as PrintSettings;
use windows_sys::Win32::Globalization::{
    DATE_LONGDATE, DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

// Native Scintilla print, selection and style messages from Scintilla.h.
const SCI_ADDSTYLEDTEXT: u32 = 2002;
const SCI_GETLENGTH: u32 = 2006;
const SCI_SETUNDOCOLLECTION: u32 = 2012;
const SCI_SETTABWIDTH: u32 = 2036;
const SCI_STYLESETFONT: u32 = 2056;
const SCI_GETTABWIDTH: u32 = 2121;
const SCI_GETSELECTIONSTART: u32 = 2143;
const SCI_GETSELECTIONEND: u32 = 2145;
const SCI_SETPRINTMAGNIFICATION: u32 = 2146;
const SCI_GETPRINTMAGNIFICATION: u32 = 2147;
const SCI_SETPRINTCOLOURMODE: u32 = 2148;
const SCI_GETPRINTCOLOURMODE: u32 = 2149;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_POSITIONFROMLINE: u32 = 2167;
const SCI_SETMARGINWIDTHN: u32 = 2242;
const SCI_GETMARGINWIDTHN: u32 = 2243;
const SCI_SETSTATUS: u32 = 2382;
const SCI_GETSTATUS: u32 = 2383;
const SCI_SETPRINTWRAPMODE: u32 = 2406;
const SCI_GETPRINTWRAPMODE: u32 = 2407;
const SCI_STYLEGETFONT: u32 = 2486;
const SCI_FORMATRANGEFULL: u32 = 2777;
const SCI_GETSTYLEDTEXTFULL: u32 = 2778;
const SCI_COLOURISE: u32 = 4003;
const SCI_GETLINECOUNT: u32 = 2154;
const SCI_TEXTWIDTH: u32 = 2276;
const SCI_FINDTEXTFULL: u32 = 2196;
const STYLE_DEFAULT: usize = 32;
const STYLE_LINENUMBER: usize = 33;
const DEFAULT_MARGINS: RECT = RECT {
    left: 635,
    top: 635,
    right: 635,
    bottom: 635,
};

#[derive(Default)]
pub struct Printing {
    device: PrinterOptions,
    margins: Option<RECT>,
    preference_margins: Option<[u16; 4]>,
    path: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PrintMode {
    Dialog,
    Selection,
    Now,
}

impl Printing {
    pub fn set_document_path(&mut self, path: Option<&Path>) {
        self.path = path.map(Path::to_owned);
    }

    fn margins_for(&mut self, settings: &PrintSettings) -> RECT {
        if self.preference_margins != Some(settings.margins) {
            self.margins = None;
            self.preference_margins = Some(settings.margins);
        }
        self.margins
            .unwrap_or_else(|| preference_margins(settings.margins))
    }

    pub fn page_setup(&mut self, owner: HWND) -> io::Result<()> {
        let settings = crate::preferences::extra::with_current(|state| state.print.clone());
        let margins = self.margins_for(&settings);
        let mut dialog = PAGESETUPDLGW {
            lStructSize: size_of::<PAGESETUPDLGW>() as u32,
            hwndOwner: owner,
            hDevMode: self.device.mode,
            hDevNames: self.device.names,
            Flags: PSD_INHUNDREDTHSOFMILLIMETERS | PSD_NOWARNING | PSD_MARGINS,
            rtMargin: margins,
            ..Default::default()
        };
        // The common dialog may reallocate either handle. Adopt the handles it
        // returns even when it closes without accepting new page margins.
        let accepted = unsafe { PageSetupDlgW(&mut dialog) } != 0;
        self.device.mode = dialog.hDevMode;
        self.device.names = dialog.hDevNames;
        if accepted {
            self.margins = Some(dialog.rtMargin);
            Ok(())
        } else {
            common_dialog_error("Page Setup")
        }
    }

    pub fn print(
        &mut self,
        owner: HWND,
        editor: HWND,
        title: &str,
        show_dialog: bool,
    ) -> io::Result<()> {
        let mode = if show_dialog {
            PrintMode::Dialog
        } else {
            PrintMode::Now
        };
        self.print_with_mode(owner, editor, title, mode)
    }

    pub fn print_selection(&mut self, owner: HWND, editor: HWND, title: &str) -> io::Result<()> {
        self.print_with_mode(owner, editor, title, PrintMode::Selection)
    }

    fn print_with_mode(
        &mut self,
        owner: HWND,
        editor: HWND,
        title: &str,
        mode: PrintMode,
    ) -> io::Result<()> {
        let selected = selected_range(editor);
        if mode == PrintMode::Selection && selected.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Select the text to print first.",
            ));
        }
        let show_dialog = mode != PrintMode::Now;
        let mut default_device = PrinterOptions::default();
        let device = if show_dialog {
            &mut self.device
        } else {
            &mut default_device
        };
        // The Windows 11 print host does not expose the legacy Selection
        // option. An explicit selection command prints only that content on
        // both versions of the dialog.
        let native_selection = mode == PrintMode::Dialog && !selected.is_empty();
        let Some(request) = device.choose(owner, show_dialog, native_selection)? else {
            return Ok(());
        };
        let length = send(editor, SCI_GETLENGTH, 0, 0).max(0);
        let selection = if (mode == PrintMode::Selection || request.selection)
            && !selected.is_empty()
            && selected != (0..length)
        {
            Some(SelectionEditor::create(owner, editor, selected)?)
        } else {
            None
        };
        let editor = selection
            .as_ref()
            .map_or(editor, |selection| selection.0.hwnd());
        let settings = crate::preferences::extra::with_current(|state| state.print.clone());
        let margins = self.margins_for(&settings);
        let layout = PageLayout::from_printer(request.dc.0, Some(margins))?;
        let output = if request.print_to_file {
            w!("FILE:")
        } else {
            null()
        };
        render_document(
            request.dc.0,
            editor,
            layout,
            request.pages,
            title,
            output,
            &settings,
            self.path.as_deref(),
        )
    }
}

#[derive(Default)]
struct PrinterOptions {
    mode: HGLOBAL,
    names: HGLOBAL,
}

impl PrinterOptions {
    fn choose(
        &mut self,
        owner: HWND,
        show_dialog: bool,
        selected: bool,
    ) -> io::Result<Option<PrintRequest>> {
        let mode = if !show_dialog {
            PD_RETURNDEFAULT | PD_NOSELECTION
        } else if selected {
            PD_SELECTION
        } else {
            PD_NOSELECTION
        };
        let mut dialog = PRINTDLGW {
            lStructSize: size_of::<PRINTDLGW>() as u32,
            hwndOwner: owner,
            hDevMode: self.mode,
            hDevNames: self.names,
            Flags: PD_RETURNDC | PD_USEDEVMODECOPIESANDCOLLATE | PD_NOWARNING | mode,
            nFromPage: 1,
            nToPage: 1,
            nMinPage: 1,
            nMaxPage: u16::MAX,
            nCopies: 1,
            ..Default::default()
        };
        let accepted = unsafe { PrintDlgW(&mut dialog) } != 0;
        self.mode = dialog.hDevMode;
        self.names = dialog.hDevNames;
        if !accepted {
            let result = common_dialog_error("Print");
            drop(PrinterDc(dialog.hDC));
            result?;
            return Ok(None);
        }
        if dialog.hDC.is_null() {
            return Err(io::Error::other(
                "The printer did not return a device context.",
            ));
        }
        let pages = if dialog.Flags & PD_PAGENUMS != 0 {
            usize::from(dialog.nFromPage)..=usize::from(dialog.nToPage)
        } else {
            1..=usize::MAX
        };
        Ok(Some(PrintRequest {
            dc: PrinterDc(dialog.hDC),
            pages,
            selection: show_dialog && dialog.Flags & PD_SELECTION != 0,
            print_to_file: dialog.Flags & PD_PRINTTOFILE != 0,
        }))
    }
}

impl Drop for PrinterOptions {
    fn drop(&mut self) {
        for handle in [self.mode, self.names] {
            if !handle.is_null() {
                unsafe { GlobalFree(handle) };
            }
        }
    }
}

struct PrintRequest {
    dc: PrinterDc,
    pages: RangeInclusive<usize>,
    selection: bool,
    print_to_file: bool,
}

struct PrinterDc(HDC);

impl Drop for PrinterDc {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { DeleteDC(self.0) };
        }
    }
}

fn common_dialog_error(operation: &str) -> io::Result<()> {
    let code = unsafe { CommDlgExtendedError() };
    match code {
        0 => Ok(()), // The user canceled the dialog.
        PDERR_NODEFAULTPRN | PDERR_NODEVICES => Err(io::Error::other("No printer is available.")),
        _ => Err(io::Error::other(format!(
            "{operation} dialog error (0x{code:X})."
        ))),
    }
}

#[derive(Clone, Copy)]
struct PageLayout {
    content: RECT,
    printable: RECT,
}

impl PageLayout {
    fn from_printer(dc: HDC, margins: Option<RECT>) -> io::Result<Self> {
        if unsafe { SetMapMode(dc, MM_TEXT) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let cap = |index| unsafe { GetDeviceCaps(dc, index as i32) };
        let width = cap(HORZRES);
        let height = cap(VERTRES);
        let dpi_x = cap(LOGPIXELSX);
        let dpi_y = cap(LOGPIXELSY);
        if width <= 0 || height <= 0 || dpi_x <= 0 || dpi_y <= 0 {
            return Err(io::Error::other(
                "The printer did not report a printable page area.",
            ));
        }
        let x = cap(PHYSICALOFFSETX).max(0);
        let y = cap(PHYSICALOFFSETY).max(0);
        let paper_width = cap(PHYSICALWIDTH).max(width.saturating_add(x));
        let paper_height = cap(PHYSICALHEIGHT).max(height.saturating_add(y));
        let margins = margins.unwrap_or(DEFAULT_MARGINS);
        let content = RECT {
            left: (margin_pixels(margins.left, dpi_x) - x).max(0),
            top: (margin_pixels(margins.top, dpi_y) - y).max(0),
            right: paper_width
                .saturating_sub(margin_pixels(margins.right, dpi_x))
                .saturating_sub(x)
                .clamp(0, width),
            bottom: paper_height
                .saturating_sub(margin_pixels(margins.bottom, dpi_y))
                .saturating_sub(y)
                .clamp(0, height),
        };
        if content.left >= content.right || content.top >= content.bottom {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "The page margins leave no room for text.",
            ));
        }
        Ok(Self {
            content,
            printable: RECT {
                right: width,
                bottom: height,
                ..Default::default()
            },
        })
    }
}

fn margin_pixels(hundredths_mm: i32, dpi: i32) -> i32 {
    ((i64::from(hundredths_mm.max(0)) * i64::from(dpi) + 1_270) / 2_540).min(i64::from(i32::MAX))
        as i32
}

fn preference_margins(mm: [u16; 4]) -> RECT {
    RECT {
        left: i32::from(mm[0]) * 100,
        top: i32::from(mm[1]) * 100,
        right: i32::from(mm[2]) * 100,
        bottom: i32::from(mm[3]) * 100,
    }
}

fn page_continuation(
    start: isize,
    end: isize,
    formatted: isize,
    form_feed: Option<isize>,
) -> io::Result<isize> {
    if formatted <= start {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "The printable area is too small to fit a line.",
        ));
    }
    // Only consume the explicit break after its preceding text actually fits.
    // A distant FF must never skip intervening physical pages of text.
    Ok(match form_feed {
        Some(at) if formatted == at => at + 1,
        _ => formatted.min(end),
    })
}

struct PrintVariables {
    full_path: String,
    file_name: String,
    name: String,
    extension: String,
    short_date: String,
    long_date: String,
    time: String,
}
impl PrintVariables {
    fn new(path: Option<&Path>, title: &str) -> io::Result<Self> {
        let path = path.unwrap_or_else(|| Path::new(title));
        let file_name = path.file_name().map_or_else(
            || title.to_owned(),
            |value| value.to_string_lossy().into_owned(),
        );
        // The original PathFindExtension/PathRemoveExtension variables retain
        // the leading dot, including dotfiles and a trailing empty extension.
        let (name, extension) = file_name.rfind('.').map_or_else(
            || (file_name.clone(), String::new()),
            |at| (file_name[..at].to_owned(), file_name[at..].to_owned()),
        );
        let mut time = SYSTEMTIME::default();
        unsafe { GetLocalTime(&mut time) };
        let date = |flags| {
            let mut buffer = [0u16; 512];
            let length = unsafe {
                GetDateFormatEx(
                    null(),
                    flags,
                    &time,
                    null(),
                    buffer.as_mut_ptr(),
                    buffer.len() as i32,
                    null(),
                )
            };
            if length <= 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(String::from_utf16_lossy(&buffer[..length as usize - 1]))
        };
        let mut buffer = [0u16; 512];
        let length = unsafe {
            GetTimeFormatEx(
                null(),
                TIME_NOSECONDS,
                &time,
                null(),
                buffer.as_mut_ptr(),
                buffer.len() as i32,
            )
        };
        if length <= 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            full_path: path.to_string_lossy().into_owned(),
            file_name,
            name,
            extension,
            short_date: date(DATE_SHORTDATE)?,
            long_date: date(DATE_LONGDATE)?,
            time: String::from_utf16_lossy(&buffer[..length as usize - 1]),
        })
    }
    fn expand(&self, text: &str, page: usize) -> String {
        let mut remaining = text;
        let mut output = String::new();
        while let Some(start) = remaining.find("$(") {
            output.push_str(&remaining[..start]);
            let Some(end) = remaining[start + 2..].find(')') else {
                output.push_str(&remaining[start..]);
                return output;
            };
            let stop = start + 2 + end;
            let key = &remaining[start + 2..stop];
            let page = page.to_string();
            let value = match key {
                "FULL_CURRENT_PATH" => &self.full_path,
                "FILE_NAME" => &self.file_name,
                "NAME_PART" => &self.name,
                "EXT_PART" => &self.extension,
                "CURRENT_PRINTING_PAGE" => &page,
                "SHORT_DATE" => &self.short_date,
                "LONG_DATE" => &self.long_date,
                "TIME" => &self.time,
                _ => &remaining[start..=stop],
            };
            output.push_str(value);
            remaining = &remaining[stop + 1..];
        }
        output.push_str(remaining);
        output
    }
}

struct SavedDc {
    dc: HDC,
    saved: i32,
}
impl SavedDc {
    fn new(dc: HDC) -> io::Result<Self> {
        let saved = unsafe { SaveDC(dc) };
        if saved == 0 {
            return Err(io::Error::other("Could not preserve the printer context."));
        }
        Ok(Self { dc, saved })
    }
}
impl Drop for SavedDc {
    fn drop(&mut self) {
        unsafe {
            RestoreDC(self.dc, self.saved);
        }
    }
}
struct BandFont {
    font: HFONT,
    height: i32,
}
impl BandFont {
    fn new(dc: HDC, face: &str, points: u8, bold: bool, italic: bool) -> io::Result<Self> {
        let dpi = unsafe { GetDeviceCaps(dc, LOGPIXELSY as i32) }.max(1);
        let points = if points == 0 { 9 } else { i32::from(points) };
        let height = ((i64::from(points) * i64::from(dpi) + 36) / 72).max(1) as i32;
        let face: Vec<u16> = (if face.is_empty() { "Arial" } else { face })
            .encode_utf16()
            .chain([0])
            .collect();
        let font = unsafe {
            CreateFontW(
                -height,
                0,
                0,
                0,
                if bold { 700 } else { 400 },
                u32::from(italic),
                0,
                0,
                u32::from(DEFAULT_CHARSET),
                0,
                0,
                0,
                0,
                face.as_ptr(),
            )
        };
        if font.is_null() {
            return Err(io::Error::other("Could not create the header/footer font."));
        }
        let mut result = Self { font, height };
        let _state = SavedDc::new(dc)?;
        if unsafe { SelectObject(dc, font) }.is_null() {
            return Err(io::Error::other("Could not select the header/footer font."));
        }
        let mut metrics = TEXTMETRICW::default();
        if unsafe { GetTextMetricsW(dc, &mut metrics) } == 0 {
            return Err(io::Error::other(
                "Could not measure the header/footer font.",
            ));
        }
        result.height = (metrics.tmHeight + metrics.tmExternalLeading).max(1);
        Ok(result)
    }
}
impl Drop for BandFont {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.font);
        }
    }
}

struct PageBands<'a> {
    body: PageLayout,
    header: Option<(BandFont, RECT)>,
    footer: Option<(BandFont, RECT)>,
    settings: &'a PrintSettings,
    variables: PrintVariables,
}
fn reserve_bands(mut layout: PageLayout, header: i32, footer: i32) -> io::Result<PageLayout> {
    layout.content.top = layout
        .content
        .top
        .saturating_add(header.saturating_add(header / 2));
    layout.content.bottom = layout
        .content
        .bottom
        .saturating_sub(footer.saturating_add(footer / 2));
    if layout.content.top >= layout.content.bottom {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Headers, footers and margins leave no printable text area.",
        ));
    }
    Ok(layout)
}
impl<'a> PageBands<'a> {
    fn new(
        dc: HDC,
        layout: PageLayout,
        settings: &'a PrintSettings,
        path: Option<&Path>,
        title: &str,
    ) -> io::Result<Self> {
        let header = settings
            .header
            .iter()
            .any(|part| !part.is_empty())
            .then(|| {
                BandFont::new(
                    dc,
                    &settings.header_font,
                    settings.header_size,
                    settings.header_bold,
                    settings.header_italic,
                )
            })
            .transpose()?;
        let footer = settings
            .footer
            .iter()
            .any(|part| !part.is_empty())
            .then(|| {
                BandFont::new(
                    dc,
                    &settings.footer_font,
                    settings.footer_size,
                    settings.footer_bold,
                    settings.footer_italic,
                )
            })
            .transpose()?;
        let header_height = header.as_ref().map_or(0, |font| font.height);
        let footer_height = footer.as_ref().map_or(0, |font| font.height);
        let body = reserve_bands(layout, header_height, footer_height)?;
        Ok(Self {
            body,
            header: header.map(|font| {
                let rect = RECT {
                    bottom: layout.content.top + font.height,
                    ..layout.content
                };
                (font, rect)
            }),
            footer: footer.map(|font| {
                let rect = RECT {
                    top: layout.content.bottom - font.height,
                    ..layout.content
                };
                (font, rect)
            }),
            settings,
            variables: PrintVariables::new(path, title)?,
        })
    }
    fn draw(&self, dc: HDC, page: usize) -> io::Result<()> {
        for (band, parts) in [
            (&self.header, &self.settings.header),
            (&self.footer, &self.settings.footer),
        ] {
            let Some((font, rectangle)) = band else {
                continue;
            };
            let _state = SavedDc::new(dc)?;
            if unsafe { SelectObject(dc, font.font) }.is_null() {
                return Err(io::Error::other("Could not select print font."));
            }
            unsafe {
                SetTextColor(dc, 0);
                SetBkMode(dc, TRANSPARENT as i32);
                SetTextAlign(dc, TA_LEFT | TA_TOP);
            }
            for (alignment, text) in parts.iter().enumerate() {
                let text = self.variables.expand(text, page);
                if text.is_empty() {
                    continue;
                }
                let text: Vec<u16> = text.encode_utf16().collect();
                let count = i32::try_from(text.len()).map_err(io::Error::other)?;
                let mut size = SIZE::default();
                if unsafe { GetTextExtentPoint32W(dc, text.as_ptr(), count, &mut size) } == 0 {
                    return Err(io::Error::other("Could not measure print text."));
                }
                let width = rectangle.right - rectangle.left;
                let shift = match alignment {
                    0 => 0,
                    1 => (width - size.cx) / 2,
                    _ => width - size.cx,
                };
                if unsafe {
                    ExtTextOutW(
                        dc,
                        rectangle.left + shift,
                        rectangle.top,
                        ETO_CLIPPED,
                        rectangle,
                        text.as_ptr(),
                        text.len() as u32,
                        null(),
                    )
                } == 0
                {
                    return Err(io::Error::other("Could not draw header/footer text."));
                }
            }
        }
        Ok(())
    }
}

#[repr(C)]
struct CharacterRange {
    start: isize,
    end: isize,
}

#[repr(C)]
struct FormatRange {
    dc: HDC,
    target: HDC,
    content: RECT,
    page: RECT,
    characters: CharacterRange,
}

struct Formatter {
    editor: HWND,
    old_colour: usize,
    old_margin: isize,
    form_feed: bool,
    next_form_feed: Cell<isize>,
}

impl Formatter {
    fn new(editor: HWND, settings: &PrintSettings) -> Self {
        let old_colour = send(editor, SCI_GETPRINTCOLOURMODE, 0, 0) as usize;
        let old_margin = send(editor, SCI_GETMARGINWIDTHN, 0, 0);
        let margin = if settings.line_numbers {
            let digits = send(editor, SCI_GETLINECOUNT, 0, 0)
                .max(1)
                .to_string()
                .len();
            let sample = std::ffi::CString::new(format!("{} ", "9".repeat(digits))).unwrap();
            old_margin.max(
                send(
                    editor,
                    SCI_TEXTWIDTH,
                    STYLE_LINENUMBER,
                    sample.as_ptr() as isize,
                ) + 4,
            )
        } else {
            0
        };
        send(editor, SCI_SETMARGINWIDTHN, 0, margin);
        send(
            editor,
            SCI_SETPRINTCOLOURMODE,
            usize::from(settings.colour_mode.min(4)),
            0,
        );
        Self {
            editor,
            old_colour,
            old_margin,
            form_feed: settings.form_feed,
            next_form_feed: Cell::new(-2),
        }
    }

    fn form_feed(&self, start: isize, end: isize) -> Option<isize> {
        if !self.form_feed {
            return None;
        }
        let cached = self.next_form_feed.get();
        if cached >= start {
            return Some(cached);
        }
        if cached == -1 {
            return None;
        }
        #[repr(C)]
        struct FindText {
            range: CharacterRange,
            text: *const u8,
            found: CharacterRange,
        }
        let mut find = FindText {
            range: CharacterRange { start, end },
            text: c"\x0c".as_ptr().cast(),
            found: CharacterRange { start: 0, end: 0 },
        };
        let found = send(self.editor, SCI_FINDTEXTFULL, 0, (&raw mut find) as isize);
        self.next_form_feed.set(found);
        (found >= start && found < end).then_some(found)
    }

    fn page(
        &self,
        dc: HDC,
        layout: PageLayout,
        range: Range<isize>,
        draw: bool,
    ) -> io::Result<isize> {
        let form_feed = self.form_feed(range.start, range.end);
        if form_feed == Some(range.start) {
            return Ok(range.start + 1);
        }
        let limit = form_feed.unwrap_or(range.end);
        let raw = self.format(dc, layout, range.start..limit, draw)?;
        let next = self.continuation_end(dc, layout, range.start, raw)?;
        page_continuation(range.start, range.end, next, form_feed)
    }

    fn format(
        &self,
        dc: HDC,
        layout: PageLayout,
        range: Range<isize>,
        draw: bool,
    ) -> io::Result<isize> {
        let mut format = FormatRange {
            dc,
            target: dc,
            content: layout.content,
            page: layout.printable,
            characters: CharacterRange {
                start: range.start,
                end: range.end,
            },
        };
        send(self.editor, SCI_SETSTATUS, 0, 0);
        let next = send(
            self.editor,
            SCI_FORMATRANGEFULL,
            usize::from(draw),
            (&raw mut format) as isize,
        );
        if send(self.editor, SCI_GETSTATUS, 0, 0) != 0 {
            return Err(io::Error::other(
                "The editor could not format the print page.",
            ));
        }
        Ok(next)
    }

    fn continuation_end(
        &self,
        dc: HDC,
        layout: PageLayout,
        start: isize,
        raw: isize,
    ) -> io::Result<isize> {
        let line = send(self.editor, SCI_LINEFROMPOSITION, start as usize, 0).max(0) as usize;
        let line_start = send(self.editor, SCI_POSITIONFROMLINE, line, 0).max(0);
        if start == line_start || raw <= start {
            return Ok(raw);
        }
        let next_line = send(self.editor, SCI_POSITIONFROMLINE, line + 1, 0);
        let line_end = if next_line < 0 {
            send(self.editor, SCI_GETLENGTH, 0, 0)
        } else {
            next_line
        };
        // The vendored formatter counts the skipped prefix of a continued
        // wrapped line again if the rest of that line does not fit on the page.
        // Once the line finishes, the formatter resets to the next line start.
        let prefix = start - line_start;
        if raw < line_end {
            return Ok(raw - prefix);
        }
        let only_this_line = self.format(dc, layout, start..start, false)?;
        if only_this_line != line_end {
            return Ok(only_this_line - prefix);
        }
        if raw > line_end {
            return Ok(raw);
        }

        // The over-count can coincidentally equal the next line start. In that
        // case measure from the actual line start to tell whether it finished.
        self.measure_continued_line(dc, layout, line_start, start)
    }

    fn measure_continued_line(
        &self,
        dc: HDC,
        layout: PageLayout,
        line_start: isize,
        start: isize,
    ) -> io::Result<isize> {
        let page_height = layout.content.bottom - layout.content.top;
        let max_height = i32::MAX - layout.content.top;
        let measure = |height| {
            let mut expanded = layout;
            expanded.content.bottom = layout.content.top + height;
            self.format(dc, expanded, line_start..start, false)
        };
        let too_long = || io::Error::other("A wrapped line is too long to paginate.");
        let mut high = page_height;
        while measure(high)? < start {
            let next = high.saturating_mul(2).min(max_height);
            if next == high {
                return Err(too_long());
            }
            high = next;
        }
        let mut low = 1;
        while low < high {
            let middle = low + (high - low) / 2;
            if measure(middle)? < start {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        let total = low
            .checked_add(page_height)
            .filter(|&height| height <= max_height)
            .ok_or_else(too_long)?;
        measure(total)
    }
}

impl Drop for Formatter {
    fn drop(&mut self) {
        send(self.editor, SCI_FORMATRANGEFULL, 0, 0);
        send(self.editor, SCI_SETPRINTCOLOURMODE, self.old_colour, 0);
        send(self.editor, SCI_SETMARGINWIDTHN, 0, self.old_margin);
    }
}

#[expect(clippy::too_many_arguments, reason = "Win32 print job keeps device, document, range and output ownership explicit")]
fn render_document(
    dc: HDC,
    editor: HWND,
    layout: PageLayout,
    pages: RangeInclusive<usize>,
    title: &str,
    output: PCWSTR,
    settings: &PrintSettings,
    path: Option<&Path>,
) -> io::Result<()> {
    if pages.is_empty() || *pages.start() == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid print page range.",
        ));
    }
    let end = send(editor, SCI_GETLENGTH, 0, 0).max(0);
    if end == 0 {
        return Ok(());
    }
    let bands = PageBands::new(dc, layout, settings, path, title)?;
    let layout = bands.body;
    let formatter = Formatter::new(editor, settings);
    let mut offset = 0;
    for _ in 1..*pages.start() {
        offset = formatter.page(dc, layout, offset..end, false)?;
        if offset >= end {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "The selected page range is past the end of the document.",
            ));
        }
    }
    // Measure the first selected page before starting a job, so an invalid page
    // size or margins cannot produce an empty spool job.
    formatter.page(dc, layout, offset..end, false)?;
    let Some(job) = PrintJob::start(dc, title, output)? else {
        return Ok(());
    };
    for page in pages {
        check_print_result(unsafe { StartPage(dc) }, "start the print page")?;
        bands.draw(dc, page)?;
        offset = formatter.page(dc, layout, offset..end, true)?;
        check_print_result(unsafe { EndPage(dc) }, "finish the print page")?;
        if offset >= end {
            break;
        }
    }
    job.finish()
}

struct PrintJob {
    dc: HDC,
    active: bool,
}

impl PrintJob {
    fn start(dc: HDC, title: &str, output: PCWSTR) -> io::Result<Option<Self>> {
        let title: Vec<_> = title.encode_utf16().chain([0]).collect();
        let info = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: title.as_ptr(),
            lpszOutput: output,
            ..Default::default()
        };
        let result = unsafe {
            SetLastError(0);
            StartDocW(dc, &info)
        };
        if result <= 0 {
            let error = io::Error::last_os_error()
                .raw_os_error()
                .unwrap_or_default() as u32;
            if result == SP_USERABORT || matches!(error, ERROR_CANCELLED | ERROR_PRINT_CANCELLED) {
                return Ok(None);
            }
        }
        check_print_result(result, "start the print job")?;
        Ok(Some(Self { dc, active: true }))
    }

    fn finish(mut self) -> io::Result<()> {
        check_print_result(unsafe { EndDoc(self.dc) }, "finish the print job")?;
        self.active = false;
        Ok(())
    }
}

impl Drop for PrintJob {
    fn drop(&mut self) {
        if self.active {
            unsafe { AbortDoc(self.dc) };
        }
    }
}

fn check_print_result(result: i32, operation: &str) -> io::Result<()> {
    if result > 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "Could not {operation} (printer status {result})."
        )))
    }
}

struct SelectionEditor(Editor);

impl SelectionEditor {
    fn create(owner: HWND, source: HWND, selected: Range<isize>) -> io::Result<Self> {
        let instance = unsafe { GetWindowLongPtrW(owner, GWLP_HINSTANCE) } as HINSTANCE;
        let temporary = Self(Editor::create(owner, instance)?);
        let target = temporary.0.hwnd();
        unsafe { ShowWindow(target, SW_HIDE) };
        copy_selection(source, target, selected)?;
        Ok(temporary)
    }
}

impl Drop for SelectionEditor {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.0.hwnd()) };
    }
}

#[repr(C)]
struct StyledTextRange {
    characters: CharacterRange,
    output: *mut u8,
}

fn copy_selection(source: HWND, target: HWND, selected: Range<isize>) -> io::Result<()> {
    let length = usize::try_from(selected.end - selected.start).map_err(io::Error::other)?;
    let size = length
        .checked_mul(2)
        .and_then(|size| size.checked_add(2))
        .filter(|&size| size <= isize::MAX as usize)
        .ok_or_else(|| io::Error::other("The selection is too large to print."))?;
    let mut cells = Vec::new();
    cells.try_reserve_exact(size).map_err(io::Error::other)?;
    cells.resize(size, 0u8);
    let mut buffer = StyledTextRange {
        characters: CharacterRange {
            start: selected.start,
            end: selected.end,
        },
        output: cells.as_mut_ptr(),
    };
    send(source, SCI_COLOURISE, 0, selected.end);
    let copied = send(source, SCI_GETSTYLEDTEXTFULL, 0, (&raw mut buffer) as isize);
    if copied != (size - 2) as isize {
        return Err(io::Error::other(
            "Could not copy the selected text for printing.",
        ));
    }
    let mut used_styles = [false; 256];
    used_styles[STYLE_DEFAULT] = true;
    used_styles[STYLE_LINENUMBER] = true;
    for style in cells[1..size - 1].iter().step_by(2) {
        used_styles[usize::from(*style)] = true;
    }
    for (style, _) in used_styles
        .into_iter()
        .enumerate()
        .filter(|&(_, used)| used)
    {
        copy_style(source, target, style);
    }
    for (get, set) in [
        (SCI_GETTABWIDTH, SCI_SETTABWIDTH),
        (SCI_GETPRINTMAGNIFICATION, SCI_SETPRINTMAGNIFICATION),
        (SCI_GETPRINTWRAPMODE, SCI_SETPRINTWRAPMODE),
    ] {
        send(target, set, send(source, get, 0, 0) as usize, 0);
    }
    send(
        target,
        SCI_SETMARGINWIDTHN,
        0,
        send(source, SCI_GETMARGINWIDTHN, 0, 0),
    );
    send(target, SCI_SETUNDOCOLLECTION, 0, 0);
    send(
        target,
        SCI_ADDSTYLEDTEXT,
        copied as usize,
        cells.as_ptr() as isize,
    );
    if send(target, SCI_GETLENGTH, 0, 0) != length as isize {
        return Err(io::Error::other(
            "Could not prepare the selected text for printing.",
        ));
    }
    Ok(())
}

fn copy_style(source: HWND, target: HWND, style: usize) {
    let font_len = send(source, SCI_STYLEGETFONT, style, 0).max(0) as usize;
    let mut font = vec![0u8; font_len + 1];
    send(source, SCI_STYLEGETFONT, style, font.as_mut_ptr() as isize);
    send(target, SCI_STYLESETFONT, style, font.as_ptr() as isize);
    // Foreground, background, italic, EOL fill, underline, case, visibility,
    // fractional size, font weight and character set, in getter/setter order.
    for (get, set) in [
        (2481, 2051),
        (2482, 2052),
        (2484, 2054),
        (2487, 2057),
        (2488, 2059),
        (2489, 2060),
        (2491, 2074),
        (2062, 2061),
        (2064, 2063),
        (2490, 2066),
    ] {
        send(target, set, style, send(source, get, style, 0));
    }
}

fn selected_range(editor: HWND) -> Range<isize> {
    send(editor, SCI_GETSELECTIONSTART, 0, 0).max(0)..send(editor, SCI_GETSELECTIONEND, 0, 0).max(0)
}

fn send(editor: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    #[cfg(test)]
    if let Some(result) = tests::message(message, wparam, lparam) {
        return result;
    }
    // The editor is on this GUI thread and consumes pointer arguments synchronously.
    unsafe { SendMessageW(editor, message, wparam, lparam) }
}

#[cfg(test)]
#[path = "../tests/printing_settings_tests.rs"]
mod tests;
