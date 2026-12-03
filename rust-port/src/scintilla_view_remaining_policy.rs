//! Remaining editor state sequencing and indicator header runtime policy.
use core::ffi::c_void;
type Call=unsafe extern "C" fn(*mut c_void,u32,isize,*mut isize)->bool;
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_editor_remaining_state(context:*mut c_void,kind:u32,index:isize,call:Call)->bool{
 let invoke=|op,value|unsafe{call(context,op,value,&mut 0)};
 if kind==0{for op in 0..6{if !invoke(op,0){return false;}}}
 else{if !invoke(7,index)||!invoke(8,0)||!invoke(9,0){return false;}}
 true
}
#[unsafe(no_mangle)]pub extern "C" fn notex_indicator_default(kind:u32)->u64{match kind{0=>0,1=>0xff00_0000,3=>30,4=>50,_=>0}}
#[unsafe(no_mangle)]pub extern "C" fn notex_indicator_stroke_default()->f64{1.0}
#[unsafe(no_mangle)]pub extern "C" fn notex_indicator_header_compare(kind:u32,first_style:i32,first_colour:u32,second_style:i32,second_colour:u32)->bool{
 match kind{0=>first_style==second_style&&first_colour==second_colour,1=>first_style!=second_style||first_colour!=second_colour,_=>matches!(first_style,17|23)||matches!(second_style,17|23)}
}
#[unsafe(no_mangle)]pub extern "C" fn notex_indicator_header_set_changed(first:u32,second:u32,value:u32)->bool{first!=value||second!=value}
