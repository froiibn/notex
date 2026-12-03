//! GDI text dispatch, UTF byte/UTF-16 advance mapping, metrics and clip state.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,x:f64}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Gdi{context:*mut c_void,call:Call,text:*const u8,length:usize,positions:*mut f64}
impl Gdi{
 fn q(&self,op:u32,mut v:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut v)}{Ok(v)}else{Err(())}}
 fn ask(&self,op:u32)->Result<Value,()>{self.q(op,Value::default())}
 fn a(&self,op:u32,a:isize)->Result<Value,()>{self.q(op,Value{a,..Value::default()})}
 fn s(&self,op:u32)->Result<isize,()>{Ok(self.ask(op)?.a)}
 fn wide(&self,page:isize)->Result<isize,()>{self.a(2,page)?;self.s(3)}
 fn common(&self,force:bool,flags:isize)->Result<(),()>{self.ask(0)?;let page=if force{65001}else{self.s(1)?};if page==65001{self.wide(page)?;self.a(11,flags)?;}else{self.a(12,flags)?;}Ok(())}
 fn measure(&self,force:bool)->Result<(),()>{
  for index in 0..self.length{unsafe{self.positions.add(index).write(0.0)};}
  self.ask(0)?;let page=if force{65001}else{self.s(1)?};let len=self.length as i32;
  let mut index=0_usize;
  if page==65001{
   let units=self.wide(page)?;self.a(4,units)?;if self.s(5)?==0{return Ok(());}let fit=self.s(7)?;let mut unit=0_isize;
   // The vendor assumes valid UTF-8. Guard malformed/truncated input here so
   // decoding replacement characters cannot index beyond text/UTF-16 advances.
   while unit<fit&&index<self.length{
    let count=crate::scintilla_unicode::lead_width(unsafe{self.text.add(index).read()});
    if count==4{unit+=1;}
    let at=unit.min((units-1).max(0));let width=if units>0{self.a(8,at)?.a as f64}else{0.0};
    for _ in 0..count{if index>=self.length{break;}
unsafe{self.positions.add(index).write(width)};index+=1;}
    unit+=1;
   }
  }else{
   self.a(4,len as isize)?;if self.a(6,len as isize)?.a==0{return Ok(());}let fit=self.s(7)?;
   while(index as isize)<fit{let width=self.a(8,index as isize)?.a as f64;unsafe{self.positions.add(index).write(width)};index+=1;}
  }
  if !force{self.ask(24)?;}
  let fit=self.s(7)?;let last=if fit>0{unsafe{self.positions.add(fit as usize-1).read()}}else{0.0};
  while index<self.length{unsafe{self.positions.add(index).write(last)};index+=1;}Ok(())
 }
 fn width(&self,force:bool)->Result<f64,()>{self.ask(0)?;let page=if force{65001}else{self.s(1)?};if page==65001{self.wide(page)?;self.ask(9)?;if !force{self.ask(24)?;}}else{self.a(10,(self.length as i32).min(65535)as isize)?;}Ok(self.ask(25)?.a as f64)}
 fn paint(&self,force:bool,transparent:bool,clipped:bool,input:Value)->Result<(),()>{
  if transparent{
   let mut present=false;for index in 0..self.length{if unsafe{self.text.add(index).read()}!=b' '{present=true;break;}}
   if !present{return Ok(());}self.a(13,input.a&0xff_ffff)?;self.a(15,1)?;self.a(if force{17}else{16},0)?;self.a(15,2)?;
  }else{self.a(13,input.a&0xff_ffff)?;self.a(14,input.b&0xff_ffff)?;self.a(if force{17}else{16},if clipped{6}else{2})?;}Ok(())
 }
 fn run(&self,kind:u32,input:Value)->Result<f64,()>{match kind{
  0=>self.common(false,input.a)?,1=>self.paint(false,false,false,input)?,2=>self.paint(false,false,true,input)?,3=>self.paint(false,true,false,input)?,
  4=>self.measure(false)?,5=>return self.width(false),6=>self.common(true,input.a)?,7=>self.paint(true,false,false,input)?,8=>self.paint(true,false,true,input)?,9=>self.paint(true,true,false,input)?,10=>self.measure(true)?,11=>return self.width(true),
  12..=16=>{self.ask(0)?;let metrics=self.ask(18)?;return Ok(match kind{12=>metrics.a as f64,13=>metrics.b as f64,14=>metrics.c as f64,15=>metrics.d as f64,_=>metrics.x});}
  17=>{self.ask(19)?;self.ask(20)?;},18=>{self.ask(21)?;},19=>{self.ask(22)?;},20=>return Ok(self.a(23,input.a)?.a as f64),_=>return Err(())
 }Ok(0.0)}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_gdi_text(context:*mut c_void,kind:u32,input:*const Value,text:*const u8,length:usize,positions:*mut f64,call:Call)->f64{Gdi{context,call,text,length,positions}.run(kind,unsafe{input.read()}).unwrap_or(0.0)}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_gdi_layout()->*mut c_void{core::ptr::null_mut()}
