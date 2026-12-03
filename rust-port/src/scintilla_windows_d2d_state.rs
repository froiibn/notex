//! Direct2D target lifecycle, clipping, brush and font-rendering policies.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Rect{left:f64,top:f64,right:f64,bottom:f64}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,x:f64,y:f64,rect:Rect}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Target{context:*mut c_void,call:Call}
impl Target{
 fn q(&self,op:u32,mut value:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut value)}{Ok(value)}else{Err(())}}
 fn get(&self,op:u32)->Result<Value,()>{self.q(op,Value::default())}
 fn a(&self,op:u32,a:isize)->Result<Value,()>{self.q(op,Value{a,..Value::default()})}
 fn run(&self,kind:u32,input:Value)->Result<isize,()>{match kind{
  0=>{self.a(40,0)?;self.a(16,15)?;self.a(6,96)?;self.a(32,1)?;self.get(0)?;let hr=self.q(1,Value{a:3,x:input.a as i32 as f32 as f64,y:input.b as i32 as f32 as f64,..Value::default()})?.a as i32;
   if hr>=0{self.get(2)?;self.get(3)?;self.get(4)?;}self.get(5)?;self.a(6,input.c)?;}
  1=>{self.get(7)?;if self.get(8)?.a!=0{while self.get(9)?.a!=0{self.get(10)?;self.get(11)?;}if self.get(12)?.a!=0{self.get(13)?;}}self.get(14)?;self.get(15)?;}
  2=>{self.a(16,15)?;let dpi=self.get(17)?.a;self.a(6,dpi)?;}
  3=>return Ok(i32::from(matches!(input.a,0|2|3|4|5))as isize),
  4=>return Ok(self.get(8)?.a),
  5=>{self.get(18)?;self.get(19)?;}
  6=>{self.get(18)?;self.get(19)?;self.get(20)?;self.get(3)?;}
  7=>{if self.get(8)?.a!=0{let colour=input.a as u32;if self.get(21)?.a!=0{self.a(22,colour as isize)?;}else if(self.a(23,colour as isize)?.a as i32)<0{self.get(7)?;}}}
  8=>{if self.get(24)?.a!=input.a&&self.get(25)?.a!=0{self.a(16,input.a)?;let mode=quality(input.a as u32);if mode==1&&self.get(26)?.a!=0{self.get(27)?;}else if self.get(28)?.a!=0{self.get(29)?;}self.a(30,mode as isize)?;}}
  9=>{let dpi=self.get(31)?.x as f32;self.a(32,(dpi/96.0f32)as i32 as isize)?;}
  10=>return Ok(self.get(33)?.a),
  11=>{let dpi=self.get(34)?.a;return Ok(self.q(35,Value{a:input.a,b:dpi,c:72,..Value::default()})?.a);}
  12=>{if self.get(8)?.a!=0{self.q(36,input)?;self.get(37)?;}}
  13=>{if self.get(8)?.a!=0{self.get(38)?;self.get(10)?;self.get(11)?;}}
  14=>{if self.get(8)?.a!=0{self.get(39)?;}}
  _=>return Err(())
 }Ok(0)}
}
fn quality(value:u32)->u32{match value&15{1=>3,2=>2,3=>1,_=>0}}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_d2d_quality(value:u32)->u32{quality(value)}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_d2d_default(slot:u32)->i32{match slot{0=>0,1=>15,2=>96,3=>1,_=>0}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_d2d_state(context:*mut c_void,kind:u32,input:*const Value,call:Call)->isize{Target{context,call}.run(kind,unsafe{input.read()}).unwrap_or(0)}
