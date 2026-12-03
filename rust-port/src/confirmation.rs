//! App confirmations use the same controls as Preferences. Existing response
//! IDs and conservative defaults remain owned by each caller.
use std::{io, ptr::null};
use windows_sys::{Win32::{Foundation::HWND,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::{TASKDIALOGCONFIG,TDF_RTL_LAYOUT}, Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::*}}};

const CONTENT: u16 = 1500;

struct Confirmation { buttons: Vec<(i32,String)>, default: i32, cancel: i32 }

/// This adapter supports the three app-owned plain-text confirmations. It does
/// not accept external TaskDialog callbacks, hyperlinks or verification state.
pub fn show(config: &TASKDIALOGCONFIG) -> io::Result<i32> {
    let caption=unsafe { text(config.pszWindowTitle) };
    let instruction=unsafe { text(config.pszMainInstruction) };
    let content=unsafe { text(config.pszContent) };
    let buttons=if config.cButtons==0 || config.pButtons.is_null() { return Err(io::Error::other("A confirmation needs explicit choices")); }
        else { unsafe { std::slice::from_raw_parts(config.pButtons,config.cButtons as usize) }.iter()
            .map(|b|(b.nButtonID,unsafe {text(b.pszButtonText)})).collect::<Vec<_>>() };
    if buttons.len()>8 { return Err(io::Error::other("Too many confirmation choices")); }
    let message=if content.is_empty(){instruction}else{format!("{instruction}\r\n\r\n{content}")};
    let rtl=unsafe { GetWindowLongW(config.hwndParent,GWL_EXSTYLE) } as u32 & WS_EX_LAYOUTRTL!=0 || config.dwFlags&TDF_RTL_LAYOUT!=0;
    let state=Confirmation {buttons,default:config.nDefaultButton,cancel:IDCANCEL};
    run(config.hwndParent,&caption,&message,state,rtl)
}

fn run(owner:HWND,caption:&str,message:&str,state:Confirmation,rtl:bool)->io::Result<i32>{
    let template=template(caption,message,&state,rtl);
    let result=unsafe { DialogBoxIndirectParamW(GetModuleHandleW(null()),template.as_ptr().cast(),owner,
        Some(dialog_proc),&state as *const _ as isize) };
    if result == -1 {Err(io::Error::last_os_error())}else{Ok(result as i32)}
}

fn message_choices(style:u32)->Option<(&'static [(i32,&'static str)],i32)> {
    Some(match style&MB_TYPEMASK {
        MB_OK => (&[(IDOK,"OK")],IDOK),
        MB_OKCANCEL => (&[(IDOK,"OK"),(IDCANCEL,"&Cancel")],IDCANCEL),
        MB_YESNO => (&[(IDYES,"&Yes"),(IDNO,"&No")],0),
        MB_YESNOCANCEL => (&[(IDYES,"&Yes"),(IDNO,"&No"),(IDCANCEL,"&Cancel")],IDCANCEL),
        MB_RETRYCANCEL => (&[(IDRETRY,"&Retry"),(IDCANCEL,"&Cancel")],IDCANCEL),
        MB_ABORTRETRYIGNORE => (&[(IDABORT,"&Abort"),(IDRETRY,"&Retry"),(IDIGNORE,"&Ignore")],0),
        MB_CANCELTRYCONTINUE => (&[(IDCANCEL,"&Cancel"),(IDTRYAGAIN,"&Try Again"),(IDCONTINUE,"&Continue")],IDCANCEL),
        _ => return None,
    })
}

/// # Safety
/// Text and caption must be valid NUL-terminated UTF-16 strings, as for MessageBoxW.
pub unsafe fn message_box(owner:HWND,message:*const u16,caption:*const u16,style:u32)->i32 {
    let Some((choices,cancel))=message_choices(style) else {
        return unsafe{MessageBoxW(owner,message,caption,style)};
    };
    let locale=crate::localization::load().unwrap_or_else(|_|crate::localization::english());
    let buttons=choices.iter().map(|&(id,fallback)| {
        let label=match id {
            IDOK=>locale.dialog_label("DebugInfo",id as u16,fallback),
            IDYES|IDNO|IDCANCEL=>locale.dialog_label("DoSaveOrNot",id as u16,fallback),
            _=>fallback,
        };
        (id,label.to_owned())
    }).collect::<Vec<_>>();
    let index=(((style&MB_DEFMASK)>>8) as usize).min(buttons.len()-1);
    let default=buttons[index].0;
    let rtl=locale.rtl || style&(MB_RTLREADING|MB_RIGHT)!=0
        || unsafe{GetWindowLongW(owner,GWL_EXSTYLE)} as u32&WS_EX_LAYOUTRTL!=0;
    let caption=unsafe{text(caption)};let message_text=unsafe{text(message)};
    run(owner,&caption,&message_text,Confirmation{buttons,default,cancel},rtl)
        .unwrap_or_else(|_|unsafe{MessageBoxW(owner,message,caption.encode_utf16().chain(Some(0)).collect::<Vec<_>>().as_ptr(),style)})
}

unsafe fn text(value:*const u16)->String {
    if value.is_null(){return String::new();}
    let mut n=0;
    while n<32768 && unsafe{*value.add(n)}!=0 {n+=1;}
    String::from_utf16_lossy(unsafe{std::slice::from_raw_parts(value,n)})
}

