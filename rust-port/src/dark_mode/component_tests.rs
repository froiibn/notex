//! Real native controls exercise the shared skin without a running app instance.
use super::*;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::Shell::GetWindowSubclass;

#[test]
fn dialog_radio_and_group_captions_follow_native_mnemonic_rules() {
    unsafe {
        let parent = CreateWindowExW(0, w!("STATIC"), w!("Caption verification"), WS_OVERLAPPED,
            0, 0, 500, 300, null_mut(), null_mut(), null_mut(), null());
        assert!(!parent.is_null());
        let dc = CreateCompatibleDC(null_mut());
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: 300, biHeight: -48,
            biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..Default::default() },
            ..Default::default() };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        assert!(!bitmap.is_null() && !bits.is_null());
        let previous = SelectObject(dc, bitmap);
        for dark in [false, true] {
            let theme = Theme { mode: if dark { Mode::Dark } else { Mode::Light },
                system: SystemAppearance { dark, high_contrast: false } };
            theme.apply_main_window(parent);
            for (extended, pixels) in [(0, 12), (0, 18), (0, 24),
                (WS_EX_LAYOUTRTL, 12), (WS_EX_LAYOUTRTL, 18), (WS_EX_LAYOUTRTL, 24)] {
            for style in [BS_AUTORADIOBUTTON, BS_GROUPBOX, BS_AUTOCHECKBOX, BS_PUSHBUTTON] {
                let window = CreateWindowExW(extended, w!("BUTTON"), w!(""), WS_CHILD | style as u32,
                    0, 0, 300, 48, parent, null_mut(), null_mut(), null());
                assert!(!window.is_null());
                style_dialog(parent);
                let font = CreateFontW(-pixels, 0, 0, 0, FW_NORMAL as i32, 0, 0, 0, DEFAULT_CHARSET.into(),
                    OUT_DEFAULT_PRECIS.into(), CLIP_DEFAULT_PRECIS.into(), CLEARTYPE_QUALITY.into(),
                    DEFAULT_PITCH.into(), w!("Segoe UI"));
                assert!(!font.is_null());
                SendMessageW(window, WM_SETFONT, font as usize, 0);
                // Compare complete native rasters, including the group's measured
                // caption gap. Hidden access-key markers must consume no pixels.
                SendMessageW(window, WM_UPDATEUISTATE,
                    UIS_SET as usize | ((UISF_HIDEACCEL | UISF_HIDEFOCUS) as usize) << 16, 0);
                let render = |text: &str| {
                    let text: Vec<_> = text.encode_utf16().chain(Some(0)).collect();
                    SetWindowTextW(window, text.as_ptr());
                    std::ptr::write_bytes(bits, 0, 300 * 48 * 4);
                    SendMessageW(window, WM_PRINTCLIENT, dc as usize, PRF_CLIENT as isize);
                    GdiFlush();
                    std::slice::from_raw_parts(bits as *const u8, 300 * 48 * 4).to_vec()
                };
                for (marked, visible) in [("N&ormal", "Normal"), ("E&xtended", "Extended"),
                    ("일반(&N)", "일반(N)"), ("&검색", "검색")] {
                    assert!(render(marked) == render(visible), "hidden mnemonic: {marked}, style {style}, dark {dark}");
                    render(marked);
                    let title: Vec<_> = marked.encode_utf16().chain(Some(0)).collect();
                    let mut actual = [0; 64];
                    let length = GetWindowTextW(window, actual.as_mut_ptr(), actual.len() as i32) as usize;
                    assert_eq!(&actual[..length], &title[..title.len() - 1]);
                }
                let hidden = render("N&ormal");
                SendMessageW(window, WM_UPDATEUISTATE, UIS_CLEAR as usize | (UISF_HIDEACCEL as usize) << 16, 0);
                assert!(render("N&ormal") != hidden, "Alt access-key underline must be visible");
                SendMessageW(window, WM_UPDATEUISTATE, UIS_SET as usize | (UISF_HIDEACCEL as usize) << 16, 0);
                assert!(render("Save && Close") != render("Save & Close"), "escaped literal ampersand must survive");
                EnableWindow(window, 0);
                assert!(render("E&xtended") == render("Extended"), "disabled caption");
                DestroyWindow(window);
                DeleteObject(font);
            }
            }
        }
        SelectObject(dc, previous);
        DeleteObject(bitmap);
        DeleteDC(dc);
        DestroyWindow(parent);
        DIALOG_DARK.store(false, Ordering::Relaxed);
    }
}

