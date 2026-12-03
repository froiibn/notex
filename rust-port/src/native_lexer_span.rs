//! Adapter read spans, lookahead bytes, style ranges and Finder mark bounds.
use std::ffi::{c_char,c_void};
use crate::native_lexer_policy::Lookup;
#[repr(C)]#[derive(Default)]pub struct Frame{pub text:*mut u8,pub styles:*mut u8,pub width:*mut isize,pub length:isize,pub segment:usize,pub encoding:i32}
pub type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut Frame,*mut isize)->bool;
struct Span{context:*mut c_void,callback:Callback,frame:Frame}
impl Span{fn q(&mut self,op:u32,a:isize,b:isize)->Result<isize,()>{let mut out=0;if unsafe{(self.callback)(self.context,op,a,b,&mut self.frame,&mut out)}{Ok(out)}else{Err(())}}
fn styles(&mut self,start:usize,count:usize)->Result<(),()>{for index in 0..count{let style=self.q(2,start.wrapping_add(index) as isize,0)? as u8;unsafe{*self.frame.styles.add(index)=style;}}Ok(())}
fn run(&mut self,kind:u32,a:usize,b:usize,c:usize,style:i32)->Result<isize,()>{
if kind==9{let length=self.q(20,0,0)?;let line=a as isize;if line<0||line>=length{return Ok(-1);}let count=self.q(21,line,0)? as usize;return Ok(count.min(b) as isize);}
self.q(0,0,0)?;match kind{
0=>{let length=self.frame.length as usize;let available=if a<length{b.min(length-a)}else{0};if available!=0{self.q(1,a as isize,available as isize)?;}
if b>available{unsafe{self.frame.text.add(available).write_bytes(0,b-available);}}self.styles(a,c)?;},
1..=4=>{let has_next=a.wrapping_add(b)<self.frame.length as usize;self.q(1,a as isize,b.wrapping_add(has_next as usize) as isize)?;if !has_next{unsafe{*self.frame.text.add(b)=0;}}let count=match kind{1=>if self.frame.styles.is_null(){0}else{b},2=>b.wrapping_add(1),3=>b,_=>0};self.styles(a,count)?;},
5=>{let start=a as isize;let length=(b as isize).min(self.frame.length).wrapping_sub(start);if start<0||length<=0{return Ok(0);}let count=(length as usize).min(c);self.q(1,start,count as isize)?;return Ok(count as isize);},
6=>{let position=match c{
0=>if a>self.frame.segment{Some(a.wrapping_sub(1))}else{None},
1=>{let last=(a as isize).min(self.frame.length.wrapping_sub(1));if last>=0&&last as usize>=self.frame.segment{Some(last as usize)}else{None}},
2=>{let end=(a as isize).min(self.frame.length);if end>self.frame.segment as isize{Some(end.wrapping_sub(1) as usize)}else{None}},
3=>Some(a.wrapping_sub(1)),4=>Some(a.wrapping_add(b)),_=>None};if let Some(position)=position{self.q(3,position as isize,style as isize)?;}},
7=>{let end=if (a as isize)<self.frame.length{a as isize}else{self.frame.length.wrapping_sub(1)};self.q(3,end,c as isize)?;self.q(4,0,0)?;let mut position=end.wrapping_sub(2);while position>=0{let found=self.q(5,position,0)? as i32;if found!=c as i32{return Ok(found as isize);}position-=1;}return Ok(style as isize);},
8=>{if self.frame.encoding!=0{return self.q(6,a as isize,0);}
if !self.frame.width.is_null(){unsafe{*self.frame.width=1;}}return self.q(7,a as isize,0);},
10|13=>{self.q(8,a as isize,0)?;self.q(9,a as isize,0)?;if kind==13{self.q(3,a as isize,style as isize)?;}},
11=>{let end=if (a as isize)>=self.frame.length{self.frame.length.wrapping_sub(1)}else{a as isize};self.q(3,end,style as isize)?;self.q(10,b as isize,0)?;},_=>{}}Ok(0)}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_span(context:*mut c_void,kind:u32,a:usize,b:usize,c:usize,style:i32,callback:Callback)->isize{Span{context,callback,frame:Frame::default()}.run(kind,a,b,c,style).unwrap_or(0)}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_span_keyword(token:*const c_char,count:i32,base:i32,fallback:i32,context:*const c_void,lookup:Lookup)->i32{for slot in 0..count{if unsafe{lookup(context,slot,token)}{return base.wrapping_add(slot);}}fallback}
#[repr(C)]pub struct Clamp{pub valid:bool,pub count:usize}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_span_clamp(start:usize,length:isize,size:usize,out:*mut Clamp){let valid=start<=size&&length>=0;unsafe{*out=Clamp{valid,count:if valid{(length as usize).min(size-start)}else{0}};}}
