//! Surface creation and the editor-to-view geometry boundary.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Rect{left:f64,top:f64,right:f64,bottom:f64}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,x:f64,y:f64,rect:Rect}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Editor{context:*mut c_void,call:Call}
impl Editor{
 fn q(&self,op:u32,mut v:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut v)}{Ok(v)}else{Err(())}}
 fn ask(&self,op:u32)->Result<Value,()>{self.q(op,Value::default())}
 fn a(&self,op:u32,a:isize)->Result<Value,()>{self.q(op,Value{a,..Value::default()})}
 fn s(&self,op:u32)->Result<isize,()>{Ok(self.ask(op)?.a)}
 fn run(&self,kind:u32,input:Value)->Result<Value,()>{let mut out=Value::default();match kind{
  0|1=>{if self.s(0)?==0{return Ok(out);}let technology=if kind==1&&input.a!=0{input.b}else{self.s(2)?};self.a(1,technology)?;let id=self.s(0)?;self.a(if kind==0{3}else{4},id)?;self.ask(5)?;}
  2=>{self.ask(6)?;self.a(7,input.a)?;out.a=1;if self.s(8)?!=0&&self.s(9)?!=0{self.ask(10)?;out.a=self.s(11)?;}}
  3=>{let rect=self.ask(12)?.rect;self.ask(13)?;self.ask(6)?;out=self.q(14,Value{a:input.c,rect,..Value::default()})?;}
  4=>{let point=self.ask(15)?;out.a=(point.x as i32).wrapping_sub(self.s(16)?as i32).wrapping_add(self.s(17)?as i32)as isize;}
  5=>{
   self.ask(13)?;self.ask(6)?;let mut rect=self.ask(12)?.rect;let origin=self.ask(18)?;
   rect.left-=origin.x;rect.right-=origin.x;rect.top-=origin.y;rect.bottom-=origin.y;
   if input.a&1!=0{
    if !(input.x>=rect.left&&input.x<=rect.right&&input.y>=rect.top&&input.y<=rect.bottom){out.a= -1;return Ok(out);}
    if input.x<(self.s(16)?as f64)||input.y<0.0{out.a= -1;return Ok(out);}
   }
   let point=self.q(19,input)?;out=self.q(20,Value{a:input.a,x:point.x,y:point.y,rect,..Value::default()})?;
  }
  6=>{self.ask(13)?;if input.a>=self.s(21)?{out.a=self.s(22)?;return Ok(out);}self.ask(6)?;out=self.q(23,input)?;}
  7=>{let row=(input.y as i32)/(self.s(24)?as i32);let line=row as isize+self.s(25)?;out.a=self.a(26,line)?.a;}
  8=>{self.ask(6)?;out.a=self.a(27,input.a)?.a;}
  9=>{self.ask(13)?;self.ask(6)?;out=self.a(28,input.a)?;}
  10=>{self.ask(13)?;self.ask(6)?;let position=self.q(29,input)?.a;out.a=if position== -1{input.a}else{position};}
  _=>return Err(())
 }Ok(out)}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_editor_surface_geometry(context:*mut c_void,kind:u32,input:*const Value,out:*mut Value,call:Call)->bool{match(Editor{context,call}).run(kind,unsafe{input.read()}){Ok(value)=>{unsafe{out.write(value)};true},Err(())=>false}}