#[test]
fn dialog_icons_use_the_app_resource_and_follow_dpi_without_leaking_handles() {
    #[repr(C, align(4))]
    struct Template { header: DLGTEMPLATE, menu: u16, class: u16, title: u16 }
    unsafe extern "system" fn original(_: HWND, _: u32, _: WPARAM, _: LPARAM) -> LRESULT { 0 }
    fn dimensions(icon: HICON) -> (i32, i32) {
        assert!(!icon.is_null(), "Dialog must have an explicit app icon");
        unsafe {
            let mut info = ICONINFO::default();
            assert_ne!(GetIconInfo(icon, &mut info), 0, "Borrowed icon must still be alive");
            let mut bitmap = BITMAP::default();
            let read = GetObjectW(info.hbmColor, size_of::<BITMAP>() as i32, (&raw mut bitmap).cast());
            if !info.hbmColor.is_null() { DeleteObject(info.hbmColor); }
            if !info.hbmMask.is_null() { DeleteObject(info.hbmMask); }
            assert_ne!(read, 0);
            (bitmap.bmWidth, bitmap.bmHeight)
        }
    }
    unsafe {
        let init = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_STANDARD_CLASSES };
        InitCommonControlsEx(&init);
        let instance = GetModuleHandleW(null());
        let create = |style, extended, owner, module| {
            let template = Template { header: DLGTEMPLATE { style, dwExtendedStyle: extended,
                cx: 160, cy: 90, ..Default::default() }, menu: 0, class: 0, title: 0 };
            let window = CreateDialogIndirectParamW(module, &template.header, owner, Some(original), 0);
            assert!(!window.is_null());
            window
        };
        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
        let first = create(style, 0, null_mut(), instance);
        style_dialog(first);
        let small = SendMessageW(first, WM_GETICON, ICON_SMALL as usize, 0) as HICON;
        let large = SendMessageW(first, WM_GETICON, ICON_BIG as usize, 0) as HICON;
        let dpi = crate::dpi::window_dpi(first);
        assert_eq!(small, crate::svg_icons::brand_handle(crate::dpi::scale(16, dpi)));
        assert_eq!(dimensions(small), (crate::dpi::scale(16, dpi), crate::dpi::scale(16, dpi)));
        assert_eq!(dimensions(large), (crate::dpi::scale(32, dpi), crate::dpi::scale(32, dpi)));
        let users = GetGuiResources(GetCurrentProcess(), windows_sys::Win32::System::Threading::GR_USEROBJECTS);
        for _ in 0..32 { style_dialog(first); assert_eq!(SendMessageW(first, WM_GETICON, ICON_SMALL as usize, 0), small as isize); }
        assert!(GetGuiResources(GetCurrentProcess(), windows_sys::Win32::System::Threading::GR_USEROBJECTS) <= users + 1);

        let second = create(style | DS_MODALFRAME as u32, WS_EX_LAYOUTRTL, first, instance);
        style_dialog(second);
        assert_eq!(SendMessageW(second, WM_GETICON, ICON_SMALL as usize, 0), small as isize);
        DestroyWindow(first);
        // Windows destroys owned dialogs with their owner. Cached icons must
        // nevertheless remain usable by a newly created dialog.
        let next = create(style, 0, null_mut(), instance);
        style_dialog(next);
        assert_eq!(SendMessageW(next, WM_GETICON, ICON_SMALL as usize, 0), small as isize);
        assert_eq!(dimensions(small).0, crate::dpi::scale(16, dpi));
        let suggested = RECT { left: 0, top: 0, right: 400, bottom: 240 };
        SendMessageW(next, WM_DPICHANGED, 192 | (192 << 16), (&raw const suggested) as isize);
        assert_eq!(dimensions(SendMessageW(next, WM_GETICON, ICON_SMALL as usize, 0) as HICON), (32, 32));
        assert_eq!(dimensions(SendMessageW(next, WM_GETICON, ICON_BIG as usize, 0) as HICON), (64, 64));
        SendMessageW(next, WM_DPICHANGED, 96 | (96 << 16), (&raw const suggested) as isize);
        assert_eq!(dimensions(SendMessageW(next, WM_GETICON, ICON_SMALL as usize, 0) as HICON), (16, 16));

        for child_style in [WS_CHILD | DS_CONTROL as u32, WS_POPUP | WS_BORDER] {
            let child = create(child_style, 0, next, instance);
            let before = SendMessageW(child, WM_GETICON, ICON_SMALL as usize, 0);
            style_dialog(child);
            assert_eq!(SendMessageW(child, WM_GETICON, ICON_SMALL as usize, 0), before);
            DestroyWindow(child);
        }
        let foreign = create(style, 0, next, GetModuleHandleW(w!("user32.dll")));
        let custom = LoadIconW(null_mut(), IDI_WARNING);
        SendMessageW(foreign, WM_SETICON, ICON_SMALL as usize, custom as isize);
        style_dialog(foreign);
        assert_eq!(SendMessageW(foreign, WM_GETICON, ICON_SMALL as usize, 0), custom as isize);
        DestroyWindow(foreign);
        DestroyWindow(next);
    }
}

