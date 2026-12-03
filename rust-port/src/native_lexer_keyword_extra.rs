//! Remaining state-sensitive keyword classification in native lexer adapters.
use std::ffi::{c_char,c_void};
use crate::native_lexer_policy::Lookup;
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_keyword_extra(kind:u32,token:*const c_char,state:i32,start:i32,end:i32,skip:i32,styles:*const i32,context:*const c_void,lookup:Lookup)->i32{
let has=|slot:i32,text:*const c_char|unsafe{lookup(context,slot,text)};
match kind{
0=>{if state!=0{return if has(2,unsafe{token.add(1)}){4}else{0};}
let first=has(0,token);let second=has(1,token);first as i32|(second as i32)<<1
},
1=>{if state!=0{return has(0,token) as i32;}let word=unsafe{token.add((*token==b':' as c_char) as usize)};if has(1,word){1}else if has(2,word){2}else{0}},
2=>{let directive=unsafe{*styles};if state==directive{let mut word=unsafe{token.add(1)};while matches!(unsafe{*word} as u8,b' '|b'\t'){word=unsafe{word.add(1)};}return unsafe{*styles.add(if has(0,word){0}else{1})};}for index in 1..8{if has(index,token){return unsafe{*styles.add(2)}.wrapping_add(index-1);}}unsafe{*styles.add(3)}},
3=>{let word=token.wrapping_offset(skip as isize);for slot in start..end{if has(slot,word){return slot;}}-1},
4=>{if state==unsafe{*styles}{for slot in 0..3{if has(slot,token){return unsafe{*styles.add(slot as usize+1)};}}}else{if has(3,token){return unsafe{*styles.add(4)};}
if has(1,token){return unsafe{*styles.add(2)};}}state},_=>0}}
