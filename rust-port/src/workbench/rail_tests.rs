use super::*;
use windows_sys::Win32::{
    System::LibraryLoader::GetModuleHandleW,
    UI::Controls::{
        ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, ODA_DRAWENTIRE,
        ODS_FOCUS, ODS_HOTLIGHT, ODS_SELECTED,
    },
};

// Render the real rail surface and owner-drawn sibling buttons at their native
// window rectangles, including the area that those backgrounds can overwrite.
fn render(header: &Header, owner: HWND, dc: HDC, palette: Palette, state: u32) {
    fill(
        dc,
        RECT {
            right: 240,
            bottom: 640,
            ..Default::default()
        },
        palette.surface,
    );
    paint_surface(header.rail, dc, ACTIVITY_RAIL);
    for window in header
        .rail_buttons
        .iter()
        .map(|item| item.window)
        .chain([header.rail_overflow, header.manage])
    {
        if unsafe { GetWindowLongW(window, GWL_STYLE) } as u32 & WS_VISIBLE == 0 {
            continue;
        }
        let mut rect = RECT::default();
        let mut client = RECT::default();
        unsafe {
            GetWindowRect(window, &mut rect);
            MapWindowPoints(null_mut(), owner, (&raw mut rect).cast(), 2);
            GetClientRect(window, &mut client);
            let saved = SaveDC(dc);
            assert_ne!(saved, 0);
            IntersectClipRect(dc, rect.left, rect.top, rect.right, rect.bottom);
            SetViewportOrgEx(dc, rect.left, rect.top, null_mut());
            let draw = DRAWITEMSTRUCT {
                CtlType: ODT_BUTTON,
                itemAction: ODA_DRAWENTIRE,
                itemState: state,
                hwndItem: window,
                hDC: dc,
                rcItem: client,
                ..Default::default()
            };
            assert!(draw_button(&draw));
            RestoreDC(dc, saved);
        }
    }
    unsafe {
        GdiFlush();
    }
}

fn capture(name: &str, bits: *const u8) {
    let Some(directory) = std::env::var_os("NOTEX_RAIL_CAPTURE_DIR") else {
        return;
    };
    let mut bmp = Vec::new();
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&(54u32 + 240 * 640 * 4).to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&54u32.to_le_bytes());
    bmp.extend_from_slice(&40u32.to_le_bytes());
    bmp.extend_from_slice(&240i32.to_le_bytes());
    bmp.extend_from_slice(&(-640i32).to_le_bytes());
    bmp.extend_from_slice(&1u16.to_le_bytes());
    bmp.extend_from_slice(&32u16.to_le_bytes());
    bmp.extend_from_slice(&[0; 24]);
    bmp.extend_from_slice(unsafe { std::slice::from_raw_parts(bits, 240 * 640 * 4) });
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(std::path::PathBuf::from(directory).join(name), bmp).unwrap();
}

