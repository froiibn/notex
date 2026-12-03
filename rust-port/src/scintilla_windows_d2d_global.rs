//! Direct2D/DirectWrite loading, D3D fallback and typed factory dispatch policies.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,x:f64,y:f64}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Global{context:*mut c_void,call:Call}
impl Global{
 fn q(&self,op:u32,mut v:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut v)}{Ok(v)}else{Err(())}}
 fn get(&self,op:u32)->Result<Value,()>{self.q(op,Value::default())}
 fn a(&self,op:u32,a:isize)->Result<Value,()>{self.q(op,Value{a,..Value::default()})}
 fn run(&self,kind:u32,input:isize)->Result<isize,()>{match kind{
  0=>{let mut flags=0;if self.get(0)?.a!=0&& self.get(1)?.a!=0{flags=0x800;}self.a(2,flags)?;if self.get(3)?.a!=0{self.a(4,1)?;}self.a(5,flags)?;if self.get(6)?.a!=0{if(self.a(7,0)?.a as i32)>=0{self.a(8,4)?;}else{self.a(9,0)?;}}
if self.a(10,flags)?.a==0{self.get(11)?;}
if self.get(12)?.a==0{self.get(13)?;}}
  1=>{self.get(20)?;if self.get(21)?.a==0{return Ok(0x80004005u32 as i32 as isize);}let mut hr=0i32;for driver in[1,5]{hr=self.a(22,driver)?.a as i32;if hr>=0{break;}}if hr<0{self.a(23,hr as isize)?;return Ok(hr as isize);}hr=self.get(24)?.a as i32;if hr<0{self.a(25,hr as isize)?;}return Ok(hr as isize);}
  2=>{let _=self.get(30);self.get(31)?;return Ok(isize::from(self.get(32)?.a!=0&&self.get(33)?.a!=0));}
  3=>{for op in 40..45{self.get(op)?;}}
  4..=8=>{let operation=50+(kind-4)*2;let hr=self.get(operation)?.a as i32;if hr<0{self.get(operation+1)?;}}
  9=>{self.get(if input!=0{61}else{60})?;}
  10=>{self.get(if input!=0{63}else{62})?;}
  _=>return Err(())
 }Ok(0)}
}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_d2d_global(context:*mut c_void,kind:u32,input:isize,call:Call)->isize{Global{context,call}.run(kind,input).unwrap_or(0)}
