//! Shared policies in native ILexer/accessor adapters; tokenisers stay in their
//! existing Rust modules and native callbacks only read WordList/storage APIs.
use std::ffi::{c_char,c_void};
#[repr(C)]#[derive(Clone,Copy)]pub struct Keyword{pub slot:i32,pub style:i32}
#[repr(C)]pub struct ResultWord{pub style:i32,pub first:u8}
pub type Lookup=unsafe extern "C" fn(*const c_void,i32,*const c_char)->bool;
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_adapter_valid_range(start:usize,length:isize,size:usize,empty:bool)->bool{start<=size&&length>=if empty{0}else{1}&&(length as usize)<=size-start}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_colour_limit(position:isize,length:isize)->isize{position.min(length).wrapping_sub(1)}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_keywords(token:*mut c_char,table:*const Keyword,count:usize,fallback:i32,lower:bool,first:bool,context:*const c_void,lookup:Lookup)->ResultWord{
if lower{let mut p=token;while unsafe{*p}!=0{let byte=unsafe{*p} as u8;if byte.is_ascii_uppercase(){unsafe{*p=byte.to_ascii_lowercase() as c_char;}}p=unsafe{p.add(1)};}}
for index in 0..count{let entry=unsafe{*table.add(index)};if unsafe{lookup(context,entry.slot,token)}{return ResultWord{style:entry.style,first:0};}}
ResultWord{style:fallback,first:if first{(unsafe{*token}) as u8}else{0}}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_word_bits(token:*const c_char,count:u32,context:*const c_void,lookup:Lookup)->u32{let mut bits=0u32;for slot in 0..count.min(32){if unsafe{lookup(context,slot as i32,token)}{bits|=1u32<<slot;}}bits}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_word_delta(token:*const c_char,first:i32,last:i32,context:*const c_void,lookup:Lookup)->i32{
#[cfg(target_env="msvc")] {let end=unsafe{lookup(context,last,token)};let start=unsafe{lookup(context,first,token)};start as i32-end as i32}
#[cfg(not(target_env="msvc"))] {let start=unsafe{lookup(context,first,token)};let end=unsafe{lookup(context,last,token)};start as i32-end as i32}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_dmis_word_policy(token:*mut c_char,if_line:*mut bool,styles:*const i32,context:*const c_void,lookup:Lookup)->i32{
let mut p=token;while unsafe{*p}!=0{let byte=unsafe{*p} as u8;if byte.is_ascii_lowercase(){unsafe{*p=byte.to_ascii_uppercase() as c_char;}}p=unsafe{p.add(1)};}
let mut style=unsafe{*styles.add(if lookup(context,1,token){0}else{1})};
if unsafe{lookup(context,0,token)}{unsafe{*if_line=*token==b'I' as c_char&&*token.add(1)==b'F' as c_char&&*token.add(2)==0;style= *styles.add(2);}}
if unsafe{lookup(context,2,token)}{style=unsafe{*styles.add(3)};}
if unsafe{lookup(context,3,token)}{style=unsafe{*styles.add(4)};}style}
