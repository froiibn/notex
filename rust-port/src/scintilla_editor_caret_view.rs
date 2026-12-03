//! Caret visibility, scroll application and up/down navigation controllers.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Rect{left:f64,top:f64,right:f64,bottom:f64}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,x:f64,y:f64,rect:Rect}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Editor{context:*mut c_void,call:Call}
impl Editor{
 fn q(&self,op:u32,mut v:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut v)}{Ok(v)}else{Err(())}}
 fn ask(&self,op:u32)->Result<Value,()>{self.q(op,Value::default())}
 fn a(&self,op:u32,a:isize)->Result<Value,()>{self.q(op,Value{a,..Value::default()})}
 fn ab(&self,op:u32,a:isize,b:isize)->Result<Value,()>{self.q(op,Value{a,b,..Value::default()})}
 fn s(&self,op:u32)->Result<isize,()>{Ok(self.ask(op)?.a)}
 fn move_inside(&self,ensure:bool)->Result<(),()>{
  let client=self.ask(0)?.rect;let point=self.ask(1)?;
  let target=if point.y<client.top{Some(client.top as i32)}else if point.y+self.s(2)?as f64-1.0>client.bottom{let screen=self.s(3)?;let height=self.s(2)?;let last=client.top as isize+(screen-1)*height;Some((client.top+last as f64)as i32)}else{None};
  if let Some(y)=target{let virtual_space=self.s(4)?;let x=self.s(5)?-self.s(6)?;let position=self.q(7,Value{a:virtual_space,x:x as i32 as f64,y:y as f64,..Value::default()})?;self.q(8,Value{a:position.a,b:position.b,c:isize::from(ensure),..Value::default()})?;}Ok(())
 }
 fn set_xy(&self,input:Value)->Result<(),()>{
  if input.b!=self.s(9)?||input.a!=self.s(6)?{
   if input.b!=self.s(9)?{self.a(10,input.b)?;self.ask(11)?;}
   if input.a!=self.s(6)?{
    self.a(12,input.a)?;self.ask(13)?;
    if input.a>0{let text=self.ask(0)?.rect;let width=text.right-text.left;if self.s(14)?!=0&&width+self.s(6)?as f64>self.s(15)?as f64{let width=self.s(6)?+(width as i32)as isize;self.a(16,width)?;self.ask(17)?;}}
    self.ask(18)?;
   }self.ask(19)?;self.ask(20)?;
  }Ok(())
 }
 fn up_down(&self,input:Value)->Result<Value,()>{
  let point=self.ask(43)?;let mut skip=0;
  if self.s(44)?!=0{
   let line=self.a(45,input.a)?.a;let start=self.a(46,line)?.a;let beginning=self.a(47,start)?;let subline=((point.y-beginning.y)as i32)/(self.s(2)?as i32);
   if input.c<0&&subline==0{let display=self.a(48,line)?.a;if display>0{let doc=self.a(49,display-1)?.a;skip=self.a(50,doc)?.a as i32;}}
   else if input.c>0{let limits=self.a(51,line)?;if subline>=(limits.a as i32).wrapping_sub(1).wrapping_sub(limits.b as i32){skip=self.a(50,line)?.a as i32;}}
  }
  let height=self.s(2)?as i32;let y=(point.y as isize).wrapping_add((1_i32.wrapping_add(skip)).wrapping_mul(input.c as i32).wrapping_mul(height)as isize);
  let mut x=input.d as i32;if x<0{x=(point.x as i32).wrapping_add(self.s(6)?as i32);}
  let virtual_space=self.s(4)?;let offset=self.s(6)?as i32;
  let mut position=self.q(7,Value{a:virtual_space,x:x.wrapping_sub(offset)as f64,y:y as i32 as f64,..Value::default()})?;
  if input.c<0{
   let mut next=self.a(47,position.a)?;while position.a>0&&point.y==next.y{position.a-=1;position.b=0;next=self.a(47,position.a)?;}
  }else if input.c>0&&position.a!=self.s(52)?{
   let mut next=self.a(47,position.a)?;while position.a>input.a&&next.y>y as f64{position.a-=1;position.b=0;next=self.a(47,position.a)?;}
  }Ok(position)
 }
 fn moved(&self,ensure:bool)->Result<(),()>{
  let current=self.s(53)?;
  if ensure{
   if current>=self.s(54)?&&self.s(55)?!=0{self.ask(19)?;}
   self.ask(if self.s(56)?!=0{57}else{58})?;
   let xy=self.ask(59)?;
   if self.s(60)?!=0&&xy.a==self.s(6)?{self.a(61,xy.b)?;self.ask(62)?;}else{self.ab(63,xy.a,xy.b)?;}
  }
  self.ask(42)?;self.ask(64)?;self.ask(65)?;let position=self.s(66)?;self.a(67,position)?;self.ask(68)?;
  if self.a(69,current)?.a!=0{self.ask(70)?;}Ok(())
 }
 fn run(&self,kind:u32,input:Value)->Result<Value,()>{let mut out=Value::default();match kind{
  0=>self.move_inside(input.a!=0)?,1=>self.set_xy(input)?,
  2=>{let xy=self.ask(71)?;self.ab(63,xy.a,xy.b)?;}
  3=>{self.ask(if self.s(56)?!=0{57}else{72})?;let options=if input.a!=0{1}else{0}|if input.b!=0{2}else{0}|if input.c!=0{4}else{0};let xy=self.a(73,options)?;self.ab(63,xy.a,xy.b)?;}
  4=>{let focus=self.s(21)?;self.a(22,isize::from(focus!=0))?;self.a(23,isize::from(focus!=0))?;self.ask(24)?;if focus!=0&&self.s(25)?>0{let period=self.s(25)?;self.ab(26,period,period/10)?;}self.ask(27)?;}
  5=>{self.a(22,0)?;self.ask(24)?;self.ask(27)?;}
  6=>{if self.s(25)?!=input.a{self.a(28,input.a)?;self.a(23,1)?;self.ask(24)?;if self.s(29)?!=0&&self.s(25)?>0{let period=self.s(25)?;self.ab(26,period,period/10)?;}self.ask(27)?;}}
  7=>{if self.s(56)?!=0{let position=self.s(30)?;self.ab(31,position,position+1)?;}else{let mut index=0;while index<self.s(32)?{let position=self.a(33,index)?.a;self.ab(31,position,position+1)?;index+=1;}}self.ask(20)?;}
  8=>self.moved(input.a!=0)?,9=>out=self.up_down(input)?,_=>return Err(())
 }Ok(out)}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_editor_caret_view(context:*mut c_void,kind:u32,input:*const Value,out:*mut Value,call:Call)->bool{match(Editor{context,call}).run(kind,unsafe{input.read()}){Ok(value)=>{unsafe{out.write(value)};true},Err(())=>false}}
