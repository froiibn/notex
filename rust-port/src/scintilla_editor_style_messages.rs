//! Style protocol dispatch, scalar conversion and invisible UTF-8 representation copying.
use core::ffi::c_void;
type Call=unsafe extern "C" fn(*mut c_void,u32,isize,*mut isize)->bool;
struct Editor{context:*mut c_void,call:Call}
impl Editor{
 fn q(&self,op:u32,value:isize)->Result<isize,()>{let mut out=0;if unsafe{(self.call)(self.context,op,value,&mut out)}{Ok(out)}else{Err(())}}
 fn set(&self,message:u32,value:isize)->Result<isize,()>{
  self.q(0,0)?;
  match message{
   2051=>{self.q(1,((value as u32&0xff_ffff)|0xff00_0000)as i32 as isize)?;}
   2052=>{self.q(2,((value as u32&0xff_ffff)|0xff00_0000)as i32 as isize)?;}
   2053=>{self.q(3,if value!=0{700}else{400})?;}
   2063=>{self.q(3,value as i32 as isize)?;}
   2258=>{self.q(4,value as i32 as isize)?;}
   2054=>{self.q(5,isize::from(value!=0))?;}
   2057=>{self.q(6,isize::from(value!=0))?;}
   2055=>{self.q(7,value.wrapping_mul(100)as i32 as isize)?;}
   2061=>{self.q(7,value as i32 as isize)?;}
   2056=>{if value!=0{self.q(8,value)?;}}
   2059=>{self.q(9,isize::from(value!=0))?;}
   2060=>{self.q(10,value as i32 as isize)?;}
   2066=>{self.q(11,value as i32 as isize)?;self.q(22,0)?;}
   2074=>{self.q(12,isize::from(value!=0))?;}
   2256=>{
    let output=self.q(20,0)?as *mut u8;let classified=self.q(21,value)?;let mut copied=0;
    if classified&8==0{let length=(classified&7)as usize;while copied<length&&copied<4{unsafe{output.add(copied).write((value as *const u8).add(copied).read())};copied+=1;}}
    unsafe{output.add(copied).write(0)};
   }
   2099=>{self.q(13,isize::from(value!=0))?;}
   2409=>{self.q(14,isize::from(value!=0))?;}
   2254=>{self.q(15,isize::from(value!=0))?;}
   _=>{}
  }
  self.q(23,0)?;Ok(0)
 }
 fn get(&self,message:u32,value:isize)->Result<isize,()>{
  self.q(0,0)?;
  Ok(match message{
   2481=>self.q(101,0)?&0xff_ffff,2482=>self.q(102,0)?&0xff_ffff,
   2483=>isize::from(self.q(103,0)?>400),2064=>self.q(103,0)?,2259=>self.q(104,0)?,
   2484=>self.q(105,0)?,2487=>self.q(106,0)?,2485=>self.q(107,0)?/100,2062=>self.q(107,0)?,
   2486=>self.q(108,value)?,2488=>self.q(109,0)?,2489=>self.q(110,0)?,2490=>self.q(111,0)?,
   2491=>self.q(112,0)?,2492=>self.q(113,0)?,2257=>self.q(120,value)?,2493=>self.q(114,0)?,2255=>self.q(115,0)?,_=>0
  })
 }
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_editor_style_message(context:*mut c_void,set:bool,message:u32,value:isize,call:Call)->isize{
 let editor=Editor{context,call};if set{editor.set(message,value)}else{editor.get(message,value)}.unwrap_or(0)
}
