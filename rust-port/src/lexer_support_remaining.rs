use std::ffi::{c_void};
#[repr(C)]pub struct OptionFrame{kind:i32,number:i32,valid:bool,current:i32,data:*const u8,length:usize,candidate:*const u8,candidate_length:usize}
type Callback=unsafe extern "C" fn(*mut c_void,u32,*mut OptionFrame)->bool;
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_options_runtime_update(context:*mut c_void,callback:Callback)->bool{
 let mut frame=OptionFrame{kind:0,number:0,valid:false,current:0,data:std::ptr::null(),length:0,candidate:std::ptr::null(),candidate_length:0};
 macro_rules! call{($op:expr)=>{if !unsafe{callback(context,$op,&mut frame)}{return false}}}
 call!(0);if !frame.valid{return false}let op=match frame.kind{0=>1,1=>4,2=>7,_=>return false};call!(op);if !frame.valid{return false}call!(op+1);
 let changed=if frame.kind==2{frame.length!=frame.candidate_length||frame.length!=0&&unsafe{std::slice::from_raw_parts(frame.data,frame.length)!=std::slice::from_raw_parts(frame.candidate,frame.candidate_length)}}else{frame.current!=frame.number};if !changed{return false}call!(op+2);true
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_options_member_copy(destination:*mut u8,source:*const u8,actual:usize,expected:usize){if actual==expected&&actual!=0&&!source.is_null(){unsafe{std::ptr::copy_nonoverlapping(source,destination,actual)}}}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexilla_category_size(count:i32)->usize{count.clamp(256,0x110000)as usize}
unsafe extern "C"{fn notex_scintilla_category(character:i32)->u8;}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexilla_category_lookup(dense:*const u8,length:usize,character:i32)->u8{if(character as usize)<length{unsafe{*dense.add(character as usize)}}else{unsafe{notex_scintilla_category(character)}}}
