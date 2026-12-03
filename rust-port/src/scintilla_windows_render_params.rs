//! Monitor, font smoothing and DPI refresh control for Windows rendering.
use std::ffi::c_void;
type Native=unsafe extern "C" fn(*mut c_void,u32,isize,*mut isize)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_render_params(owner:*mut c_void,native:Native,force:u32)->isize{
 let call=|op,arg|{let mut value=0;unsafe{native(owner,op,arg,&mut value)}.then_some(value)};
 let run=||->Option<isize>{
  if call(0,0)?==0&&call(1,0)?==0{return Some(0);}
  call(2,0)?;let monitor=call(3,0)?;
  if force==0&&monitor==call(4,0)?&&call(5,0)?!=0{return Some(0);}
  if call(6,0)?<0{return Some(0);}
  if call(7,0)?>=0&&call(8,0)?!=0&&call(9,0)?!=0{
   let contrast=call(10,0)? as u32;
   if (1000..=2200).contains(&contrast){let gamma=contrast as f32/1000.0;call(11,gamma.to_bits() as isize)?;}
  }
  call(12,0)?;
  let next=f32::from_bits(call(13,0)? as u32);
  let previous=f32::from_bits(call(14,0)? as u32);
  if previous!=next{call(15,0)?;call(16,0)?;}
  call(17,0)?;call(18,0)?;Some(1)
 };run().unwrap_or(0)
}
