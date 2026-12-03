//! Native surface ownership with Rust paint/repaint and target-loss control.
use std::ffi::c_void;
type Native=unsafe extern "C" fn(*mut c_void,u32,isize,*mut isize)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_paint(owner:*mut c_void,native:Native,kind:u32)->isize{
 let call=|op,arg|{let mut value=0;unsafe{native(owner,op,arg,&mut value)}.then_some(value)};
 let run=||->Option<isize>{match kind{
  0=>{
   if call(0,0)?!=0{
    call(1,0)?;if call(2,0)?!=0{call(3,0)?;call(4,0)?;}
   }else if call(5,0)?!=0{
    call(6,0)?;call(7,0)?;
    if call(8,0)?!=0{
     call(9,0)?;if call(2,0)?!=0{
      call(10,0)?;call(11,0)?;call(3,0)?;call(4,0)?;
      let result=call(12,0)?;
      if result==call(13,0)?{call(14,0)?;return Some(0);}
      if call(15,0)?!=0&&call(16,0)?!=0{let result=call(17,0)?;if result<0{call(14,0)?;return Some(0);}}
     }
    }
   }
   Some(1)
  }
  1=>{
   let popup=call(0,0)?;call(1,0)?;call(2,0)?;call(3,0)?;call(4,0)?;call(5,0)?;call(6,0)?;
   if call(7,0)?==0{call(8,0)?;}
   call(9,0)?;
   if call(10,0)?!=0{call(11,0)?;call(12,0)?;}
   if call(13,0)?!=0{call(14,0)?;call(15,0)?;}
   call(16,0)?;call(17,popup)?;Some(0)
  }
  2=>{
   call(0,0)?;call(1,0)?;call(2,0)?;
   if call(3,0)?!=0{call(4,0)?;}else if call(5,0)?!=0{
    call(6,0)?;let retained=call(7,0)?;let result=call(8,retained)?;
    if result<0{call(9,0)?;return Some(0);}
    call(10,0)?;if call(11,0)?!=0{call(12,0)?;call(13,0)?;}
   }
   call(14,0)?;call(15,0)?;call(16,0)?;
   if call(17,0)?!=0&&call(11,0)?!=0{call(18,0)?;}
   call(9,0)?;Some(0)
  }
  3=>{
   if call(0,0)?!=0&&call(1,0)?!=0{call(2,0)?;}
   Some(0)
  }
  _=>None,
 }};run().unwrap_or(0)
}
