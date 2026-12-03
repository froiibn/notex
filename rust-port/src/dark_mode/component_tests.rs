//! Real native controls exercise the shared skin without a running app instance.
use super::*;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS};
use windows_sys::Win32::UI::Shell::GetWindowSubclass;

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
