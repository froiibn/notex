//! Shared lexer factory, lifetime, option forwarding and fold invocation policy.
use std::ffi::c_void;
#[repr(C)]#[derive(Default)]pub struct Range{pub start:usize,pub length:isize,pub style:i32}
#[repr(C)]#[derive(Default)]pub struct Frame{pub range:Range}
pub type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut Frame,*mut isize)->bool;
unsafe extern "C"{fn notex_lexer_fold_range(start:usize,length:isize,style:i32,line:isize,previous:usize,previous_style:i32,out:*mut Range);fn notex_lexer_word_index(index:i32,count:i32)->bool;}
struct Lexer{context:*mut c_void,callback:Callback,frame:Frame}
impl Lexer{fn q(&mut self,op:u32,a:isize,b:isize)->Result<isize,()>{let mut out=0;if unsafe{(self.callback)(self.context,op,a,b,&mut self.frame,&mut out)}{Ok(out)}else{Err(())}}
fn run(&mut self,kind:u32,a:isize,b:isize,c:isize)->Result<isize,()>{match kind{
0=>{return if self.q(0,0,0)?!=0{self.q(1,0,0)}else{self.q(2,0,0)};},
1=>{if self.q(3,0,0)?!=0{self.q(4,0,0)?;}},
2=>{if self.q(5,0,0)?==0{return Ok(0);}let line=self.q(6,0,0)?;let previous=if line>0{self.q(7,line-1,0)? as usize}else{a as usize};let style=if line>0&&previous>0{self.q(8,previous.wrapping_sub(1) as isize,0)? as i32}else{0};unsafe{notex_lexer_fold_range(a as usize,b,c as i32,line,previous,style,&mut self.frame.range);}self.q(9,0,0)?;},
3|4=>{let count=self.q(10,0,0)?;for index in 0..count{self.q(if kind==3{11}else{12},index,0)?;}},
5=>return Ok(if self.q(13,0,0)?!=0{0}else{-1}),
6=>{let count=self.q(10,0,0)? as i32;if !unsafe{notex_lexer_word_index(a as i32,count)}{return Ok(-1);}return Ok(if self.q(14,a,0)?!=0{0}else{-1});},
7=>{return if self.q(20,0,0)?!=0{self.q(21,a,0)}else{Ok(b)};},
8=>{let count=self.q(40,0,0)?;for index in 0..count{self.q(41,index,0)?;}self.q(42,0,0)?;self.q(43,0,0)?;self.q(44,0,0)?;},
9|10=>{if kind==10&&self.q(50,0,0)?==0{return Ok(0);}self.q(51,0,0)?;self.q(if kind==9{52}else{53},0,0)?;self.q(54,0,0)?;},_=>{}}Ok(0)}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_base_controller(context:*mut c_void,kind:u32,a:isize,b:isize,c:isize,callback:Callback)->isize{Lexer{context,callback,frame:Frame::default()}.run(kind,a,b,c).unwrap_or(0)}