#[test]
fn system_dialog_colors_do_not_override_the_skin_without_opt_in() {
    #[repr(C,align(4))]
    struct Template { header:DLGTEMPLATE,menu:u16,class:u16,title:u16 }
    unsafe extern "system" fn original(_:HWND,msg:u32,w:WPARAM,_:LPARAM)->LRESULT {
        if msg==WM_CTLCOLORDLG {
            unsafe{SetBkColor(w as HDC,0xffffff);}
            return unsafe{GetSysColorBrush(COLOR_WINDOW)} as LRESULT;
        }
        0
    }
    unsafe {
        DIALOG_DARK.store(true,Ordering::Relaxed);DIALOG_HIGH_CONTRAST.store(false,Ordering::Relaxed);
        let template=Template{header:DLGTEMPLATE{style:WS_POPUP,..Default::default()},menu:0,class:0,title:0};
        let window=CreateDialogIndirectParamW(GetModuleHandleW(null()),&template.header,null_mut(),Some(original),0);
        assert!(!window.is_null());
        style_dialog(window);
        let dc=GetDC(window);
        SendMessageW(window,WM_CTLCOLORDLG,dc as usize,0);
        assert_eq!(GetBkColor(dc),component_palette().surface);
        style_content_surface(window);
        SendMessageW(window,WM_CTLCOLORDLG,dc as usize,0);
        assert_eq!(GetBkColor(dc),0xffffff);
        ReleaseDC(window,dc);DestroyWindow(window);
        DIALOG_DARK.store(false,Ordering::Relaxed);
    }
}

