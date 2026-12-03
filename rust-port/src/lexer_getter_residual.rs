//! Final lexer metadata, comment predicates and range-query controllers.
use std::ffi::{c_char,c_void,CStr};
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_lexer_getter_range_next(stage:*mut usize,start:usize,length:isize,reply:isize)->i32 {
    match unsafe{stage.read()} {
        0=>{if length<0{return 0;}
unsafe{stage.write(1);}2},
        1=>{if start>reply as usize{return 0;}
unsafe{stage.write(2);}2},
        _=>((length as usize)<=(reply as usize).wrapping_sub(start)) as i32,
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_lexer_getter_comment_next(stage:*mut usize,length:isize,reply:i32,kind:u32)->i32 {
    if unsafe{stage.read()}==0 {if length<=0 {return 0;}
unsafe{stage.write(1);}2}
    else {(reply==if kind==0 {b'\'' as i32}else{b'#' as i32}) as i32}
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_lexer_getter_property(name:*const c_char,extra:*const u8,extra_length:usize)->u32 {
    let key=unsafe{CStr::from_ptr(name)}.to_bytes();
    if key==b"fold" {1}else if extra_length!=0&&key==unsafe{std::slice::from_raw_parts(extra,extra_length)} {2}else{0}
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_getter_value(kind:u32,fold:bool,highlight:bool)->u32 {
    match kind {1=>if fold {1}else{2},2=>if highlight {1}else{2},_=>0}
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_getter_mask(style:i32,flag:i32)->i32 {style&!flag}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_getter_substyle(base:i32,style:i32,flag:i32)->i32 {base|(style&flag)}
type ReadValue=unsafe extern "C" fn(*const c_void,usize)->i32;
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_lexer_getter_named(context:*const c_void,count:usize,read:ReadValue)->i32 {
    let mut maximum=0;for index in 0..count {maximum=maximum.max(unsafe{read(context,index)});}maximum
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_lexer_getter_class(context:*const c_void,count:usize,style:i32,read:ReadValue)->usize {
    for index in 0..count {if unsafe{read(context,index)}==style{return index;}}usize::MAX
}
