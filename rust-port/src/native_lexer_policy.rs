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
#[repr(C)]#[derive(Default)]pub struct Frame{pub text:*const c_char,pub length:usize}
pub type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,*mut Frame,*mut isize)->bool;
struct Cpp{context:*mut c_void,callback:Callback,frame:Frame}
impl Cpp{fn q(&mut self,op:u32,a:isize)->std::result::Result<isize,()>{let mut out=0;if unsafe{(self.callback)(self.context,op,a,&mut self.frame,&mut out)}{Ok(out)}else{Err(())}}
fn words(&mut self,index:isize)->std::result::Result<isize,()>{if !(0..6).contains(&index)||self.q(0,index)?==0{return Ok(-1);}
if index==4{self.q(1,0)?;let mut item=0;while item<self.q(2,index)?{self.q(3,item)?;let mut length=0;while unsafe{*self.frame.text.add(length)}!=0{length+=1;}self.frame.length=length;self.q(4,0)?;item+=1;}}Ok(0)}
fn property(&mut self,key:*const c_char)->std::result::Result<isize,()>{if self.q(5,0)?==0{return Ok(-1);}let dollars=b"lexer.cpp.allow.dollars\0";let hashes=b"lexer.cpp.allow.hashes\0";fn equal(mut text:*const c_char,value:&[u8])->bool{for &byte in value{if unsafe{*text} as u8!=byte{return false;}
if byte==0{return true;}text=unsafe{text.add(1)};}false}if equal(key,dollars)||equal(key,hashes){self.q(6,0)?;}Ok(0)}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_cpp_adapter_policy(context:*mut c_void,kind:u32,index:isize,key:*const c_char,callback:Callback)->isize{let mut policy=Cpp{context,callback,frame:Frame::default()};if kind==0{policy.words(index)}else{policy.property(key)}.unwrap_or(-1)}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_cpp_lex_flags(input:*const u32)->u32{let a=unsafe{std::slice::from_raw_parts(input,15)};let tests=[a[0]!=0,a[1]!=0&&a[2]!=0,a[1]!=0&&a[3]!=0,a[4]!=0,a[5]!=0,a[6]!=0,a[7]!=0,a[8]!=0,a[9]!=0,a[9]==2,a[10]!=0,a[11]!=0,a[2]!=0,a[3]!=0,a[12]!=0,a[13]!=0,a[14]!=0];tests.into_iter().enumerate().fold(0,|bits,(index,yes)|bits|((yes as u32)<<index))}
#[repr(C)]pub struct CppFold{pub flags:u32,pub start:*const c_char,pub end:*const c_char}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_cpp_fold_flags(input:*const u32,start:*const c_char,start_length:usize,end:*const c_char,end_length:usize,output:*mut CppFold){let a=unsafe{std::slice::from_raw_parts(input,9)};let tests=[a[0]!=0,a[1]!=0&&a[2]!=0,a[1]!=0&&a[3]!=0,a[4]!=0,a[5]!=0,a[6]!=0,a[7]!=0,a[8]!=0];let flags=tests.into_iter().enumerate().fold(0,|bits,(index,yes)|bits|((yes as u32)<<index));let custom=start_length!=0&&end_length!=0;unsafe{*output=CppFold{flags,start:if custom{start}else{std::ptr::null()},end:if custom{end}else{std::ptr::null()}};}
}