#[test]
fn component_skin_preserves_native_state_and_resources() {
    unsafe {
        let init=INITCOMMONCONTROLSEX {dwSize:size_of::<INITCOMMONCONTROLSEX>() as u32,dwICC:ICC_TAB_CLASSES|ICC_LISTVIEW_CLASSES};
        InitCommonControlsEx(&init);
        let parent=CreateWindowExW(0,w!("STATIC"),w!("Component verification"),WS_OVERLAPPED,0,0,500,400,null_mut(),null_mut(),null_mut(),null());
        assert!(!parent.is_null());
        let create=|class,text,style,id| CreateWindowExW(WS_EX_CLIENTEDGE,class,text,WS_CHILD|style,0,0,240,28,parent,id as usize as _,null_mut(),null());
        let check=create(w!("BUTTON"),w!("Native check"),BS_AUTOCHECKBOX as u32,100);
        let tri=create(w!("BUTTON"),w!("Native mixed"),BS_AUTO3STATE as u32,101);
        let edit=create(w!("EDIT"),w!("kept text"),ES_AUTOHSCROLL as u32,102);
        let list=create(w!("LISTBOX"),w!(""),LBS_EXTENDEDSEL as u32,103);
        let combo=create(w!("COMBOBOX"),w!(""),CBS_DROPDOWNLIST as u32,104);
        let tabs=create(w!("SysTabControl32"),w!(""),0,105);
        for control in [check,tri,edit,list,combo,tabs] {assert!(!control.is_null());}
        SendMessageW(check,BM_SETCHECK,BST_CHECKED as usize,0);
        SendMessageW(tri,BM_SETCHECK,BST_INDETERMINATE as usize,0);
        SendMessageW(list,LB_ADDSTRING,0,w!("one").addr() as isize);
        SendMessageW(list,LB_ADDSTRING,0,w!("two").addr() as isize);
        SendMessageW(list,LB_SETSEL,1,1);
        SendMessageW(combo,CB_ADDSTRING,0,w!("selected").addr() as isize);
        SendMessageW(combo,CB_SETCURSEL,0,0);
        let mut text:Vec<u16>="Native tab".encode_utf16().chain(Some(0)).collect();
        let item=TCITEMW{mask:TCIF_TEXT,pszText:text.as_mut_ptr(),..Default::default()};
        SendMessageW(tabs,TCM_INSERTITEMW,0,&item as *const _ as isize);
        let original=GetWindowLongW(edit,GWL_EXSTYLE);
        let dc=CreateCompatibleDC(null_mut());
        let screen=GetDC(parent);
        let bitmap=CreateCompatibleBitmap(screen,240,28);
        ReleaseDC(parent,screen);
        let old=SelectObject(dc,bitmap);
        // Warm native theme and font caches before measuring repeated painting.
        let theme=Theme{mode:Mode::Light,system:SystemAppearance{dark:false,high_contrast:false}};
        theme.apply_main_window(parent);
        style_dialog(parent);
        for c in [check,tri,list,combo,tabs] {SendMessageW(c,WM_PRINTCLIENT,dc as usize,PRF_CLIENT as isize);}
        let before=GetGuiResources(GetCurrentProcess(),GR_GDIOBJECTS);
        for dark in [false,true,false,true,false] {
            let theme=Theme{mode:if dark{Mode::Dark}else{Mode::Light},system:SystemAppearance{dark,high_contrast:false}};
            theme.apply_main_window(parent);
            for _ in 0..20 {
                theme.apply_child_controls(parent);
                for c in [check,tri,list,combo,tabs] {SendMessageW(c,WM_PRINTCLIENT,dc as usize,PRF_CLIENT as isize);}
            }
            assert_eq!(SendMessageW(check,BM_GETCHECK,0,0),BST_CHECKED as isize);
            assert_eq!(SendMessageW(tri,BM_GETCHECK,0,0),BST_INDETERMINATE as isize);
            assert_eq!(SendMessageW(list,LB_GETSEL,1,0),1);
            assert_eq!(SendMessageW(combo,CB_GETCURSEL,0,0),0);
            assert_eq!(SendMessageW(tabs,TCM_GETCURSEL,0,0),0);
            assert_eq!(GetDlgCtrlID(edit),102);
            assert_eq!(GetWindowTextLengthW(edit),9);
            SendMessageW(check,WM_PRINTCLIENT,dc as usize,PRF_CLIENT as isize);
            let mut client=RECT::default();GetClientRect(check,&mut client);
            assert_eq!(GetPixel(dc,client.right-2,client.bottom-2),crate::workbench::Palette::new(&theme).surface);
            SendMessageW(check,BM_CLICK,0,0);
            assert_eq!(SendMessageW(check,BM_GETCHECK,0,0),BST_UNCHECKED as isize);
            SendMessageW(check,BM_CLICK,0,0);
            assert_eq!(SendMessageW(check,BM_GETCHECK,0,0),BST_CHECKED as isize);
            assert_eq!(GetWindowLongW(edit,GWL_EXSTYLE) as u32&WS_EX_CLIENTEDGE,0);
            let mut subclass=0;
            assert_ne!(GetWindowSubclass(tabs,Some(dialog_controls::paint_proc),dialog_controls::SUBCLASS,&mut subclass),0);
        }
        // Theme API may cache a small bounded set of system brushes on first use.
        assert!(GetGuiResources(GetCurrentProcess(),GR_GDIOBJECTS)<=before+12);
        let contrast=Theme{mode:Mode::Dark,system:SystemAppearance{dark:true,high_contrast:true}};
        contrast.apply_main_window(parent);contrast.apply_child_controls(parent);
        assert_eq!(GetWindowLongW(edit,GWL_EXSTYLE) as u32&WS_EX_CLIENTEDGE,original as u32&WS_EX_CLIENTEDGE);
        SelectObject(dc,old);DeleteObject(bitmap);DeleteDC(dc);
        DestroyWindow(parent);
        DIALOG_DARK.store(false,Ordering::Relaxed);DIALOG_HIGH_CONTRAST.store(false,Ordering::Relaxed);
    }
}

