//! App confirmations use the same controls as Preferences. Existing response
//! IDs and conservative defaults remain owned by each caller.
use std::{io, ptr::{null, null_mut}};
use windows_sys::{Win32::{Foundation::{HWND, RECT},
    Graphics::Gdi::{GetDC, GetTextMetricsW, HGDIOBJ, MapWindowPoints, ReleaseDC, SelectObject, TEXTMETRICW},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::{EM_GETLINECOUNT,ShowScrollBar,TASKDIALOGCONFIG,TDF_RTL_LAYOUT}, Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::*}}};
use crate::{dialog_layout as layout, ui_text::tr};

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
            .map(|b|(b.nButtonID,tr(&unsafe {text(b.pszButtonText)}).into_owned())).collect::<Vec<_>>() };
    let (caption,instruction,content)=(tr(&caption),tr(&instruction),tr(&content));
    if buttons.len()>8 { return Err(io::Error::other("Too many confirmation choices")); }
    let message=if content.is_empty(){instruction.into_owned()}else{format!("{instruction}\r\n\r\n{content}")};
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
    let locale=crate::localization::active();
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
    let (caption,message_text)=(tr(&caption),tr(&message_text));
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
        fit(window,state);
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

/// Widest and tallest message area before the text scrolls, in dialog units and lines.
const WIDTH: u16 = 260;
const WIDE: u16 = 340;
const MAX_LINES: i32 = 16;

fn button_width(label:&str)->u16 {
    // Roughly four dialog units per character plus the button's own padding.
    (label.chars().filter(|&c|c!='&').count() as u16*4+16).max(layout::BUTTON_WIDTH)
}

fn template(caption:&str,message:&str,state:&Confirmation,rtl:bool)->Vec<u32> {
    // An edit control starts a new line only at CR LF.
    let message=message.replace("\r\n","\n").replace('\n',"\r\n");
    let longest=message.lines().map(|line|line.chars().count()).max().unwrap_or(0);
    let widths=state.buttons.iter().map(|(_,label)|button_width(label)).collect::<Vec<_>>();
    let row=widths.iter().sum::<u16>()+layout::GAP*(widths.len() as u16-1);
    let width=if longest>70 || message.chars().count()>400 || row+2*layout::MARGIN>WIDTH {WIDE} else {WIDTH};
    let content=width-2*layout::MARGIN;
    // `fit` replaces this estimate with the measured line count.
    let body=2*8+2;
    let top=layout::MARGIN+body+layout::SECTION;
    let stacked=row>content;
    let height=top+if stacked {(layout::BUTTON_HEIGHT+layout::GAP)*widths.len() as u16-layout::GAP} else {layout::BUTTON_HEIGHT}+layout::MARGIN;
    let mut dialog=layout::Template::with_style(caption,[width,height],
        WS_POPUP|WS_CAPTION|WS_SYSMENU|(DS_CENTER|DS_MODALFRAME) as u32|WS_CLIPCHILDREN,rtl);
    // Read-only and selectable, so long paths and URLs stay fully available.
    dialog.control(CONTENT,layout::EDIT,layout::VISIBLE|(ES_READONLY|ES_MULTILINE|ES_AUTOVSCROLL) as u32,
        [layout::MARGIN,layout::MARGIN,content,body],&message);
    let mut x=width-layout::MARGIN-row.min(content);
    for (index,((id,label),&button)) in state.buttons.iter().zip(&widths).enumerate() {
        let style=if *id==state.default{layout::DEFAULT_PUSH}else{layout::PUSH};
        let bounds=if stacked {[layout::MARGIN,top+(layout::BUTTON_HEIGHT+layout::GAP)*index as u16,content,layout::BUTTON_HEIGHT]}
            else {[x,top,button,layout::BUTTON_HEIGHT]};
        dialog.control(*id as u16,layout::BUTTON,style,bounds,label);
        x+=button+layout::GAP;
    }
    dialog.finish()
}

/// Sizes the message area to its wrapped text and moves the buttons with it.
/// Text beyond `MAX_LINES` scrolls instead of growing the dialog further.
fn fit(window:HWND,state:&Confirmation) {
    let content=unsafe{GetDlgItem(window,CONTENT.into())};
    let (mut area,mut frame)=(RECT::default(),RECT::default());
    let line=unsafe {
        let dc=GetDC(content);
        let old=SelectObject(dc,SendMessageW(content,WM_GETFONT,0,0) as HGDIOBJ);
        let mut metrics=TEXTMETRICW::default();
        GetTextMetricsW(dc,&mut metrics);
        SelectObject(dc,old);ReleaseDC(content,dc);
        metrics.tmHeight
    };
    if line<=0 || unsafe{GetWindowRect(content,&mut area)==0 || GetWindowRect(window,&mut frame)==0} {return;}
    let mut lines=unsafe{SendMessageW(content,EM_GETLINECOUNT,0,0)} as i32;
    if lines>MAX_LINES {
        // The scroll bar narrows the text, which can only add lines.
        unsafe{ShowScrollBar(content,SB_VERT,1);}
        lines=MAX_LINES;
    }
    let (width,height)=(area.right-area.left,area.bottom-area.top);
    let delta=lines.max(1)*line+2-height;
    if delta==0 {return;}
    unsafe {
        SetWindowPos(content,null_mut(),0,0,width,height+delta,SWP_NOMOVE|SWP_NOZORDER|SWP_NOACTIVATE);
        for (id,_) in &state.buttons {
            let button=GetDlgItem(window,*id);
            let mut bounds=RECT::default();
            GetWindowRect(button,&mut bounds);
            MapWindowPoints(null_mut(),window,(&raw mut bounds).cast(),2);
            // Mapping mirrors horizontally in right-to-left dialogs; only the top edge is needed.
            SetWindowPos(button,null_mut(),bounds.left.min(bounds.right),bounds.top+delta,0,0,SWP_NOSIZE|SWP_NOZORDER|SWP_NOACTIVATE);
        }
        SetWindowPos(window,null_mut(),frame.left,(frame.top-delta/2).max(0),frame.right-frame.left,
            frame.bottom-frame.top+delta,SWP_NOZORDER|SWP_NOACTIVATE);
    }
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
    #[test] fn message_lines_break_and_the_dialog_grows_to_show_them() {
        unsafe {
            let state=Confirmation{buttons:vec![(IDOK,"OK".into())],default:IDOK,cancel:IDOK};
            let sizes=["One line","First\nSecond\r\nThird\nFourth\nFifth\nSixth"].map(|message| {
                let data=template("Summary",message,&state,false);
                let window=CreateDialogIndirectParamW(GetModuleHandleW(null()),data.as_ptr().cast(),null_mut(),Some(dialog_proc),&state as *const _ as isize);
                assert!(!window.is_null());
                let content=GetDlgItem(window,CONTENT.into());
                let lines=SendMessageW(content,EM_GETLINECOUNT,0,0);
                let (mut area,mut button,mut client)=(RECT::default(),RECT::default(),RECT::default());
                GetWindowRect(content,&mut area);GetWindowRect(GetDlgItem(window,IDOK),&mut button);
                GetClientRect(window,&mut client);MapWindowPoints(window,null_mut(),(&raw mut client).cast(),2);
                // The button stays below the text and keeps its bottom margin.
                assert!(button.top>area.bottom && button.bottom<client.bottom);
                DestroyWindow(window);
                (lines,area.bottom-area.top)
            });
            assert_eq!((sizes[0].0,sizes[1].0),(1,6));
            assert!(sizes[1].1>sizes[0].1*5);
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
