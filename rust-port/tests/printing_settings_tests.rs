use super::*;
use std::cell::RefCell;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, GetCurrentObject, GetObjectW, LOGFONTW, OBJ_FONT,
};

type Hook = Box<dyn FnMut(u32, usize, isize) -> isize>;
thread_local! { static HOOK: RefCell<Option<Hook>> = RefCell::new(None); }
pub(super) fn message(message: u32, w: usize, l: isize) -> Option<isize> {
    HOOK.with(|hook| hook.borrow_mut().as_mut().map(|hook| hook(message, w, l)))
}
struct HookGuard;
impl Drop for HookGuard {
    fn drop(&mut self) {
        HOOK.with(|hook| *hook.borrow_mut() = None);
    }
}
fn hook(f: impl FnMut(u32, usize, isize) -> isize + 'static) -> HookGuard {
    HOOK.with(|hook| *hook.borrow_mut() = Some(Box::new(f)));
    HookGuard
}
fn layout() -> PageLayout {
    PageLayout {
        content: RECT {
            left: 20,
            top: 30,
            right: 620,
            bottom: 830,
        },
        printable: RECT {
            left: 0,
            top: 0,
            right: 640,
            bottom: 860,
        },
    }
}

#[test]
fn preferences_margins_and_band_reservations_preserve_units() {
    let rect = preference_margins([10, 20, 30, 40]);
    assert_eq!(
        (rect.left, rect.top, rect.right, rect.bottom),
        (1000, 2000, 3000, 4000)
    );
    assert_eq!(margin_pixels(2540, 300), 300);
    assert_eq!(margin_pixels(-20, 300), 0);
    let body = reserve_bands(layout(), 20, 30).unwrap().content;
    assert_eq!((body.top, body.bottom), (60, 785));
    assert!(reserve_bands(layout(), 600, 0).is_err());
    let mut printing = Printing::default();
    let mut settings = PrintSettings { margins: [10, 20, 30, 40], ..Default::default() };
    assert_eq!(printing.margins_for(&settings).left, 1000);
    printing.margins = Some(DEFAULT_MARGINS);
    assert_eq!(printing.margins_for(&settings).left, 635);
    settings.margins[0] = 12;
    assert_eq!(printing.margins_for(&settings).left, 1200);
}

#[test]
fn all_native_variables_expand_once_unknown_tokens_survive() {
    let vars =
        PrintVariables::new(Some(Path::new(r"C:\한글\$(TIME).sample.txt")), "fallback").unwrap();
    assert_eq!(vars.expand("$(FILE_NAME)|$(NAME_PART)|$(EXT_PART)|$(CURRENT_PRINTING_PAGE)|$(UNKNOWN)|$(unfinished",27),"$(TIME).sample.txt|$(TIME).sample|.txt|27|$(UNKNOWN)|$(unfinished");
    assert_eq!(
        vars.expand("$(FULL_CURRENT_PATH)", 1),
        r"C:\한글\$(TIME).sample.txt"
    );
    assert!(!vars.short_date.is_empty() && !vars.long_date.is_empty() && !vars.time.is_empty());
    assert_eq!(
        vars.expand(
            "$(SHORT_DATE)/$(LONG_DATE)/$(TIME)/$(CURRENT_PRINTING_PAGE)",
            2
        ),
        format!("{}/{}/{}/2", vars.short_date, vars.long_date, vars.time)
    );
}

#[test]
fn pagination_never_skips_pages_before_distant_form_feed() {
    let mut offset = 0;
    let mut pages = Vec::new();
    while offset < 101 {
        let next = page_continuation(offset, 101, (offset + 10).min(100), Some(100)).unwrap();
        pages.push((offset, next));
        offset = next;
    }
    assert_eq!(pages.len(), 10);
    assert_eq!(pages[0], (0, 10));
    assert_eq!(pages[9], (90, 101));
    assert!(page_continuation(10, 100, 10, None).is_err());
    assert_eq!(page_continuation(0, 12, 100, None).unwrap(), 12);
    // Scintilla formats complete document lines. It can return beyond an FF
    // in that line; replaying the suffix would duplicate already drawn text.
    assert_eq!(page_continuation(0, 200, 130, Some(100)).unwrap(), 130);
}

