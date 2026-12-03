//! Top-level accessor/cursor operation ordering; native buffers and strings stay native.
use std::ffi::c_void;
#[repr(C)]#[derive(Default)]pub struct Frame{pub position:usize,pub limit:usize,pub start:usize,pub buffer:*mut u8,pub cache:*mut u8,pub output:*mut u8,pub capacity:usize,pub cache_start:*mut isize,pub cache_end:*mut isize,pub valid:*mut isize,pub segment:*mut usize,pub state:i32}
pub type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut Frame,*mut isize)->bool;
unsafe extern "C"{
fn notex_accessor_window(position:isize,length:isize,start:*mut isize,end:*mut isize);
fn notex_accessor_range(start:usize,end:usize,length:usize,output:*mut u8,capacity:usize,cache:*const u8,cache_start:isize,cache_end:isize)->usize;
fn notex_accessor_lower(text:*mut u8,capacity:usize);
fn notex_accessor_colour_length(start:usize,position:usize)->usize;
fn notex_accessor_colour(buffer:*mut u8,valid:*mut isize,segment:*mut usize,count:usize,style:i32)->bool;
fn notex_context_colour_position(position:usize,length:usize)->usize;
}
struct Access{context:*mut c_void,callback:Callback,frame:Frame}
impl Access{fn q(&mut self,op:u32,a:isize,b:isize)->Result<isize,()>{let mut out=0;if unsafe{(self.callback)(self.context,op,a,b,&mut self.frame,&mut out)}{Ok(out)}else{Err(())}}
fn run(&mut self,kind:u32,a:isize,b:isize)->Result<(),()>{match kind{
0=>{self.q(0,0,0)?;let count=unsafe{notex_accessor_colour_length(*self.frame.segment,a as usize)};if count==0{return Ok(());}
if (unsafe{*self.frame.valid} as usize).wrapping_add(count)>=4000{self.q(1,0,0)?;}
if unsafe{notex_accessor_colour(self.frame.buffer,self.frame.valid,self.frame.segment,count,b as i32)}{self.q(2,count as isize,b)?;}},
1=>{self.q(0,0,0)?;let count=unsafe{notex_accessor_range(a as usize,b as usize,self.frame.limit,self.frame.output,self.frame.capacity,self.frame.cache,*self.frame.cache_start,*self.frame.cache_end)};if count!=usize::MAX{self.q(3,a,count as isize)?;}},
2=>{let level=self.q(4,a,0)?;if level!=b{self.q(5,a,b)?;}},
3=>{self.q(20,a,0)?;self.q(21,a,0)?;let previous=self.q(22,-1,0)?;self.q(23,previous,0)?;self.q(24,0,0)?;self.q(25,0,0)?;self.q(24,0,0)?;},
4|5=>{self.q(0,0,0)?;let end=unsafe{notex_context_colour_position(self.frame.position,self.frame.limit)};self.q(26,end as isize,self.frame.state as isize)?;if kind==4{self.q(27,0,0)?;}else{self.q(28,a,0)?;}},
6=>{self.q(29,0,0)?;self.q(30,a,0)?;},
7=>{self.q(0,0,0)?;let start=self.frame.start;let count=self.frame.position.wrapping_sub(start);self.q(31,count as isize,0)?;self.q(if b==1{32}else{33},start as isize,0)?;},
8=>{self.q(0,0,0)?;unsafe{notex_accessor_window(a,self.frame.limit as isize,self.frame.cache_start,self.frame.cache_end);}let start=unsafe{*self.frame.cache_start};let count=unsafe{*self.frame.cache_end}.wrapping_sub(start);self.q(6,start,count)?;let length=unsafe{*self.frame.cache_end}.wrapping_sub(unsafe{*self.frame.cache_start});if (0..=4000).contains(&length){unsafe{*self.frame.cache.add(length as usize)=0;}}},
9=>{self.q(0,0,0)?;self.q(7,a,b)?;unsafe{notex_accessor_lower(self.frame.output,self.frame.capacity);}},_=>{}}Ok(())}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_lexer_access_controller(context:*mut c_void,kind:u32,a:isize,b:isize,callback:Callback){let _=Access{context,callback,frame:Frame::default()}.run(kind,a,b);}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_cache_origin()->isize{0x7fffffff}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_document_owner(owner:*mut c_void,encoding:i32)->*mut c_void{if encoding==0{std::ptr::null_mut()}else{owner}}

#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_relative_origin()->usize{usize::MAX}
#[unsafe(no_mangle)]pub extern "C" fn notex_lexer_initial_width()->isize{1}
