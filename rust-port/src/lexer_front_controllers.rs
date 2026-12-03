//! A–M native lexer entry option/range policies. SDK/storage remains native.
use std::ffi::{c_char,c_void};
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_front_equal(a:i32,b:i32)->bool{a==b}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_front_both(a:bool,b:bool)->bool{a&&b}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_front_choose(test:bool,a:i32,b:i32)->i32{if test{a}else{b}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_front_first(text:*const c_char,length:usize,fallback:i32)->i32{if length==0{fallback}else{(unsafe{text.read()}) as i32}}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_front_view_index(length:usize)->usize{if length==0{1}else{0}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_front_d_flags(values:*const u32,at_else:i32)->u32{let mut bits=0;for i in 0..8{let value=if i==7&&at_else>=0{u32::from(at_else!=0)}else{unsafe{*values.add(i)}};bits|=value<<i;}bits}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_front_html_flags(values:*const u32)->u32{let mut bits=0;for i in 0..14{let slot=if i<6{i}else if i==6{if unsafe{*values}!=0{6}else{7}}else{i+1};bits|=unsafe{*values.add(slot)}<<i;}bits}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_front_baan_item(abridged:bool,section:bool)->u32{u32::from(abridged)|(u32::from(section)<<9)}
pub type BaanRead=unsafe extern "C" fn(*const c_void,u32,*mut c_void)->u32;
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_front_baan(context:*const c_void,target:*mut c_void,read:BaanRead)->u32{let mut bits=0;for i in 0..9{bits|=unsafe{read(context,i,target)}<<i;}bits}

#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_front_mask(value:i32,mask:i32)->i32{value&mask}
