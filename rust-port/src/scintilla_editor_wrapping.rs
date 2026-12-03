//! Editor wrapping scopes, parallel line scheduling and height updates.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Rect{left:f64,top:f64,right:f64,bottom:f64}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,x:f64,y:f64,rect:Rect}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Editor{context:*mut c_void,call:Call}
impl Editor{
 fn q(&self,op:u32,mut value:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut value)}{Ok(value)}else{Err(())}}
 fn ask(&self,op:u32)->Result<Value,()>{self.q(op,Value::default())}
 fn a(&self,op:u32,a:isize)->Result<Value,()>{self.q(op,Value{a,..Value::default()})}
 fn ab(&self,op:u32,a:isize,b:isize)->Result<Value,()>{self.q(op,Value{a,b,..Value::default()})}
 fn s(&self,op:u32)->Result<isize,()>{Ok(self.ask(op)?.a)}
 fn annotation_height(&self,line:isize,base:isize)->Result<isize,()>{Ok(if self.s(5)?!=0{base+self.a(6,line)?.a}else{base})}
 fn run(&self,kind:u32,input:Value)->Result<bool,()>{match kind{
  0=>Ok(self.s(0)?!=0),
  1=>{if self.ab(1,input.a,input.b)?.a!=0{self.ask(2)?;}
if self.s(0)?!=0&&self.s(3)?!=0{self.ask(4)?;}Ok(false)}
  2=>{let mut height=1;if self.a(7,input.a)?.a!=0{self.ask(8)?;height=self.s(9)?;}height=self.annotation_height(input.a,height)?;Ok(self.ab(10,input.a,height)?.a!=0)}
  3=>self.block(input.a,input.b),
  4=>self.lines(input.a),
  _=>Err(())
 }}
 fn block(&self,first:isize,end:isize)->Result<bool,()>{
  let count=end.wrapping_sub(first)as usize;self.a(11,count as isize)?;
  let mut threads=count.min(self.s(12)?as usize);if self.s(13)?==0{threads=1;}let multi=threads>1;
  self.ask(14)?;
  let caret=self.s(15)?;let top=self.s(16)?;let screen=self.s(17)?+1;let level=self.s(18)?;
  self.q(19,Value{a:caret,b:top,c:screen,d:level,..Value::default()})?;
  self.q(20,Value{a:threads as isize,b:first,c:count as isize,d:isize::from(multi),..Value::default()})?;
  let short=self.a(21,1)?.x*threads as f64;
  self.a(22,200)?;
  for index in 0..count{
   if self.a(23,index as isize)?.a==0{
    let line=first.wrapping_add(index as isize);let length=self.a(24,line)?.a;
    if self.a(25,line)?.a!=0{self.a(26,line)?;}else{self.ab(27,line,length)?;}
    self.a(28,0)?;self.a(29,index as isize)?;self.ask(30)?;
   }
  }
  let long=self.a(21,0)?.x;let starts=self.ab(31,first.wrapping_add(count as isize),first)?;
  let bytes=starts.a.wrapping_sub(starts.b)as usize;
  let mut wraps=0;
  for index in 0..count{
   let line=first.wrapping_add(index as isize);let base=self.a(23,index as isize)?.a;
   let height=self.annotation_height(line,base)?;if self.ab(10,line,height)?.a!=0{wraps+=1;}self.a(32,line)?;
  }
  self.q(33,Value{a:bytes as isize,x:short+long,..Value::default()})?;Ok(wraps>0)
 }
 fn lines(&self,mut scope:isize)->Result<bool,()>{
  let mut good_top=self.s(34)?;let mut occurred=false;
  if self.s(0)?==0{
   if self.s(35)?!=0x7ff_ffff{
    self.a(36,0x7ff_ffff)?;let mut line=0;while line<self.s(37)?{let height=self.annotation_height(line,1)?;self.ab(10,line,height)?;line+=1;}occurred=true;
   }self.ask(38)?;
  }else if self.s(3)?!=0{
   let total=self.s(37)?;let start=self.s(39)?;self.a(40,start.min(total))?;
   if self.s(4)?==0{scope=0;}
   let mut first=self.s(39)?;let total=self.s(37)?;let mut end=self.s(41)?.min(total);
   let top=self.s(34)?;let doc_top=self.a(42,top)?.a;
   let scroll=if self.s(43)?!=0{let v=self.ask(44)?;(v.a,v.b)}else{let top=self.s(34)?;let display=self.a(45,doc_top)?.a;(doc_top,top-display)};
   if scope==1{
    let total=self.s(37)?;let start=self.s(39)?;first=(doc_top-5).clamp(start,total);end=doc_top;
    let mut lines=self.s(17)?+1;
    let actions=self.q(46,Value{x:0.1,..Value::default()})?.a.clamp(0x2000,0x200000);
    let last=self.ab(47,first,actions)?.a;let maximum=last.min(self.s(48)?);
    while end<maximum&&lines>0{if self.a(49,end)?.a!=0{lines-=1;}end+=1;}
    if first>self.s(41)?||end<self.s(39)?{return Ok(false);}
   }else if scope==2{
    let actions=self.q(46,Value{x:0.01,..Value::default()})?.a.clamp(0x200,0x20000);end=self.ab(47,first,actions)?.a;
   }
   let total=self.s(37)?;let end_need=self.s(41)?.min(total);end=end.min(end_need);
   let position=self.a(50,end)?.a;self.a(51,position)?;
   if first<end{
    let mut area=self.ask(52)?.rect;area.left=self.s(53)?as f64;area.right-=self.s(54)?as f64;self.a(36,(area.right-area.left)as i32 as isize)?;
    self.ask(55)?;if self.s(56)?!=0{occurred=self.ab(57,first,end)?.a!=0;good_top=self.ab(58,scroll.0,scroll.1)?.a;}self.ask(59)?;
   }
   if self.s(39)?>=end_need{self.ask(38)?;self.ask(60)?;}
  }
  if occurred{self.a(61,1)?;self.ask(62)?;let max=self.s(63)?;self.a(64,good_top.clamp(0,max))?;self.ask(65)?;self.a(61,0)?;}
  Ok(occurred)
 }
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_editor_wrapping(context:*mut c_void,kind:u32,input:*const Value,call:Call)->bool{Editor{context,call}.run(kind,unsafe{input.read()}).unwrap_or(false)}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_editor_wrap_worker(context:*mut c_void,first:isize,count:usize,multi:bool,call:Call)->bool{
 let e=Editor{context,call};let result=(||{
  e.a(0,200)?;
  loop{
   let index=e.s(1)?as usize;if index>=count{break;}let line=first.wrapping_add(index as isize);let length=e.a(2,line)?.a;
   if length<4000{
    if e.a(3,line)?.a!=0{e.a(if multi{4}else{9},line)?;}else{e.ab(5,line,length)?;}
    e.a(6,isize::from(multi))?;e.a(7,index as isize)?;e.ask(8)?;
   }
  }Ok::<(),()>(())
 })();result.is_ok()
}
