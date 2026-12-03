//! GDI resource state, font mapping and surface initialization policies.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,x:f64}
#[repr(C)]pub struct LogFont{height:i32,weight:i32,charset:u32,quality:u32,italic:u32}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Gdi{context:*mut c_void,call:Call}
impl Gdi{
 fn q(&self,op:u32,mut v:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut v)}{Ok(v)}else{Err(())}}
 fn ask(&self,op:u32)->Result<Value,()>{self.q(op,Value::default())}
 fn a(&self,op:u32,a:isize)->Result<Value,()>{self.q(op,Value{a,..Value::default()})}
 fn s(&self,op:u32)->Result<isize,()>{Ok(self.ask(op)?.a)}
 fn clear(&self)->Result<(),()>{
  for index in 0..4{if self.a(0,index)?.a!=0{self.a(1,index)?;if index!=2{self.a(2,index)?;}self.a(3,index)?;}
if index!=2{self.a(4,index)?;}}
  if self.s(5)?!=0{self.ask(6)?;self.ask(7)?;self.ask(8)?;}Ok(())
 }
 fn run(&self,kind:u32,input:Value)->Result<isize,()>{match kind{
  0=>{self.ask(29)?;self.ask(30)?;self.q(31,input)?;self.ask(32)?;self.ask(33)?;self.ask(34)?;self.a(35,input.c)?;}
  1=>self.clear()?,2=>return Ok(isize::from(input.a==4)),3=>return Ok(isize::from(self.s(41)?!=0)),
  4=>{self.ask(28)?;self.ask(36)?;self.ask(30)?;self.ask(33)?;let dpi=self.s(40)?;self.a(35,dpi)?;}
  5=>{self.ask(28)?;self.ask(37)?;self.ask(33)?;let technology=self.s(38)?;let dpi=self.s(if technology!=1{39}else{40})?;self.a(35,dpi)?;}
  6=>{if self.s(9)?!=0{self.ask(10)?;self.ask(11)?;self.ask(12)?;}let width=self.q(13,input)?.a;let colour=input.a&0xff_ffff;self.q(if input.x>1.0{14}else{15},Value{a:width,b:colour,..Value::default()})?;self.ask(16)?;}
  7=>{if self.s(17)?!=0{self.ask(18)?;self.ask(19)?;self.ask(20)?;}self.a(21,input.a&0xff_ffff)?;self.ask(22)?;}
  8=>{if self.s(23)?==0{self.ask(24)?;}self.ask(if self.s(25)?!=0{26}else{27})?;}
  9=>return Ok(1),_=>return Err(())
 }Ok(0)}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_gdi_state(context:*mut c_void,kind:u32,input:*const Value,call:Call)->isize{Gdi{context,call}.run(kind,unsafe{input.read()}).unwrap_or(0)}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_gdi_font_quality(value:u32)->u32{match value&15{1=>3,2=>4,3=>5,_=>0}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_gdi_log_font(rounded:i32,weight:i32,charset:i32,italic:bool,quality:u32,out:*mut LogFont){unsafe{out.write(LogFont{height:rounded.wrapping_abs().wrapping_neg(),weight,charset:charset as u8 as u32,quality:notex_windows_gdi_font_quality(quality),italic:u32::from(italic)})};}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_gdi_default_dpi()->i32{96}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_gdi_font_owned(font:usize)->bool{font!=0}
type FontCall=unsafe extern "C" fn(*mut c_void,u32,*mut isize)->bool;
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_gdi_font_copy(context:*mut c_void,call:FontCall)->bool{let mut result=0;if !unsafe{call(context,0,&mut result)}{return false;}
if result!=0&&!unsafe{call(context,1,&mut result)}{return false;}true}
