//! Final language adapter bounds and comment predicates.
use std::ffi::{c_char,c_void};
pub type Read=unsafe extern "C" fn(*mut c_void,u32,isize,*mut isize)->bool;
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_front_comment(context:*mut c_void,kind:u32,position:isize,length:isize,read:Read)->bool{
 let mut at=position;let mut byte=0;
 if kind==0&&length<=1{return false;}
 if kind==1&& !unsafe{read(context,1,position,&mut at)}{return false;}
 if !unsafe{read(context,0,at,&mut byte)}{return false;}
 if kind==1{return byte==b'#' as isize;}
 if byte!=b'-' as isize{return false;}
 if !unsafe{read(context,0,at.wrapping_add(1),&mut byte)}{return false;}
 byte==b'-' as isize
}
pub type Lookup=unsafe extern "C" fn(*const c_void,i32,*const c_char)->bool;
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_front_metapost(context:*const c_void,index:i32,maximum:i32,token:*const c_char,lookup:Lookup)->bool{index>=0&&index<=maximum&&unsafe{lookup(context,index,token)}}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_front_property_one(value:i32)->bool{value==1}