unsafe extern "system" fn dialog_proc(window:HWND,message:u32,w:usize,l:isize)->isize {
    if message==WM_INITDIALOG {
        unsafe {SetWindowLongPtrW(window,GWLP_USERDATA,l);}
        crate::dark_mode::style_dialog(window);
        let state=unsafe{&*(l as *const Confirmation)};
        if state.cancel==0 {unsafe{EnableMenuItem(GetSystemMenu(window,0),SC_CLOSE,MF_BYCOMMAND|MF_GRAYED);}}
        let focus=if state.buttons.iter().any(|b|b.0==state.default){state.default}else{state.buttons[0].0};
        unsafe{SetFocus(GetDlgItem(window,focus));}
        return 0;
    }
    if message==WM_CLOSE || message==WM_COMMAND && w as u16==IDCANCEL as u16 {
        let state=unsafe{GetWindowLongPtrW(window,GWLP_USERDATA)} as *const Confirmation;
        if let Some(state)=unsafe{state.as_ref()} && state.cancel!=0 {unsafe{EndDialog(window,state.cancel as isize);}}
        return 1;
    }
    if message==WM_COMMAND && (w>>16)==BN_CLICKED as usize {
        let state=unsafe{GetWindowLongPtrW(window,GWLP_USERDATA)} as *const Confirmation;
        if let Some(state)=unsafe{state.as_ref()} {
            let id=(w&0xffff) as i32;
            if state.buttons.iter().any(|b|b.0==id){unsafe{EndDialog(window,id as isize);}return 1;}
        }
    }
    0
}

fn template(caption:&str,message:&str,state:&Confirmation,rtl:bool)->Vec<u32> {
    let lines=(message.chars().count()/70+message.lines().count()).clamp(3,9) as u16;
    let body=lines*10+8;
    let height=body+24*state.buttons.len() as u16+24;
    let style=WS_POPUP|WS_CAPTION|WS_SYSMENU|(DS_CENTER|DS_MODALFRAME|DS_SETFONT) as u32|WS_CLIPCHILDREN;
    let extended=if rtl{WS_EX_LAYOUTRTL|WS_EX_RTLREADING}else{0};
    let mut words=vec![style as u16,(style>>16) as u16,extended as u16,(extended>>16) as u16];
    words.extend([state.buttons.len() as u16+1,0,0,352,height,0,0]);
    wide(&mut words,caption);words.push(crate::ui_design::DIALOG_PT.into());wide(&mut words,crate::ui_design::FONT_FAMILY);
    // Read-only, scrollable content keeps long paths/URLs fully available.
    control(&mut words,WS_CHILD|WS_VISIBLE|WS_VSCROLL|(ES_READONLY|ES_MULTILINE|ES_AUTOVSCROLL) as u32,
        [12,12,328,body],CONTENT,0x81,message);
    for (index,(id,label)) in state.buttons.iter().enumerate() {
        let style=WS_CHILD|WS_VISIBLE|WS_TABSTOP|if *id==state.default{BS_DEFPUSHBUTTON as u32}else{BS_PUSHBUTTON as u32};
        control(&mut words,style,[12,body+18+24*index as u16,328,20],*id as u16,0x80,label);
    }
    words.chunks(2).map(|p|u32::from(p[0])|(u32::from(*p.get(1).unwrap_or(&0))<<16)).collect()
}
fn wide(words:&mut Vec<u16>,value:&str){words.extend(value.encode_utf16().chain(Some(0)));}
fn control(words:&mut Vec<u16>,style:u32,bounds:[u16;4],id:u16,class:u16,label:&str){
    if !words.len().is_multiple_of(2){words.push(0);}
    words.extend([style as u16,(style>>16) as u16,0,0]);words.extend(bounds);
    words.extend([id,u16::MAX,class]);wide(words,label);words.push(0);
}

#[cfg(test)] mod tests {
    use super::*;
    use std::ptr::null_mut;
    #[test] fn native_confirmation_keeps_ids_defaults_and_full_content() {
        unsafe {
            let state=Confirmation{buttons:vec![(IDYES,"Yes".into()),(IDNO,"No".into()),(IDRETRY,"Always Yes".into())],default:IDNO,cancel:IDCANCEL};
            let message="Long document path / ".repeat(250);
            for rtl in [false,true] {
                let data=template("Confirm",&message,&state,rtl);
                let window=CreateDialogIndirectParamW(GetModuleHandleW(null()),data.as_ptr().cast(),null_mut(),Some(dialog_proc),&state as *const _ as isize);
                assert!(!window.is_null());
                for (id,_) in &state.buttons{assert!(!GetDlgItem(window,*id).is_null());}
                assert_eq!(SendMessageW(window,DM_GETDEFID,0,0) as u16,IDNO as u16);
                assert_eq!(GetWindowTextLengthW(GetDlgItem(window,CONTENT.into())) as usize,message.encode_utf16().count());
                assert_eq!(GetWindowLongW(window,GWL_EXSTYLE) as u32&WS_EX_LAYOUTRTL!=0,rtl);
                DestroyWindow(window);
            }
        }
    }
    #[test] fn message_box_choices_preserve_cancel_and_destructive_defaults(){
        for flags in [MB_OK,MB_OKCANCEL,MB_YESNO,MB_YESNOCANCEL,MB_RETRYCANCEL,MB_ABORTRETRYIGNORE,MB_CANCELTRYCONTINUE] {
            let (choices,cancel)=message_choices(flags).unwrap();
            assert!(cancel==0 || choices.iter().any(|c|c.0==cancel));
        }
        let (choices,cancel)=message_choices(MB_YESNO|MB_DEFBUTTON2).unwrap();
        assert_eq!(choices[((MB_DEFBUTTON2&MB_DEFMASK)>>8) as usize].0,IDNO);
        assert_eq!(cancel,0);
        assert_eq!(message_choices(MB_OK).unwrap().1,IDOK);
        assert_eq!(message_choices(MB_YESNOCANCEL).unwrap().1,IDCANCEL);
    }
}