#[test]
fn inputs_share_one_height_and_center_their_text_however_they_are_created() {
    use crate::dialog_layout::{self as layout, Template};
    unsafe extern "system" fn original(_: HWND, _: u32, _: WPARAM, _: LPARAM) -> LRESULT { 0 }
    unsafe {
        let init = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_STANDARD_CLASSES };
        InitCommonControlsEx(&init);
        let instance = GetModuleHandleW(null());
        // One field comes from the template, the others are added afterwards,
        // as the tool dialogs do.
        let mut template = Template::modal("Inputs", [200, 100], false);
        template.control(100, layout::EDIT, layout::TEXT_FIELD, [8, 8, 100, layout::FIELD_HEIGHT], "template");
        let data = template.finish();
        let dialog = CreateDialogIndirectParamW(instance, data.as_ptr().cast(), null_mut(), Some(original), 0);
        assert!(!dialog.is_null());
        let height = i32::from(layout::CONTROL_HEIGHT);
        layout::add_controls(dialog, instance, &[
            (101, w!("EDIT"), w!("added"), WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32, [8, 26, 100, height]),
            (102, w!("COMBOBOX"), w!(""), WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, [8, 44, 100, 80]),
            (103, w!("COMBOBOX"), w!(""), WS_TABSTOP | WS_VSCROLL | (CBS_DROPDOWN | CBS_AUTOHSCROLL) as u32, [8, 62, 100, 80]),
            (104, w!("BUTTON"), w!("Go"), WS_TABSTOP, [120, 8, 50, height]),
            (105, w!("EDIT"), w!("many\r\nlines"), WS_BORDER | ES_MULTILINE as u32, [120, 26, 70, 40]),
            (106, w!("LISTBOX"), w!(""), WS_BORDER | WS_VSCROLL | LBS_NOINTEGRALHEIGHT as u32, [120, 70, 70, 26]),
        ]).unwrap();
        style_dialog(dialog);
        let outer = |id| {
            let mut bounds = RECT::default();
            GetWindowRect(GetDlgItem(dialog, id), &mut bounds);
            bounds
        };
        let standard = layout::map(dialog, [0, 0, 0, height]).unwrap().bottom;
        for id in [100, 101, 102, 103, 104] {
            let bounds = outer(id);
            assert_eq!(bounds.bottom - bounds.top, standard, "control {id} has the standard height");
        }
        for id in [100, 101] {
            let field = GetDlgItem(dialog, id);
            let (bounds, mut client, mut origin) = (outer(id), RECT::default(), windows_sys::Win32::Foundation::POINT::default());
            GetClientRect(field, &mut client);
            ClientToScreen(field, &mut origin);
            let (above, below) = (origin.y - bounds.top, bounds.bottom - origin.y - client.bottom);
            assert!(above > 2 && (above - below).abs() <= 1, "field {id} centers its line: {above} above, {below} below");
            // The padding still focuses and places the caret like the field itself.
            let point = ((bounds.left + 12) as u16 as isize) | (((bounds.top + 2) as u16 as isize) << 16);
            assert_eq!(SendMessageW(field, WM_NCHITTEST, 0, point) as u32, HTCLIENT);
        }
        // The editable combo box keeps its edit line in the middle as well.
        let mut info = COMBOBOXINFO { cbSize: size_of::<COMBOBOXINFO>() as u32, ..Default::default() };
        assert_ne!(GetComboBoxInfo(GetDlgItem(dialog, 103), &mut info), 0);
        let (combo, mut edit) = (outer(103), RECT::default());
        GetWindowRect(info.hwndItem, &mut edit);
        assert!(((edit.top - combo.top) - (combo.bottom - edit.bottom)).abs() <= 1);
        // Multi-line fields and lists share the frame but keep their whole client area.
        for id in [105, 106] {
            let (bounds, mut client) = (outer(id), RECT::default());
            GetClientRect(GetDlgItem(dialog, id), &mut client);
            assert!(bounds.bottom - bounds.top - client.bottom <= 4, "control {id} keeps its client area");
        }
        // Restyling (theme or DPI change) keeps the same geometry.
        let before = [100, 101, 102, 103].map(outer).map(|b| (b.top, b.bottom));
        style_dialog(dialog);
        assert_eq!([100, 101, 102, 103].map(outer).map(|b| (b.top, b.bottom)), before);
        DestroyWindow(dialog);
    }
}

