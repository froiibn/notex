//! Windows engine resource initialization/finalization and render selection.
use std::ffi::c_void;
type Native=unsafe extern "C" fn(*mut c_void,u32,isize,*mut isize)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_render_lifecycle(owner:*mut c_void,native:Native,kind:u32)->isize{
 let call=|op,arg|{let mut value=0;unsafe{native(owner,op,arg,&mut value)}.then_some(value)};
 let run=||->Option<isize>{match kind{
  0=>{
   for op in 0..=21{call(op,0)?;}
   let period=call(22,0)?;
   if period<0{call(23,0)?;}
   for op in 24..=30{call(op,0)?;}
   Some(0)
  }
  1=>{
   call(0,0)?;
   for reason in 0..=3{call(1,reason)?;}
   for op in 2..=4{call(op,0)?;}
   if call(5,0)?>=0{call(6,0)?;}
   Some(0)
  }
  2=>{if call(0,0)?!=0{call(1,0)?;call(2,0)?;}Some(0)}
  3=>{
   for slot in 0..3{if call(slot*2,0)?!=0{return call(slot*2+1,0);}}
   Some(0)
  }
  _=>None,
 }};run().unwrap_or(0)
}
#[unsafe(no_mangle)]
extern "C" fn notex_windows_scaled_rect(left:i32,top:i32,right:i32,bottom:i32,scale:i32)->u64{
 let width=right.wrapping_sub(left).wrapping_mul(scale) as u32;
 let height=bottom.wrapping_sub(top).wrapping_mul(scale) as u32;
 u64::from(width)|(u64::from(height)<<32)
}
