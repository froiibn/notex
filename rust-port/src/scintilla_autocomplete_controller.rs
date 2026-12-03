//! Completion lifecycle and selection policy around the existing Rust matcher.
use std::ffi::{c_char,c_void};
#[repr(C)]#[derive(Default)]pub struct Frame{pub matrix:*const i32,pub count:usize}
#[repr(C)]pub struct Defaults{pub separator:u8,pub type_separator:u8,pub cancel_at_start:bool,pub auto_hide:bool,pub image_scale:f32,pub width:i32,pub height:i32,pub behaviour:i32,pub ordering:i32,pub options:i32}
pub type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut Frame,*mut isize)->bool;
pub type Item=unsafe extern "C" fn(*mut c_void,i32)->*const c_char;
unsafe extern "C"{fn notex_autocomplete_select(word:*const c_char,matrix:*const i32,count:usize,ordering:i32,ignore:bool,respect:bool,context:*mut c_void,get:Item)->i32;}
struct Completion{context:*mut c_void,callback:Callback,frame:Frame}
impl Completion{
fn q(&mut self,op:u32,a:isize,b:isize)->Result<isize,()>{let mut out=0;if unsafe{(self.callback)(self.context,op,a,b,&mut self.frame,&mut out)}{Ok(out)}else{Err(())}}
fn run(&mut self,kind:u32,a:isize,b:isize,word:*const c_char,item:Item)->Result<(),()>{match kind{
0=>{if self.q(0,0,0)?!=0{self.q(1,0,0)?;}self.q(2,0,0)?;self.q(3,0,0)?;self.q(4,0,0)?;self.q(5,1,0)?;self.q(6,b,0)?;self.q(7,a,0)?;},
1=>{self.q(8,a,0)?;if a!=0{self.q(9,0,0)?;}},
2=>{if self.q(10,0,0)?!=0{self.q(4,0,0)?;self.q(11,0,0)?;self.q(5,0,0)?;}},
3=>{let length=(self.q(19,0,0)? as i32).max(0) as usize;self.q(20,0,0)?;let count=self.frame.count.min(length);let ordering=self.q(21,0,0)? as i32;let ignore=self.q(22,0,0)?!=0;let respect=self.q(23,0,0)?==0;
let location=unsafe{notex_autocomplete_select(word,self.frame.matrix,count,ordering,ignore,respect,self.context,item)};
self.q(25,0,0)?;if location>=0||self.q(26,0,0)?==0{self.q(9,location as isize,0)?;}else{self.q(1,0,0)?;}},
4 if self.q(12,0,0)?!=0=> {self.q(11,0,0)?;},_=>{}}Ok(())}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_autocomplete_controller(context:*mut c_void,kind:u32,a:isize,b:isize,word:*const c_char,callback:Callback,item:Item){let _=Completion{context,callback,frame:Frame::default()}.run(kind,a,b,word,item);}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_autocomplete_defaults(out:*mut Defaults){unsafe{*out=Defaults{separator:b' ',type_separator:b'?',cancel_at_start:true,auto_hide:true,image_scale:1.,width:100,height:100,behaviour:0,ordering:0,options:0};}}