#[test]
fn rail_separator_survives_button_states_overflow_resize_and_hide() {
    unsafe {
        let init = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES,
        };
        InitCommonControlsEx(&init);
        let instance = GetModuleHandleW(null());
        let owner = CreateWindowExW(
            0,
            w!("STATIC"),
            w!("Rail regression"),
            WS_POPUP,
            0,
            0,
            240,
            640,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!owner.is_null());
        let header = Header::new(
            owner,
            instance,
            [310, 407, 409, 411, 408],
            [100, 101],
        )
        .unwrap();
        // Only the icons the user chose, in the rail and in the menu of those without room.
        let commands = |icons, height| {
            header.set_rail_icons(icons);
            let mut layout = ChildLayout::new(owner);
            header.layout_rail(&mut layout, RECT { right: 240, bottom: height, ..Default::default() }, 96, true);
            layout.apply();
            let shown: Vec<_> = header
                .rail_buttons
                .iter()
                .filter(|item| GetWindowLongW(item.window, GWL_STYLE) as u32 & WS_VISIBLE != 0)
                .map(|item| item.command)
                .collect();
            (shown, header.hidden_rail_actions().map(|(command, _)| command).collect::<Vec<_>>())
        };
        let (shown, hidden) = commands(RailIcons::default(), 600);
        assert!(shown.len() == 7 && !shown.contains(&RAIL_PROTECTION) && hidden.is_empty());
        let all = RailIcons::from_flags([true; 9]);
        assert_eq!(RailIcons::from_flags(all.flags()).flags(), [true; 9]);
        let (shown, hidden) = commands(all, 600);
        assert!(shown.len() == 8 && shown.contains(&RAIL_PROTECTION) && hidden.is_empty());
        let (shown, hidden) = commands(all, 180);
        assert!(shown.len() + hidden.len() == 8 && !hidden.is_empty());
        let (shown, hidden) = commands(RailIcons { search: false, ..RailIcons::default() }, 180);
        assert!(!shown.contains(&310) && !hidden.contains(&310) && !hidden.contains(&RAIL_PROTECTION));
        assert_eq!(commands(RailIcons::from_flags([false; 9]), 600), (vec![], vec![]));
        assert_ne!(GetWindowLongW(header.manage, GWL_STYLE) as u32 & WS_VISIBLE, 0);
        header.set_rail_icons(all);
        let dc = CreateCompatibleDC(null_mut());
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 240,
                biHeight: -640,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        assert!(!dc.is_null() && !bitmap.is_null() && !bits.is_null());
        let previous = SelectObject(dc, bitmap);
        for (name, mode) in [
            ("light", crate::dark_mode::Mode::Light),
            ("dark", crate::dark_mode::Mode::Dark),
        ] {
            let theme = Theme::new(mode).unwrap();
            header.appearance(&theme);
            header.activity(true, false, false);
            let palette = Palette::new(&theme);
            for dpi in [96, 144, 192] {
                for height in [600, 180, 600] {
                    let bounds = RECT {
                        right: 240,
                        bottom: height,
                        ..Default::default()
                    };
                    let mut layout = ChildLayout::new(owner);
                    let content = header.layout_rail(&mut layout, bounds, dpi, true);
                    layout.apply();
                    let edge = content.left - 1;
                    if dpi == 96 && height == 600 {
                        // Negative control: restore the original full-width
                        // button overlap and prove that the pixel check detects it.
                        let first = header.rail_buttons[0].window;
                        SetWindowPos(
                            first,
                            null_mut(),
                            0,
                            0,
                            content.left,
                            dpi::scale(43, dpi),
                            SWP_NOACTIVATE | SWP_NOZORDER,
                        );
                        render(&header, owner, dc, palette, 0);
                        assert_ne!(
                            GetPixel(dc, edge, 10),
                            palette.border,
                            "Fixture must reproduce the reported missing border"
                        );
                        capture(&format!("{name}-before.bmp"), bits.cast());
                        let mut layout = ChildLayout::new(owner);
                        header.layout_rail(&mut layout, bounds, dpi, true);
                        layout.apply();
                    }
                    for state in [0, ODS_HOTLIGHT | ODS_FOCUS, ODS_SELECTED] {
                        render(&header, owner, dc, palette, state);
                        for y in 0..height {
                            assert_eq!(
                                GetPixel(dc, edge, y),
                                palette.border,
                                "Missing border: {name}, dpi {dpi}, height {height}, y {y}, state {state}"
                            );
                            if y < height - 1 {
                                assert_eq!(
                                    GetPixel(dc, edge - 1, y),
                                    palette.frame,
                                    "Separator must remain a single pixel"
                                );
                            }
                        }
                    }
                    if dpi == 96 && height == 600 {
                        capture(&format!("{name}-after.bmp"), bits.cast());
                    }
                    let mut layout = ChildLayout::new(owner);
                    header.layout_rail(&mut layout, bounds, dpi, false);
                    layout.apply();
                    assert_eq!(
                        GetWindowLongW(header.rail, GWL_STYLE) as u32 & WS_VISIBLE,
                        0
                    );
                }
            }
        }
        SelectObject(dc, previous);
        DeleteObject(bitmap);
        DeleteDC(dc);
        DestroyWindow(owner);
    }
}
