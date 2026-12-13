//! Nonactivating document peek. The native view owns its document reference;
//! disabling the preview avoids changing the shared document's read-only state.
use std::{cell::Cell,ptr::{null,null_mut}};
use windows_sys::{core::w,Win32::{Foundation::{HWND,POINT},System::LibraryLoader::GetModuleHandleW,UI::{Input::KeyboardAndMouse::EnableWindow,Shell::{SetWindowSubclass,RemoveWindowSubclass,DefSubclassProc},WindowsAndMessaging::*}}};
thread_local!{
    #[allow(clippy::missing_const_for_thread_local)] // GNU Windows lowers this to dynamic TLS.
    static POPUP:Cell<HWND>=const{Cell::new(null_mut())};}
fn send(window:HWND,message:u32,w:usize,l:isize)->isize{unsafe{SendMessageW(window,message,w,l)}}
pub fn hide(){POPUP.with(|p|{let w=p.replace(null_mut());if !w.is_null()&&unsafe{IsWindow(w)}!=0{unsafe{DestroyWindow(w)};}});}
pub fn show(owner:HWND,style_source:HWND,document:isize,line:usize,mut anchor:POINT){
    hide();if document==0||style_source.is_null(){return;}
    let scale=|v|crate::dpi::scale(v,crate::dpi::window_dpi(owner));let width=scale(540);let height=scale(250);
    let screen_width=unsafe{GetSystemMetrics(SM_CXSCREEN)};let screen_height=unsafe{GetSystemMetrics(SM_CYSCREEN)};
    anchor.x=anchor.x.clamp(0,(screen_width-width).max(0));anchor.y=(anchor.y+scale(12)).clamp(0,(screen_height-height).max(0));
    let popup=unsafe{CreateWindowExW(WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE|WS_EX_TOPMOST,w!("Scintilla"),w!("Document preview"),WS_POPUP|WS_BORDER,anchor.x,anchor.y,width,height,owner,null_mut(),GetModuleHandleW(null()),null())};
    if popup.is_null(){return;}
    unsafe{SetWindowSubclass(popup,Some(input),0x4e505056,0);}
    send(popup,2358,0,document);send(popup,2359,0,0);send(popup,2037,65001,0);send(popup,2252,0,0);send(popup,2130,0,0);send(popup,2280,0,0);send(popup,2512,0,0);send(popup,2096,0,0);
    for style in 0..=255{
        for(get,set)in [(2481,2051),(2482,2052),(2484,2054),(2062,2061),(2064,2063),(2487,2057),(2488,2059),(2489,2060),(2490,2066),(2491,2074)]{send(popup,set,style,send(style_source,get,style,0));}
        let length=send(style_source,2486,style,0);if (0..=32767).contains(&length){let mut font=vec![0u8;length as usize+1];send(style_source,2486,style,font.as_mut_ptr()as isize);font[length as usize]=0;send(popup,2056,style,font.as_ptr()as isize);}
    }
    send(popup,2373,0,0);send(popup,2268,0,0);let display=send(popup,2220,line,0).max(0);send(popup,2613,display as usize,0);
    unsafe{EnableWindow(popup,0);ShowWindow(popup,SW_SHOWNOACTIVATE);}POPUP.with(|p|p.set(popup));
}

unsafe extern "system" fn input(window:HWND,message:u32,w:usize,l:isize,id:usize,_:usize)->isize{if matches!(message,WM_CHAR|WM_KEYDOWN|WM_PASTE|WM_CUT|WM_CLEAR|WM_UNDO){return 0;}
if message==WM_NCDESTROY{unsafe{RemoveWindowSubclass(window,Some(input),id);}}
unsafe{DefSubclassProc(window,message,w,l)}}