#[test]
fn sidebar_highlight_blends_its_corners_without_a_rim() {
    use windows_sys::Win32::Graphics::Gdi::*;
    unsafe {
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, 60, 30);
        let previous = SelectObject(dc, bitmap);
        for dark in [true, false] {
            let palette = crate::ui_design::palette(dark, false);
            let active = crate::ui_design::sidebar(palette).active;
            let area = RECT { left: 0, top: 0, right: 60, bottom: 30 };
            crate::workbench::fill(dc, area, palette.sidebar);
            crate::workbench::sidebar_highlight(dc, area, active, None, 96);
            assert_eq!((GetPixel(dc, 0, 0), GetPixel(dc, 30, 0), GetPixel(dc, 0, 15)), (palette.sidebar, active, active));
            for index in 0..36 {
                let pixel = GetPixel(dc, index % 6, index / 6);
                for shift in [0, 8, 16] {
                    let [value, one, other] = [pixel, palette.sidebar, active].map(|color| (color >> shift) & 255);
                    assert!((one.min(other)..=one.max(other)).contains(&value), "{pixel:06x} at {index}, dark {dark}");
                }
            }
        }
        SelectObject(dc, previous);
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
    }
}

#[test]
fn moving_over_controls_repaints_only_what_changes() {
    unsafe {
        let parent=CreateWindowExW(WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW|WS_EX_TOPMOST,w!("STATIC"),w!("Hover verification"),
            WS_POPUP|WS_VISIBLE,20,20,400,300,null_mut(),null_mut(),null_mut(),null());
        assert!(!parent.is_null());
        let create=|class,style,y,height| {
            let window=CreateWindowExW(0,class,w!("Control"),WS_CHILD|WS_VISIBLE|style,10,y,300,height,parent,null_mut(),null_mut(),null());
            assert!(!window.is_null());
            window
        };
        let group=create(w!("BUTTON"),BS_GROUPBOX as u32,0,60);
        let radio=create(w!("BUTTON"),BS_RADIOBUTTON as u32,70,24);
        let check=create(w!("BUTTON"),BS_AUTOCHECKBOX as u32,100,24);
        let list=create(w!("LISTBOX"),WS_VSCROLL|LBS_NOTIFY as u32,130,120);
        for _ in 0..60 {SendMessageW(list,LB_ADDSTRING,0,w!("row").addr() as isize);}
        SendMessageW(list,LB_SETCURSEL,1,0);
        let theme=Theme{mode:Mode::Dark,system:SystemAppearance{dark:true,high_contrast:false}};
        theme.apply_main_window(parent);
        style_dialog(parent);
        let settle=|window| {RedrawWindow(window,null(),null_mut(),RDW_INVALIDATE|RDW_UPDATENOW);};
        let dirty=|window| GetUpdateRect(window,null_mut(),0)!=0;
        let point=|x:isize,y:isize| x|(y<<16);
        for (window,name) in [(group,"group"),(radio,"radio"),(list,"list")] {
            settle(window);
            for step in 0..4 {
                SendMessageW(window,WM_MOUSEMOVE,0,point(20+step,12+step*8));
                // The native radio button repaints once when it becomes hot.
                if window==radio {settle(window);continue;}
                assert!(!dirty(window),"{name}, step {step}");
            }
            SendMessageW(window,WM_MOUSELEAVE,0,0);
            assert!(window==radio||!dirty(window),"{name}, leaving");
        }
        settle(check);
        SendMessageW(check,WM_MOUSEMOVE,0,point(20,12));
        assert!(dirty(check));

        // Input still selects, scrolls and paints, and the native scroll position follows.
        // The click is on the first row, whatever the height of a row is at this scale.
        for (message,wparam,lparam) in [(WM_KEYDOWN,0x28,0),(WM_LBUTTONDOWN,1,point(20,4)),(WM_VSCROLL,SB_PAGEDOWN as usize,0)] {
            settle(list);
            let state=|| [LB_GETCURSEL,LB_GETTOPINDEX].map(|query| SendMessageW(list,query,0,0));
            let before=state();
            SendMessageW(list,message,wparam,lparam);
            if message==WM_LBUTTONDOWN {SendMessageW(list,WM_LBUTTONUP,0,lparam);}
            assert_ne!(state(),before,"message {message:#x}");
            assert!(dirty(list),"message {message:#x}");
        }
        assert_eq!(GetScrollPos(list,SB_VERT) as isize,SendMessageW(list,LB_GETTOPINDEX,0,0));
        DestroyWindow(parent);
    }
}

