use std::ffi::{c_char,c_void};
type Callback=unsafe extern "C" fn(*mut c_void,u32,*mut isize)->bool;
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_metadata_mask(style:i32,inactive:i32)->i32{style&!inactive}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_metadata_select(flag:bool,yes:isize,no:isize)->isize{if flag{yes}else{no}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_metadata_delimiter(text:*const c_char,length:usize)->c_char{if length==0{b'~' as c_char}else{unsafe{*text}}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_metadata_cpp(context:*mut c_void,kind:u32,style:i32,count:i32,inactive:i32,callback:Callback)->isize{
 let invoke=|op,index|{let mut value=index;let good=unsafe{callback(context,op,&mut value)};if good{Some(value)}else{None}};
 macro_rules! call{($op:expr,$index:expr)=>{match invoke($op,$index){Some(v)=>v,None=>return 0}}}
 let named=|last:isize|((last as i32).wrapping_add(1).max(count)).wrapping_add(inactive);
 match kind{
 0=>{let base=call!(2,(style&!inactive)as isize)as i32;(base|(style&inactive))as isize},
 1=>named(call!(0,0))as isize,
 2..=4=>{let limit=named(call!(0,0));if style>=limit{return if kind==3{c"Excess".as_ptr()as isize}else{c"".as_ptr()as isize}};
 // Negative indices are outside the original LexicalClass precondition.
 if style<0{return c"".as_ptr()as isize}
 if kind!=3{return if style<count{call!(if kind==2{7}else{9},style as isize)}else{c"".as_ptr()as isize}};
 call!(3,0);let first=call!(1,0)as i32;
 if first>=0{let last=call!(0,0)as i32;let sub=(style>=first&&style<=last)||(style>=first.wrapping_add(inactive)&&style<=last.wrapping_add(inactive));if sub{let mut active=style;if style>last{call!(4,0);active=style.wrapping_sub(inactive);}let main=call!(2,(active&!inactive)as isize)as i32|(active&inactive);call!(5,main as isize);return call!(6,0)}}
 if style<count{return call!(8,style as isize)}
 if style>=inactive{call!(4,0);let active=style.wrapping_sub(inactive);if active<count{call!(5,active as isize);}else{call!(3,0);}return call!(6,0)}c"".as_ptr()as isize},_=>0
 }
}
