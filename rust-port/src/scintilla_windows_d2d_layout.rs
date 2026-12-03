//! DirectWrite per-character formatting, representation and hit-test policies.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:usize,b:usize,c:usize,d:usize,x:f64,y:f64}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
unsafe extern "C"{fn notex_scintilla_utf16_length(text:*const u8,length:usize)->usize;fn notex_scintilla_utf8_position(text:*const u8,length:usize,position:usize)->usize;}
struct Layout{context:*mut c_void,call:Call}
impl Layout{
 fn q(&self,op:u32,mut v:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut v)}{Ok(v)}else{Err(())}}
 fn get(&self,op:u32)->Result<Value,()>{self.q(op,Value::default())}
 fn a(&self,op:u32,a:usize)->Result<Value,()>{self.q(op,Value{a,..Value::default()})}
 fn position(&self,text:Value,position:usize)->usize{(unsafe{notex_scintilla_utf16_length(text.a as *const u8,text.b.min(position))})as u32 as usize}
 fn formats(&self)->Result<(),()>{let representations=self.get(10)?.a;let text=self.get(11)?;let mut tabs=0usize;for index in 0..text.b{if unsafe{(text.a as *const u8).add(index).read()}==b'\t'{tabs+=1;}}self.a(12,representations.wrapping_add(tabs))?;
  let mut byte_position=0usize;let mut layout_position=0u32;
  while byte_position<self.get(1)?.a{let byte=self.a(13,byte_position)?.a as u8;let byte_count=crate::scintilla_unicode::lead_width(byte).max(1);let units=if byte_count<4{1}else{2};self.q(14,Value{a:layout_position as usize,b:units,..Value::default()})?;let mut width=self.a(15,byte_position)?.x;
   if width==0.0&&self.a(13,byte_position)?.a==9{let point=self.a(16,layout_position as usize)?.x;let tab=self.q(17,Value{x:point,..Value::default()})?.x;width=tab-point;}
   if width>0.0{self.q(18,Value{x:width,..Value::default()})?;self.get(19)?;}
   if self.a(20,byte_position)?.a==0{self.get(21)?;return Ok(());}let family_length=self.get(22)?.a;self.a(23,family_length)?;if(self.a(24,family_length.wrapping_add(1))?.a as i32)>=0{self.get(25)?;}
   let size=self.get(26)?.x;self.q(27,Value{x:size,..Value::default()})?;let weight=self.get(28)?.a;self.a(29,weight)?;let style=self.get(30)?.a;self.a(31,style)?;
   let locale_length=self.get(32)?.a;self.a(33,locale_length)?;if(self.a(34,locale_length.wrapping_add(1))?.a as i32)>=0{self.get(35)?;}let stretch=self.get(36)?.a;self.a(37,stretch)?;if(self.get(38)?.a as i32)>=0{self.get(39)?;}
   byte_position=byte_position.wrapping_add(byte_count);layout_position=layout_position.wrapping_add(units as u32);self.get(40)?;
  }Ok(())
 }
 fn run(&self,kind:u32,input:Value)->Result<Value,()>{let mut result=Value::default();match kind{
  0=>{if self.get(0)?.a==0||self.get(1)?.a==0{return Ok(result);}self.get(2)?;self.get(3)?;if self.get(4)?.a==0{return Ok(result);}self.get(5)?;let size=self.get(6)?;self.q(7,Value{x:size.x as f32 as f64,y:size.y as f32 as f64,..Value::default()})?;if self.get(8)?.a==0{return Ok(result);}self.get(9)?;}
  1=>self.formats()?,
  2=>{let text=self.get(100)?;result.a=self.position(text,input.a);}
  3=>{if self.get(50)?.a==0{return Ok(result);}self.q(51,Value{x:input.x as f32 as f64,..Value::default()})?;let caret=self.get(52)?;let position=if caret.a!=0{self.a(53,caret.b)?;let hit=self.get(54)?;if input.a!=0{hit.a}else{hit.a.wrapping_add(hit.b)}}else{caret.b};let text=self.get(60)?;result.a=unsafe{notex_scintilla_utf8_position(text.a as *const u8,text.b,position)};}
  4=>{if self.get(50)?.a==0{return Ok(result);}let text=self.get(60)?;let position=self.position(text,input.a);result.x=self.a(61,position)?.x;}
  5=>{if self.get(50)?.a==0||input.a==input.b{return Ok(result);}let text=self.get(60)?;let start=self.position(text,input.a)as u32;let text=self.get(60)?;let end=self.position(text,input.b)as u32;let length=end.abs_diff(start);self.a(62,2)?;self.q(63,Value{a:start as usize,b:length as usize,c:2,..Value::default()})?;let count=self.get(64)?.a;if count==0{return Ok(result);}
if self.get(65)?.a<count{self.a(66,count)?;self.q(63,Value{a:start as usize,b:length as usize,c:count,..Value::default()})?;}
   let mut index=0usize;while index<self.get(64)?.a{let metric=self.a(67,index)?;self.q(68,Value{x:metric.x,y:(metric.x as f32+metric.y as f32)as f64,..Value::default()})?;index+=1;}
  }
  6=>{self.get(80)?;self.get(81)?;let data=self.get(82)?;for index in 0..data.b{let ptr=unsafe{(data.a as *mut u16).add(index)};if unsafe{ptr.read()}==9{unsafe{ptr.write(88)};}}}
  _=>return Err(())
 }Ok(result)}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_d2d_layout(context:*mut c_void,kind:u32,input:*const Value,out:*mut Value,call:Call)->bool{match(Layout{context,call}).run(kind,unsafe{input.read()}){Ok(value)=>{unsafe{out.write(value)};true},Err(())=>false}}
