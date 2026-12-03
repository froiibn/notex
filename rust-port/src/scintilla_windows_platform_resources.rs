//! Bitmap, window and menu lifetime policy and registry value acceptance.
use std::ffi::c_void;
type Native=unsafe extern "C" fn(*mut c_void,u32,isize,*mut isize)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_platform_resources(owner:*mut c_void,native:Native,kind:u32)->isize{
 let call=|op,arg|{let mut value=0;unsafe{native(owner,op,arg,&mut value)}.then_some(value)};
 let run=||->Option<isize>{match kind{
  0=>{let bitmap=call(0,0)?;if call(1,0)?!=0{call(2,0)?;}Some(bitmap)}
  1=>{call(0,0)?;call(1,0)?;if call(2,0)?==0{return Some(0);}call(3,0)?;if call(4,0)?==0{return Some(0);}call(5,0)?;Some(0)}
  2=>{
   if call(0,0)?!=0{call(1,0)?;}call(2,0)?;
   if call(3,0)?!=0{call(4,0)?;}call(5,0)?;
   if call(6,0)?!=0{call(7,0)?;}call(8,0)?;Some(0)
  }
  3=>{let bitmap=call(0,0)?;if call(1,0)?!=0{call(2,0)?;call(3,0)?;}Some(bitmap)}
  4|5=>{if call(0,0)?!=0{call(1,0)?;}call(2,0)?;Some(0)}
  6=>{if call(0,0)?!=0{call(1,0)?;}Some(0)}
  7=>{let visible=call(0,0)?!=0;call(1,if visible{4}else{0})?;Some(0)}
  8=>{Some(isize::from(call(0,0)?==0&&call(1,0)?==4))}
  _=>None,
 }};run().unwrap_or(0)
}