#[test]
fn formatter_form_feed_cache_preserves_all_physical_pages_and_empty_breaks() {
    use std::rc::Rc;
    let searches = Rc::new(RefCell::new(Vec::new()));
    let trace = searches.clone();
    let _hook = hook(move |m, w, l| match m {
        SCI_FINDTEXTFULL => {
            let range = unsafe { &*(l as *const CharacterRange) };
            trace.borrow_mut().push(range.start);
            [0, 26, 27, 80]
                .into_iter()
                .find(|at| *at >= range.start)
                .unwrap_or(-1)
        }
        SCI_FORMATRANGEFULL if l != 0 => {
            let range = unsafe { &*(l as *const FormatRange) };
            (range.characters.start + 10).min(range.characters.end)
        }
        SCI_LINEFROMPOSITION => w as isize,
        SCI_POSITIONFROMLINE => w as isize,
        _ => 0,
    });
    let settings = PrintSettings { form_feed: true, ..Default::default() };
    let formatter = Formatter::new(std::ptr::null_mut(), &settings);
    let mut offset = 0;
    let mut pages = Vec::new();
    while offset < 81 {
        let next = formatter
            .page(std::ptr::null_mut(), layout(), offset..81, false)
            .unwrap();
        assert!(next > offset);
        pages.push((offset, next));
        offset = next;
    }
    assert_eq!(
        &pages[..5],
        &[(0, 1), (1, 11), (11, 21), (21, 27), (27, 28)]
    );
    assert_eq!(pages.last(), Some(&(78, 81)));
    assert_eq!(&*searches.borrow(), &[0, 1, 27, 28]);
}

#[test]
fn real_gdi_fonts_bands_and_drawing_restore_context() {
    let dc = unsafe { CreateCompatibleDC(std::ptr::null_mut()) };
    assert!(!dc.is_null());
    let original = unsafe { GetCurrentObject(dc, OBJ_FONT as u32) };
    let settings = PrintSettings { header: [
        "$(FILE_NAME)".into(),
        "Centre".into(),
        "$(CURRENT_PRINTING_PAGE)".into(),
    ], footer: ["Left".into(), "$(TIME)".into(), "Right".into()],
    header_size: 18, header_bold: true, header_italic: true, footer_size: 9, ..Default::default() };
    {
        let bands = PageBands::new(
            dc,
            layout(),
            &settings,
            Some(Path::new(r"C:\fixture.txt")),
            "fixture",
        )
        .unwrap();
        assert_eq!(unsafe { GetCurrentObject(dc, OBJ_FONT as u32) }, original);
        let (font, header) = bands.header.as_ref().unwrap();
        let mut actual = LOGFONTW::default();
        assert_eq!(
            unsafe {
                GetObjectW(
                    font.font,
                    size_of::<LOGFONTW>() as i32,
                    (&raw mut actual).cast(),
                )
            },
            size_of::<LOGFONTW>() as i32
        );
        assert_eq!(actual.lfWeight, 700);
        assert_eq!(actual.lfItalic, 1);
        assert!(bands.body.content.top > header.bottom);
        assert!(bands.body.content.bottom < bands.footer.as_ref().unwrap().1.top);
        bands.draw(dc, 19).unwrap();
        assert_eq!(unsafe { GetCurrentObject(dc, OBJ_FONT as u32) }, original);
    }
    assert_eq!(unsafe { GetCurrentObject(dc, OBJ_FONT as u32) }, original);
    unsafe { DeleteDC(dc) };
}