#[test]
fn a_buffered_painting_shows_the_same_picture_and_keeps_what_it_leaves_out() {
    unsafe {
        let screen=GetDC(null_mut());
        let pictures=[false,true].map(|buffered| {
            let dc=CreateCompatibleDC(screen);
            let bitmap=CreateCompatibleBitmap(screen,60,30);
            let previous=SelectObject(dc,bitmap);
            let area=RECT{left:0,top:0,right:60,bottom:30};
            crate::workbench::fill(dc,area,0x112233);
            let part=RECT{left:10,top:5,right:50,bottom:25};
            let draw=|dc| {
                crate::workbench::fill(dc,RECT{right:30,..part},0x445566);
                crate::workbench::rounded(dc,RECT{left:32,..part},4,0x778899,0xaabbcc);
            };
            if buffered {crate::workbench::buffered(dc,part,draw)} else {draw(dc)}
            let pixels:Vec<u32>=(0..1800).map(|index| GetPixel(dc,index%60,index/60)).collect();
            SelectObject(dc,previous);
            DeleteObject(bitmap);
            DeleteDC(dc);
            pixels
        });
        ReleaseDC(null_mut(),screen);
        assert!(pictures[0]==pictures[1]);
        assert_eq!(pictures[1][0],0x112233);
        assert_eq!(pictures[1][10*60+31],0x112233);
    }
}
