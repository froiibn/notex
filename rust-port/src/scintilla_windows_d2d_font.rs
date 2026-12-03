//! DirectWrite font construction/fallback, metrics, HFONT conversion and guards.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,x:f64,y:f64}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Font{context:*mut c_void,call:Call}
impl Font{
 fn q(&self,op:u32,mut v:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut v)}{Ok(v)}else{Err(())}}
 fn get(&self,op:u32)->Result<Value,()>{self.q(op,Value::default())}
 fn a(&self,op:u32,a:isize)->Result<Value,()>{self.q(op,Value{a,..Value::default()})}
 fn run(&self,kind:u32,input:isize)->Result<isize,()>{match kind{
  0=>{self.q(13,Value{x:2.0,y:1.0,..Value::default()})?;self.get(0)?;self.get(1)?;let descriptor=self.get(2)?;let request=Value{a:(descriptor.a as i32).clamp(1,999)as isize,b:if descriptor.b!=0{2}else{0},c:(descriptor.c as i32).clamp(1,9)as isize,x:descriptor.x as f32 as f64,..Value::default()};let mut hr=self.q(3,request)?.a as i32;
   if hr==0x80070057u32 as i32{hr=self.q(4,request)?.a as i32;}
if hr>=0{self.a(5,1)?;self.get(6)?;if self.get(7)?.a!=0{let hr=self.a(8,2)?.a as i32;if hr>=0{let metrics=self.get(9)?;self.q(10,Value{x:metrics.x,y:(metrics.y as f32-metrics.x as f32)as f64,..Value::default()})?;if(self.get(11)?.a as i32)>=0{let values=self.get(14)?;self.q(15,Value{x:(values.y as f32-values.x as f32)as f64,..Value::default()})?;}}self.a(12,1)?;}}
  }
  1=>{if self.get(20)?.a==0{return Ok(0);}
if(self.get(21)?.a as i32)<0{return Ok(0);}let weight=self.get(22)?.a;let italic=self.get(23)?.a==2;let size=self.get(24)?.x as f32;return Ok(self.q(25,Value{a:weight,b:isize::from(italic),c:(size as i32).wrapping_neg()as isize,..Value::default()})?.a);}
  2=>{let charset=self.get(30)?.a;if input!=65001&&charset!=0{return Ok(self.q(31,Value{a:charset,b:input,..Value::default()})?.a);}return Ok(input);}
  3=>{let exists=self.get(40)?.a;self.get(41)?;if exists==0{self.get(42)?;}}
  _=>return Err(())
 }Ok(0)}
}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_d2d_font(context:*mut c_void,kind:u32,input:isize,call:Call)->isize{Font{context,call}.run(kind,input).unwrap_or(0)}
