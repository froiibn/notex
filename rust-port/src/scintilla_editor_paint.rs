//! Main editor paint/print/scrollbar orchestration; native adapters own surfaces.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Rect{left:f64,top:f64,right:f64,bottom:f64}
impl Rect{fn intersects(self,o:Self)->bool{self.right>o.left&&self.left<o.right&&self.bottom>o.top&&self.top<o.bottom}}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,x:f64,y:f64,rect:Rect}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Editor{context:*mut c_void,call:Call}
impl Editor{
 fn q(&self,op:u32,mut value:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut value)}{Ok(value)}else{Err(())}}
 fn ask(&self,op:u32)->Result<Value,()>{self.q(op,Value::default())}
 fn a(&self,op:u32,a:isize)->Result<Value,()>{self.q(op,Value{a,..Value::default()})}
 fn ab(&self,op:u32,a:isize,b:isize)->Result<Value,()>{self.q(op,Value{a,b,..Value::default()})}
 fn s(&self,op:u32)->Result<isize,()>{Ok(self.ask(op)?.a)}
 fn r(&self,op:u32,rect:Rect)->Result<Value,()>{self.q(op,Value{rect,..Value::default()})}
 fn margin(&self)->Result<(),()>{
  if self.s(0)?==0{return Ok(());}self.ask(1)?;self.ask(2)?;if self.s(3)?==0{return Ok(());}
  let mut margin=self.ask(4)?.rect;let origin=self.ask(5)?;margin.top-=origin.y;margin.bottom-=origin.y;margin.left=0.0;margin.right=self.s(0)?as f64;
  if !self.ask(11)?.rect.intersects(margin){return Ok(());}
  self.ask(if self.s(6)?!=0{7}else{8})?;self.ask(9)?;
  let area=self.ask(11)?.rect;if margin.bottom>area.bottom{margin.bottom=area.bottom;}
if margin.top<area.top{margin.top=area.top;}
  self.r(12,margin)?;if self.s(6)?!=0{self.ask(13)?;self.r(14,margin)?;}Ok(())
 }
 fn pixmaps(&self)->Result<(),()>{
  self.ask(15)?;self.ask(16)?;
  if self.s(6)?!=0&&!(self.s(17)?!=0&&self.s(18)?!=0){
   let client=self.ask(4)?.rect;let height=self.s(19)?;self.ab(20,(client.right-client.left)as i32 as isize,height)?;
   let width=self.s(0)?;self.ab(21,width,(client.bottom-client.top)as i32 as isize)?;
  }Ok(())
 }
 fn paint(&self)->Result<(),()>{
  self.ask(23)?;self.ask(1)?;if self.s(24)?==2{return Ok(());}self.ask(25)?;self.ask(26)?;
  let client=self.ask(4)?.rect;if self.s(27)?!=0{self.ask(1)?;}
  if self.s(28)?!=0&&self.s(29)?!=0{return Ok(());}self.ask(2)?;if self.s(30)?==0{return Ok(());}
  if self.s(6)?==0{self.ask(31)?;}
  if self.s(24)?!=2{
   if self.s(32)?!=0{self.ask(77)?;let mut right=client;right.left=right.right-self.s(33)?as f64;if self.ask(11)?.rect.intersects(right){self.r(34,right)?;}}
   else{let mut left=self.ask(11)?.rect;left.left=0.0;left.right=left.left+self.s(35)?as f64;if self.ask(11)?.rect.intersects(left){self.r(34,left)?;}}
  }
  if self.s(24)?==2{
   if self.s(36)?!=0&&self.s(37)?!=0{let top=self.s(38)?;self.a(39,top)?;}
   if self.s(6)?==0{self.ask(40)?;}return Ok(());
  }
  self.r(41,client)?;
  if self.s(42)?!=0&&self.s(43)?!=0&&self.s(44)?>self.s(45)?{
   let width=self.s(44)?;self.a(46,width)?;if self.s(47)?==0{self.ab(48,50,5)?;}
  }
  if self.s(6)?==0{self.ask(40)?;}self.ask(49)?;Ok(())
 }
 fn format(&self,input:Value)->Result<isize,()>{
  if input.c==0{return Ok(0);}let legacy=input.a==input.d;
  if legacy{self.ask(50)?;self.ask(51)?;self.ask(52)?;}else{self.ask(53)?;self.ask(54)?;}
  if self.s(55)?==0||self.s(56)?==0{return Ok(0);}
  Ok(self.a(if legacy{57}else{58},isize::from(input.b!=0))?.a)
 }
 fn scrollbars(&self)->Result<(),()>{
  self.ask(1)?;let maximum=self.s(63)?;let page=self.s(64)?;
  let modified=self.ab(65,maximum+page-1,page)?.a!=0;if modified{self.ask(66)?;}
  let max=self.s(63)?;if self.s(67)?>max{
   let max=self.s(63)?;let top=self.s(67)?;self.a(68,top.clamp(0,max))?;self.ask(69)?;self.ask(70)?;
  }
  if modified&&self.s(29)?==0{self.ask(70)?;}Ok(())
 }
 fn run(&self,kind:u32,input:Value)->Result<isize,()>{
  match kind{
   0=>self.margin()?,1=>self.pixmaps()?,2=>self.paint()?,3=>return self.format(input),
   4=>{self.ask(1)?;self.ask(59)?;if self.s(55)?!=0{return Ok(self.ask(60)?.a);}return Ok(1);}
   5=>{if self.s(61)?==0{self.ask(62)?;}}
   6=>self.scrollbars()?,
   7=>{self.ask(71)?;self.ask(72)?;if self.s(36)?!=0{let mut area=self.ask(4)?.rect;area.left=self.s(75)?as f64;area.right-=self.s(33)?as f64;if self.s(73)?as f64!=area.right-area.left{self.ask(74)?;self.ask(70)?;}}}
   _=>return Err(())
  }Ok(0)
 }
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_editor_paint(context:*mut c_void,kind:u32,input:*const Value,call:Call)->isize{Editor{context,call}.run(kind,unsafe{input.read()}).unwrap_or(0)}