#[test]
fn metafile_records_prove_header_footer_alignment_page_and_clipping() {
    use windows_sys::Win32::Graphics::Gdi::{
        CloseEnhMetaFile, CreateEnhMetaFileW, DeleteEnhMetaFile, EMR_EXTTEXTOUTW, EMREXTTEXTOUTA,
        GetEnhMetaFileBits,
    };
    let dc = unsafe { CreateEnhMetaFileW(std::ptr::null_mut(), null(), null(), null()) };
    assert!(!dc.is_null());
    let settings = PrintSettings { header: [
        "LEFT".into(),
        "CENTRE".into(),
        "$(CURRENT_PRINTING_PAGE)".into(),
    ], footer: ["FOOTLEFT".into(), "FOOTCENTRE".into(), "FOOTRIGHT".into()], ..Default::default() };
    {
        let bands = PageBands::new(dc, layout(), &settings, None, "fixture").unwrap();
        bands.draw(dc, 42).unwrap();
    }
    let metafile = unsafe { CloseEnhMetaFile(dc) };
    assert!(!metafile.is_null());
    let length = unsafe { GetEnhMetaFileBits(metafile, 0, std::ptr::null_mut()) };
    let mut bytes = vec![0u8; length as usize];
    assert_eq!(
        unsafe { GetEnhMetaFileBits(metafile, length, bytes.as_mut_ptr()) },
        length
    );
    unsafe { DeleteEnhMetaFile(metafile) };
    let mut texts = Vec::new();
    let mut offset = 0;
    while offset + 8 <= bytes.len() {
        let kind = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        let size = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
        assert!(size >= 8 && offset + size <= bytes.len());
        if kind == EMR_EXTTEXTOUTW {
            // A/W records have the same fixed layout; their string encoding differs.
            let record = unsafe {
                bytes
                    .as_ptr()
                    .add(offset)
                    .cast::<EMREXTTEXTOUTA>()
                    .read_unaligned()
            };
            let text = record.emrtext;
            let start = offset + text.offString as usize;
            let stop = start + text.nChars as usize * 2;
            assert!(stop <= offset + size);
            let string = String::from_utf16(
                &bytes[start..stop]
                    .as_chunks::<2>().0.iter()
                    .map(|p| u16::from_le_bytes([p[0], p[1]]))
                    .collect::<Vec<_>>(),
            )
            .unwrap();
            texts.push((
                string,
                text.ptlReference.x,
                text.ptlReference.y,
                text.fOptions,
            ));
        }
        offset += size;
    }
    assert_eq!(
        texts
            .iter()
            .map(|record| record.0.as_str())
            .collect::<Vec<_>>(),
        [
            "LEFT",
            "CENTRE",
            "42",
            "FOOTLEFT",
            "FOOTCENTRE",
            "FOOTRIGHT"
        ]
    );
    for group in texts.as_chunks::<3>().0 {
        assert_eq!(group[0].1, 20);
        assert!(group[0].1 < group[1].1 && group[1].1 < group[2].1);
        assert!(
            group
                .iter()
                .all(|record| record.2 == group[0].2 && record.3 & ETO_CLIPPED != 0)
        );
    }
    assert!(texts[0].2 < texts[3].2);
}

#[test]
fn formatter_restores_editor_settings_after_format_failure() {
    use std::rc::Rc;
    let calls = Rc::new(RefCell::new(Vec::new()));
    let recorded = calls.clone();
    let _hook = hook(move |m, w, l| {
        recorded.borrow_mut().push((m, w, l));
        match m {
            SCI_GETPRINTCOLOURMODE => 4,
            SCI_GETMARGINWIDTHN => 27,
            SCI_GETLINECOUNT => 100,
            SCI_TEXTWIDTH => 30,
            SCI_GETSTATUS => 1,
            _ => 0,
        }
    });
    let settings = PrintSettings { colour_mode: 2, line_numbers: false, ..Default::default() };
    {
        let formatter = Formatter::new(std::ptr::null_mut(), &settings);
        assert!(
            formatter
                .page(std::ptr::null_mut(), layout(), 0..100, false)
                .is_err()
        );
    }
    let calls = calls.borrow();
    assert!(calls.contains(&(SCI_SETMARGINWIDTHN, 0, 0)));
    assert!(calls.contains(&(SCI_SETPRINTCOLOURMODE, 2, 0)));
    assert!(calls.ends_with(&[
        (SCI_FORMATRANGEFULL, 0, 0),
        (SCI_SETPRINTCOLOURMODE, 4, 0),
        (SCI_SETMARGINWIDTHN, 0, 27)
    ]));
}

#[test]
fn line_number_width_and_colour_mode_are_applied_then_restored() {
    let _hook = hook(|m, w, l| match m {
        SCI_GETPRINTCOLOURMODE => 3,
        SCI_GETMARGINWIDTHN => 17,
        SCI_GETLINECOUNT => 10000,
        SCI_TEXTWIDTH => {
            assert_eq!(w, STYLE_LINENUMBER);
            assert_eq!(
                unsafe { std::ffi::CStr::from_ptr(l as *const i8) }.to_bytes(),
                b"99999 "
            );
            50
        }
        SCI_SETMARGINWIDTHN => {
            assert!(l == 54 || l == 17);
            0
        }
        SCI_SETPRINTCOLOURMODE => {
            assert!(w == 4 || w == 3);
            0
        }
        _ => 0,
    });
    let settings = PrintSettings { colour_mode: 99, ..Default::default() };
    drop(Formatter::new(std::ptr::null_mut(), &settings));
}
