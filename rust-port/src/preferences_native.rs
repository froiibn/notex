//! Runtime consumers for editor and native dialog preference policies.
use std::ffi::CString;
use windows_sys::Win32::{Foundation::{HWND,LPARAM,WPARAM,LRESULT,POINT},Graphics::Gdi::*,UI::{Shell::{SetWindowSubclass,RemoveWindowSubclass,DefSubclassProc},WindowsAndMessaging::*}};
const INPUT_SUBCLASS:usize=0x4e505249;
const FONT_SUBCLASS:usize=0x4e50464e;
fn send(window:HWND,message:u32,w:usize,l:isize)->isize{unsafe{SendMessageW(window,message,w,l)}}
pub fn apply_editors(editors:[HWND;2]){
    let settings=super::with_current(Clone::clone);
    for editor in editors{
        send(editor,2630,settings.rendering_technology.into(),0);
        send(editor,2444,0,0);
        if settings.custom_word_characters&&!settings.word_characters.is_empty(){
            let length=send(editor,2646,0,0).max(0)as usize;
            let mut bytes=vec![0u8;length+1];send(editor,2646,0,bytes.as_mut_ptr()as isize);
            bytes.truncate(length);bytes.extend_from_slice(settings.word_characters.as_bytes());
            if let Ok(value)=CString::new(bytes){send(editor,2077,0,value.as_ptr()as isize);}
        }
        let flags=usize::from(settings.prevent_control_input)|(usize::from(settings.disable_advanced_scrolling)<<1);
        unsafe{SetWindowSubclass(editor,Some(input_proc),INPUT_SUBCLASS,flags);}
    }
}
unsafe extern "system" fn input_proc(window:HWND,message:u32,w:WPARAM,l:LPARAM,id:usize,flags:usize)->LRESULT{
    if message==WM_LBUTTONDBLCLK&&w&12==8&&super::delimiter::select(window,l as i16 as isize,(l>>16)as i16 as isize){return 0;}
    if message==WM_CHAR&&flags&1!=0&&(w<=31||w==127)&&!matches!(w,8|9|10|13){return 0;}
    if matches!(message,WM_MOUSEWHEEL|WM_MOUSEHWHEEL)&&flags&2==0{
        let point=POINT{x:l as i16 as i32,y:(l>>16)as i16 as i32};
        let under=unsafe{WindowFromPoint(point)};
        // Original hover scrolling forwards only to a different window. Avoid
        // bouncing between two editor subclasses by using the default receiver.
        if !under.is_null()&&under!=window{return unsafe{SendMessageW(under,message,w,l)};}
    }
    if message==WM_NCDESTROY{unsafe{RemoveWindowSubclass(window,Some(input_proc),id);}}
    unsafe{DefSubclassProc(window,message,w,l)}
}
/// A font belongs to the dialog subclass and is released after its children die.
pub fn apply_dialog_font(window:HWND,monospace:bool){
    let (name,size)=super::with_current(|s|(if monospace{"Consolas".to_owned()}else{s.dialog_font.clone()},s.dialog_font_size));
    let (name,size)=crate::ui_design::dialog_font(&name,size);
    let name:Vec<u16>=name.encode_utf16().chain(Some(0)).collect();
    let dpi=crate::dpi::window_dpi(window) as i32;
    let font=unsafe{CreateFontW(-(i32::from(size)*dpi+36)/72,0,0,0,FW_NORMAL as i32,0,0,0,DEFAULT_CHARSET.into(),OUT_DEFAULT_PRECIS.into(),CLIP_DEFAULT_PRECIS.into(),CLEARTYPE_QUALITY.into(),DEFAULT_PITCH.into(),name.as_ptr())};
    if font.is_null(){return;}
    let mut previous=0usize;
    unsafe{windows_sys::Win32::UI::Shell::GetWindowSubclass(window,Some(font_proc),FONT_SUBCLASS,&raw mut previous);}
    if unsafe{SetWindowSubclass(window,Some(font_proc),FONT_SUBCLASS,font as usize)}==0{unsafe{DeleteObject(font)};return;}
    unsafe{SendMessageW(window,WM_SETFONT,font as usize,1);EnumChildWindows(window,Some(font_child),font as isize);}
    if previous!=0{unsafe{DeleteObject(previous as HGDIOBJ)};}
}
unsafe extern "system" fn font_child(window:HWND,font:LPARAM)->i32{unsafe{SendMessageW(window,WM_SETFONT,font as usize,1)};1}
unsafe extern "system" fn font_proc(window:HWND,message:u32,w:WPARAM,l:LPARAM,id:usize,font:usize)->LRESULT{
    let result=unsafe{DefSubclassProc(window,message,w,l)};
    if message==WM_NCDESTROY{unsafe{RemoveWindowSubclass(window,Some(font_proc),id);DeleteObject(font as HGDIOBJ);}}
    result
}
