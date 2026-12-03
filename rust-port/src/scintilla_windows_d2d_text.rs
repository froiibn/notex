//! DirectWrite text rendering, cluster interpolation and byte-width mapping.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Rect{left:f64,top:f64,right:f64,bottom:f64}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,x:f64,y:f64,rect:Rect}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Text{context:*mut c_void,call:Call,text:*const u8,length:usize,positions:*mut f64}
impl Text{
 fn q(&self,op:u32,mut value:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut value)}{Ok(value)}else{Err(())}}
 fn get(&self,op:u32)->Result<Value,()>{self.q(op,Value::default())}
 fn a(&self,op:u32,a:isize)->Result<Value,()>{self.q(op,Value{a,..Value::default()})}
 fn wide(&self,page:isize)->Result<isize,()>{self.a(5,page)?;Ok(self.get(6)?.a)}
 fn common(&self,input:Value)->Result<(),()>{self.get(0)?;if self.get(1)?.a!=0&&self.get(2)?.a!=0&&self.get(3)?.a!=0{let page=if input.a!=0{input.a}else{self.get(4)?.a};self.wide(page)?;self.get(7)?;if input.b&4!=0{self.get(8)?;}let rect=self.get(30)?.rect;self.q(9,Value{x:(rect.right-rect.left)as f32 as f64,y:(rect.bottom-rect.top)as f32 as f64,..Value::default()})?;if self.get(10)?.a!=0{let placement=self.get(11)?;self.q(12,Value{x:placement.y-placement.x,..Value::default()})?;}
if input.b&4!=0{self.get(13)?;}}Ok(())}
 fn paint(&self,force:bool,transparent:bool,clipped:bool,input:Value)->Result<(),()>{if transparent{let mut any=false;for index in 0..self.length{if unsafe{self.text.add(index).read()}!=b' '{any=true;break;}}if !any{return Ok(());}}
  if self.get(2)?.a!=0{if !transparent{self.a(14,input.b)?;}self.a(15,input.a)?;self.q(16,Value{a:if force{65001}else{0},b:if transparent{0}else if clipped{6}else{2},..Value::default()})?;}Ok(())
 }
 fn measure(&self,force:bool)->Result<(),()>{self.get(0)?;let page=if force{65001}else{self.get(4)?.a};let units=self.wide(page)?;self.a(17,units)?;if(self.get(18)?.a as i32)<0{return Ok(());}
if page==65001{
  let mut index=0usize;let mut unit=0isize;while unit<units&&index<self.length{let count=crate::scintilla_unicode::lead_width(unsafe{self.text.add(index).read()});if count==4{unit+=1;}for _ in 0..count{if index>=self.length||unit>=units{break;}let width=self.a(19,unit)?.x;unsafe{self.positions.add(index).write(width)};index+=1;}unit+=1;}
  let last=if index>0{unsafe{self.positions.add(index-1).read()}}else{0.0};while index<self.length{unsafe{self.positions.add(index).write(last)};index+=1;}
 }else if self.a(20,page)?.a==0{self.get(22)?;for index in 0..(units as usize).min(self.length){let width=self.a(19,index as isize)?.x;unsafe{self.positions.add(index).write(width)};}}
 else{let mut unit=0isize;let mut index=0usize;while index<self.length&&unit<units{let width=self.a(19,unit)?.x;unsafe{self.positions.add(index).write(width)};let lead=self.q(21,Value{a:page,b:unsafe{self.text.add(index).read()}as isize,..Value::default()})?.a!=0;if lead{if index+1<self.length{let width=self.a(19,unit)?.x;unsafe{self.positions.add(index+1).write(width)};}index+=2;}else{index+=1;}unit+=1;}}Ok(())
 }
 fn width(&self,force:bool,average:bool)->Result<f64,()>{let mut width=1.0f32;self.get(0)?;if self.get(1)?.a!=0{if average{self.get(28)?;}else{let page=if force{65001}else{self.get(4)?.a};self.wide(page)?;self.get(23)?;}
if self.get(10)?.a!=0&&(self.get(24)?.a as i32)>=0{width=if average{self.get(26)?.x as f32/52.0f32}else{self.get(25)?.x as f32};}}Ok(width as f64)}
 fn run(&self,kind:u32,input:Value)->Result<f64,()>{match kind{
  0=>self.common(input)?,1=>self.paint(false,false,false,input)?,2=>self.paint(false,false,true,input)?,3=>self.paint(false,true,false,input)?,4=>self.measure(false)?,5=>return self.width(false,false),
  7=>self.paint(true,false,false,input)?,8=>self.paint(true,false,true,input)?,9=>self.paint(true,true,false,input)?,10=>self.measure(true)?,11=>return self.width(true,false),
  12..=15=>{self.get(0)?;let first=self.a(27,if kind==12||kind==15{0}else if kind==13{1}else{2})?.x as f32;return Ok(match kind{14=>first.floor()as f64,15=>{let second=self.a(27,1)?.x as f32;(first.ceil()+second.ceil())as f64},_=>first.ceil()as f64});}
  16=>return self.width(false,true),_=>return Err(())
 }Ok(0.0)}
 fn clusters(&self)->Result<i32,()>{if self.get(0)?.a==0{return Ok(0x80004005u32 as i32);}let units=self.get(1)?.a;let dest=self.get(2)?.a as *mut f64;for index in 0..units{unsafe{dest.offset(index).write(0.0)};}
  self.get(3)?;if self.get(4)?.a==0{return Ok(0x80004005u32 as i32);}self.get(5)?;let hr=self.get(6)?.a as i32;if hr<0{return Ok(hr);}let count=self.get(7)?.a;let dest=self.get(2)?.a as *mut f64;let mut position=0.0f64;let mut at=0isize;
  for cluster in 0..count{let metric=self.a(8,cluster)?;let length=metric.a as u32;let width=metric.x as f32;for in_cluster in 0..length{let proportion=(in_cluster+1)as f32/length as f32;unsafe{dest.offset(at).write(position+(width*proportion)as f64)};at+=1;}position+=width as f64;}
  self.a(9,at)?;Ok(0)
 }
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_d2d_text(context:*mut c_void,kind:u32,input:*const Value,text:*const u8,length:usize,positions:*mut f64,call:Call)->f64{Text{context,call,text,length,positions}.run(kind,unsafe{input.read()}).unwrap_or(0.0)}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_d2d_clusters(context:*mut c_void,call:Call)->i32{Text{context,call,text:core::ptr::null(),length:0,positions:core::ptr::null_mut()}.clusters().unwrap_or(0x80004005u32 as i32)}
