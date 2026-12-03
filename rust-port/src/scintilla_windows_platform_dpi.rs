//! Windows DPI capability detection, monitor context and legacy fallbacks.
use std::ffi::c_void;
type Native=unsafe extern "C" fn(*mut c_void,u32,isize,*mut isize)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_platform_dpi(owner:*mut c_void,native:Native,kind:u32)->isize{
 let call=|op,arg|{let mut value=0;unsafe{native(owner,op,arg,&mut value)}.then_some(value)};
 let run=||->Option<isize>{match kind{
  0=>{
   for op in 0..=5{call(op,0)?;}
   if call(6,0)?!=0{call(7,0)?;}else{call(8,0)?;call(9,0)?;call(10,0)?;}
   for op in 11..=13{call(op,0)?;}
   if call(14,0)?!=0{call(15,0)?;call(16,0)?;}
   Some(0)
  }
  1=>{
   if call(0,0)?==0{return call(1,0);}
   call(2,0)?;call(3,0)?;let monitor=call(4,0)?;call(5,0)?;Some(monitor)
  }
  2=>{
   if call(0,0)?!=0{
    call(1,0)?;
    if call(2,0)?!=0{
     call(3,0)?;call(4,0)?;
     if call(5,0)?==0{let percent=call(6,0)? as i32;return Some((percent as f32/100.0).to_bits() as isize);}
    }
   }
   Some(1.0f32.to_bits() as isize)
  }
  3=>{
   if call(0,0)?!=0{return call(1,0);}
   if call(2,0)?!=0{call(3,0)?;if call(4,0)?==0{return call(5,0);}}
   call(6,0)
  }
  4=>{
   if call(0,0)?!=0{return call(1,0);}
   let value=call(2,0)?;
   if call(3,0)?==call(4,0)?{Some(value)}else{call(5,value)}
  }
  5=>{if call(0,0)?!=0{call(1,0)?;}else{call(2,0)?;}Some(0)}
  6=>{
   if call(0,0)?==0{if call(1,0)?!=0{call(2,0)?;}call(3,0)?;}
   call(4,0)?;Some(0)
  }
  _=>None,
 }};run().unwrap_or(0)
}
