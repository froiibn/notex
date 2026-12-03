//! Loader ownership sequencing and remaining position-cache adapter policies.
use std::ffi::c_void;
#[repr(C)]
pub struct Request{capacity:isize,bytes:*const u8,length:isize,eol:u8,unstyled:bool,option:i32,status:i32,result:*mut c_void}
#[unsafe(no_mangle)]
extern "C" fn notex_utf8_loader_failure_status()->i32{1}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_utf8_loader_control(method:i32,step:*mut usize,r:*mut Request)->i32{
 let current=unsafe{step.read()};
 let operations:&[i32]=match method{
  0=>{if current==0{unsafe{(*r).option=if (*r).unstyled{0x101}else{0};}}&[0,1,2,3,4]},
  1=>&[5],2=>&[6,7,8,9,10],3=>&[11],4=>&[12],_=>&[],
 };
 if let Some(&operation)=operations.get(current){unsafe{step.write(current+1);}operation}else{-1}
}
#[unsafe(no_mangle)]
extern "C" fn notex_position_native_hash(text:usize,style:usize,unicode:bool)->usize{text^(style.wrapping_shl(1))^(unicode as usize)}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_position_surface_measure(ctx:*mut c_void,unicode:bool,call:unsafe extern "C" fn(*mut c_void,u32)->bool)->bool{unsafe{call(ctx,if unicode{1}else{0})}}
