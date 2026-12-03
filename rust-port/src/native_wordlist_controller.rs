//! Native WordList candidate ownership/commit policy around the Rust store.
use std::ffi::{c_char,c_void};
unsafe extern "C"{
fn notex_wordlist_new(source:*const c_char,lower:bool,line_ends:bool)->*mut c_void;
fn notex_wordlist_drop(words:*mut c_void);
fn notex_wordlist_equal(a:*const c_void,b:*const c_void)->bool;
fn notex_wordlist_bind(words:*mut c_void,length:*mut usize,starts:*mut i32)->*mut *mut c_char;
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_wordlist_adapter_clear(words:*mut *mut *mut c_char,list:*mut *mut c_char,length:*mut usize){unsafe{notex_wordlist_drop((*list).cast());*list=std::ptr::null_mut();*words=std::ptr::null_mut();*length=0;}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_wordlist_adapter_set(words:*mut *mut *mut c_char,list:*mut *mut c_char,length:*mut usize,starts:*mut i32,line_ends:bool,source:*const c_char,lower:bool)->bool{
let candidate=unsafe{notex_wordlist_new(source,lower,line_ends)};
if unsafe{notex_wordlist_equal((*list).cast(),candidate)}{unsafe{notex_wordlist_drop(candidate);}return false;}
unsafe{notex_wordlist_adapter_clear(words,list,length);*list=candidate.cast();*words=notex_wordlist_bind(candidate,length,starts);}true}
#[unsafe(no_mangle)]pub extern "C" fn notex_wordlist_adapter_initial()->i32{-1}
#[unsafe(no_mangle)]pub extern "C" fn notex_wordlist_adapter_any(length:usize)->bool{length!=0}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_wordlist_adapter_different(a:*const c_void,b:*const c_void)->bool{!unsafe{notex_wordlist_equal(a,b)}}
