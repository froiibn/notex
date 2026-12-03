//! Remaining runtime policies from Lexilla inline headers.
use std::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Frame{pub start:isize,pub end:isize,pub valid:isize,pub style_start:isize,pub buffer:*const u8,pub styles:*const u8,pub encoding:i32}
pub type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut Frame,*mut isize)->bool;
struct Accessor{context:*mut c_void,callback:Callback,frame:Frame}
impl Accessor{fn q(&mut self,op:u32,a:isize,b:isize)->Result<isize,()>{let mut out=0;if unsafe{(self.callback)(self.context,op,a,b,&mut self.frame,&mut out)}{Ok(out)}else{Err(())}}
fn outside(&self,p:isize)->bool{p<self.frame.start||p>=self.frame.end}
fn run(&mut self,kind:u32,a:isize,b:isize,c:isize,d:isize)->Result<isize,()>{match kind{
0|1=>{if self.outside(a){self.q(1,a,0)?;self.q(0,0,0)?;if kind==1&&self.outside(a){return Ok(b);}}let index=a.wrapping_sub(self.frame.start);Ok(unsafe{*self.frame.buffer.wrapping_offset(index)} as std::ffi::c_char as isize)},
2=>{if (a as u8)>=0x80&&self.frame.encoding==2{self.q(10,a,0)}else{Ok(0)}},
3=>{let index=a.wrapping_sub(self.frame.style_start);if index>=0&&index<self.frame.valid{Ok(unsafe{*self.frame.styles.add(index as usize)} as isize)}else{self.q(2,a,0)}},
4=>{if self.frame.valid>0{self.q(3,0,0)?;self.q(0,0,0)?;self.q(4,self.frame.style_start.wrapping_add(self.frame.valid),0)?;}Ok(0)},
5=>{self.q(6,a,0)?;self.q(7,a,0)?;Ok(0)},
6=>{self.q(8,c,0)?;self.q(9,a,b.wrapping_sub(a))?;let _=d;Ok(0)},_=>Ok(0)}}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_inline(context:*mut c_void,kind:u32,a:isize,b:isize,c:isize,d:isize,callback:Callback,frame:*const Frame)->isize{Accessor{context,callback,frame:unsafe{*frame}}.run(kind,a,b,c,d).unwrap_or(0)}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_inline_offset(position:usize,offset:isize)->isize{position.wrapping_add(offset as usize) as isize}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_inline_difference(position:usize,start:usize)->isize{position.wrapping_sub(start) as isize}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_inline_context(kind:u32,a:usize,b:usize,c:i32,d:i32)->bool{match kind{0=>a<b,1=>a as isize==b as isize,2=>a as i32==c as u8 as i32,3=>a as i32==c as u8 as i32&&b as i32==d as u8 as i32,_=>false}}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_inline_fold(kind:u32,a:i32,b:i32)->i32{match kind{0=>a>>16,1=>a|b.wrapping_shl(16),2=>a|a.wrapping_shl(16),3=>a.max(b),_=>0}}
