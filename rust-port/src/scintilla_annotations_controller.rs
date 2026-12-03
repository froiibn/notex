//! Annotation record conversion/capacity policy with native array ownership.
use std::ffi::{c_char,c_void};
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Header{pub style:i16,pub rows:i16,pub length:i32}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Layout{pub header:Header,pub size:usize}
#[repr(C)]#[derive(Default)]pub struct Frame{pub old:*mut u8,pub record:*mut u8,pub layout:Layout}
pub type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,*mut Frame,*mut isize)->bool;
unsafe extern "C"{
fn strlen(text:*const c_char)->usize;
fn notex_annotation_layout(length:usize,rows:usize,style:i16,out:*mut Layout)->bool;
fn notex_annotation_text_layout(text:*const u8,length:usize,style:i16,out:*mut Layout)->bool;
fn notex_annotation_write_record(record:*mut u8,layout:*const Layout,text:*const u8,styles:*const u8);
fn notex_annotation_write_styles(record:*mut u8,length:usize,styles:*const u8);
}
struct Annotation{context:*mut c_void,callback:Callback,frame:Frame}
impl Annotation{
fn q(&mut self,op:u32,a:isize)->Result<isize,()>{let mut out=0;if unsafe{(self.callback)(self.context,op,a,&mut self.frame,&mut out)}{Ok(out)}else{Err(())}}
fn header(&self)->Header{if self.frame.old.is_null(){Header::default()}else{unsafe{self.frame.old.cast::<Header>().read_unaligned()}}}
fn count(&mut self,line:isize)->Result<isize,()>{if let Some(count)=line.checked_add(1){Ok(count)}else{self.q(97,0)?;Err(())}}
fn build(&mut self,text:*const u8,styles:*const u8)->Result<(),()>{self.q(3,0)?;unsafe{notex_annotation_write_record(self.frame.record,&self.frame.layout,text,styles);}Ok(())}
fn resize(&mut self,style:i16,styles:*const u8)->Result<(),()>{let h=self.header();if !unsafe{notex_annotation_layout(h.length as usize,h.rows as usize,style,&mut self.frame.layout)}{self.q(99,0)?;return Err(());}let text=if self.frame.old.is_null(){std::ptr::null()}else{unsafe{self.frame.old.add(8)}};self.build(text,styles)}
fn run(&mut self,kind:u32,line:isize,style:i32,text:*const u8,styles:*const u8)->Result<(),()>{if line<0{return Ok(());}match kind{
0=>{if text.is_null(){if line<self.q(0,0)?{self.q(1,line)?;}return Ok(());}let style=self.q(2,line)? as i16;let length=unsafe{strlen(text.cast())};if !unsafe{notex_annotation_text_layout(text,length,style,&mut self.frame.layout)}{self.q(98,0)?;return Err(());}let count=self.count(line)?;self.build(text,std::ptr::null())?;self.q(4,count)?;self.q(5,line)?;},
1=>{let count=self.count(line)?;self.q(4,count)?;self.q(6,line)?;let style=style as i16;if self.frame.old.is_null()||(style==256&&self.header().style!=256){self.resize(style,std::ptr::null())?;self.q(5,line)?;}else{unsafe{self.frame.old.cast::<i16>().write_unaligned(style);}}},
2=>{let count=self.count(line)?;self.q(4,count)?;self.q(6,line)?;let h=self.header();if self.frame.old.is_null()||h.style!=256{self.resize(256,styles)?;self.q(5,line)?;}else{unsafe{notex_annotation_write_styles(self.frame.old,h.length as usize,styles);}}},_=>{}}Ok(())}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_annotations_controller(context:*mut c_void,kind:u32,line:isize,style:i32,text:*const u8,styles:*const u8,callback:Callback){let _=Annotation{context,callback,frame:Frame::default()}.run(kind,line,style,text,styles);}
