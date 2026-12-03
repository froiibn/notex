//! D3D/DXGI/D2D factory sequencing and failure recovery.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void,u32,isize,*mut isize)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_render_creation(owner:*mut c_void,native:Native,kind:u32)->isize{
 let call=|op,arg|{let mut value=0;unsafe{native(owner,op,arg,&mut value)}.then_some(value)};
 let run=||->Option<isize>{match kind{
  0=>{
   if call(0,0)?!=0{return call(1,0);}
   let result=call(2,0)?;if result<0{return Some(result);}
   let result=call(3,0)?;if result<0{call(4,result)?;return Some(result);}
   let result=call(5,0)?;if result<0{call(6,result)?;return Some(result);}Some(0)
  }
  1=>{
   call(0,0)?;let result=call(1,0)?;if result<0{return Some(result);}
   let result=call(2,0)?;if result<0{return Some(result);}call(3,0)?;Some(0)
  }
  2=>{
   call(0,0)?;
   for operation in 1..=4{let result=call(operation,0)?;if result<0{return Some(result);}}
   call(5,0)?;Some(0)
  }
  3=>{
   call(0,0)?;
   if call(1,0)?!=0{
    let result=call(2,0)?;if result<0{call(3,result)?;call(4,0)?;}
   }else if call(5,0)?!=0{
    let result=call(6,0)?;
    if result>=0{let result=call(7,0)?;if result<0{call(8,result)?;}else{let result=call(9,0)?;if result<0{call(10,result)?;call(4,0)?;}}}
   }else{
    call(11,0)?;let retained=call(12,0)?;
    let result=call(13,retained)?;if result<0{call(14,result)?;call(4,0)?;}
   }
   Some(0)
  }
  _=>None,
 }};run().unwrap_or(0)
}
