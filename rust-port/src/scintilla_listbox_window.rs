//! Win32 completion-popup message routing and exception/fallback contracts.
use std::ffi::c_void;
pub type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut isize)->bool;
struct Window{context:*mut c_void,callback:Callback}
impl Window{
fn q(&mut self,op:u32,a:isize,b:isize)->Result<isize,()>{let mut out=0;if unsafe{(self.callback)(self.context,op,a,b,&mut out)}{Ok(out)}else{Err(())}}
fn child(&mut self,message:u32,lparam:isize)->Result<Option<isize>,()>{match message{
20=>return Ok(Some(1)),33=>return Ok(Some(3)),513=>{let hit=self.q(40,0,0)? as usize;if (hit>>16)&0xffff==0{self.q(41,(hit&0xffff) as isize,0)?;self.q(42,0,0)?;}return Ok(Some(0))},
514|519=>return Ok(Some(0)),515=>{self.q(43,0,0)?;return Ok(Some(0))},_=>{}}
let _=lparam;if self.q(44,0,0)?!=0{return self.q(45,0,0).map(Some);}Ok(None)}
fn outer(&mut self,message:u32,wparam:isize,lparam:isize)->Result<isize,()>{match message{
1=>{self.q(1,0,0)?;self.q(2,0,0)?;self.q(3,0,0)?;},
5=>if self.q(0,0,0)?!=0{self.q(4,0,0)?;self.q(5,0,0)?;self.q(6,(lparam as usize&0xffff) as isize,((lparam as usize>>16)&0xffff) as isize)?;let selected=self.q(7,0,0)?;self.q(8,selected,0)?;self.q(5,1,0)?;},
15=>{self.q(9,0,0)?;},273=>{self.q(10,0,0)?;},44=>{let height=self.q(28,0,0)?;self.q(11,height,0)?;},43=>{self.q(12,0,0)?;},
2=>{self.q(13,0,0)?;self.q(14,0,0)?;return self.q(15,0,0)},20=>return Ok(1),
36=>{self.q(16,0,0)?;self.q(17,0,0)?;},33=>return Ok(3),132=>return self.q(18,0,0),161=>{self.q(19,wparam,0)?;return Ok(0)},
512=>{if self.q(20,0,0)?==0{return self.q(15,0,0);}self.q(21,0,0)?;},
514|31=>{if self.q(20,0,0)?!=0{self.q(20,0,1)?;self.q(22,0,0)?;}return self.q(15,0,0)},
522=>{if self.q(23,0,0)?!=0{let rows=self.q(24,0,0)? as i32;let lines=rows.wrapping_sub(1).clamp(1,3).wrapping_mul(self.q(25,0,0)? as i32);let top=(self.q(26,0,0)? as i32).wrapping_add(lines).max(0);self.q(27,top as isize,0)?;}},
_=>return self.q(15,0,0)}Ok(0)}
fn run(&mut self,kind:u32,message:u32,wparam:isize,lparam:isize)->Result<isize,()>{match kind{
0=>self.outer(message,wparam,lparam),
1=>{match self.child(message,lparam){Ok(Some(result))=>Ok(result),other=>{if other.is_err(){self.q(99,0,0)?;}self.q(15,0,0)}}},
2=>{if message==1{self.q(60,0,0)?;self.q(61,0,0)?;}
if self.q(62,0,0)?!=0{self.q(63,0,0)}else{self.q(15,0,0)}},
3=>{self.q(64,0,0)?;if self.q(65,0,0)?!=0{self.q(66,0,0)}else{self.q(15,0,0)}},_=>Ok(0)}}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_listbox_window(context:*mut c_void,kind:u32,message:u32,wparam:isize,lparam:isize,callback:Callback)->isize{Window{context,callback}.run(kind,message,wparam,lparam).unwrap_or(0)}
