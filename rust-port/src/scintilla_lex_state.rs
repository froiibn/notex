//! Lexer instance guards, default results and change notifications.
use std::ffi::{c_void,c_char};
type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut isize)->bool;
unsafe extern "C" {fn atoi(text:*const c_char)->i32;}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lex_state_policy(context:*mut c_void,callback:Callback,kind:u32,fallback:isize)->isize {
    let call=|op,a,b|{let mut result=0;unsafe{callback(context,op,a,b,&mut result)}.then_some(result)};
    let run=||->Option<isize>{
        if call(0,0,0)?==0{return Some(fallback);}
        let result=call(1,0,0)?;
        match kind {
            1=>{if result>=0{call(2,result,0)?;}Some(0)}
            2=>{call(2,0,0)?;Some(0)}
            3=>{let pointer=result as *const c_char;if !pointer.is_null()&&unsafe{*pointer}!=0{Some(unsafe{atoi(pointer)} as isize)}else{Some(fallback)}}
            _=>Some(result),
        }
    };run().unwrap_or(0)
}
