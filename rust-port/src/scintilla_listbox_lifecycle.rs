//! Completion-list lifecycle, font/codepage, delegate, colours and redraw policy.
use std::ffi::c_void;
use crate::scintilla_listbox_geometry::{Rect,Point};
#[repr(C)] #[derive(Default)]pub struct Frame{pub rect:Rect,pub point:Point,pub integer:i32,pub flag:bool}
#[repr(C)]pub struct Defaults{pub line_height:i32,pub visible_rows:i32,pub average_width:u32,pub maximum_width:u32,pub dpi:u32,pub frame_style:u32,pub device_scale:f32}
pub type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,*mut Frame,*mut isize)->bool;
struct List{context:*mut c_void,callback:Callback,frame:*mut Frame}
impl List{
fn q(&mut self,op:u32,a:isize)->Result<isize,()>{let mut out=0;if unsafe{(self.callback)(self.context,op,a,self.frame,&mut out)}{Ok(out)}else{Err(())}}
fn run(&mut self,kind:u32,a:isize)->Result<isize,()>{match kind{
0=>{if self.q(11,0)?!=0{self.q(12,0)?;self.q(13,0)?;}self.q(20,0)?;},
1=>{if self.q(10,0)?!=0{if self.q(11,0)?!=0{self.q(12,0)?;self.q(13,0)?;}self.q(14,0)?;self.q(15,0)?;self.q(16,0)?;let code=if self.q(17,0)?!=0{65001}else{self.q(18,0)?};self.q(19,code)?;self.q(20,0)?;}},
2=>{self.q(40,0)?;let code=if self.q(17,0)?!=0{65001}else{0};self.q(19,code)?;self.q(41,0)?;self.q(42,0)?;self.q(43,0)?;self.q(44,0)?;if self.q(45,0)?!=0{self.q(46,0)?;}self.q(47,0)?;self.q(48,0)?;self.q(49,0)?;},
3|4=>{if self.q(60,0)?!=0{self.q(61,if kind==3{1}else{0})?;}},
5=>{self.q(70,a)?;if a!=0{self.q(71,0)?;}},
6=>{self.q(80,0)?;self.q(81,0)?;self.q(82,0)?;},
7=>{self.q(90,0)?;let r=unsafe{(*self.frame).rect};unsafe{(*self.frame).point=Point{x:(r.right as i32).wrapping_sub(r.left as i32) as f64,y:(r.bottom as i32).wrapping_sub(r.top as i32) as f64};}},
8=>{return if self.q(100,0)?!=0{Ok((self.q(101,0)? as u32|0xff000000) as isize)}else{self.q(102,a)};},
9=>{self.q(110,0)?;self.q(111,0)?;return Ok((self.q(112,0)?!=0) as isize);},
10 if self.q(113,0)?!=0=> {self.q(114,0)?;},_=>{}}Ok(0)}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_listbox_lifecycle(context:*mut c_void,kind:u32,a:isize,callback:Callback,frame:*mut Frame)->isize{List{context,callback,frame}.run(kind,a).unwrap_or(0)}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_listbox_defaults(out:*mut Defaults){unsafe{*out=Defaults{line_height:10,visible_rows:9,average_width:8,maximum_width:1,dpi:96,frame_style:0x40000,device_scale:1.};}}
