//! Idle scheduling, bounded styling, annotation heights and paint invalidation.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Rect{left:f64,top:f64,right:f64,bottom:f64}
impl Rect{fn empty(self)->bool{self.bottom-self.top<=0.0||self.right-self.left<=0.0}fn contains(self,o:Self)->bool{o.left>=self.left&&o.right<=self.right&&o.top>=self.top&&o.bottom<=self.bottom}}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,x:f64,y:f64,rect:Rect}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Editor{context:*mut c_void,call:Call}
impl Editor{
 fn q(&self,op:u32,mut v:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut v)}{Ok(v)}else{Err(())}}
 fn ask(&self,op:u32)->Result<Value,()>{self.q(op,Value::default())}
 fn a(&self,op:u32,a:isize)->Result<Value,()>{self.q(op,Value{a,..Value::default()})}
 fn ab(&self,op:u32,a:isize,b:isize)->Result<Value,()>{self.q(op,Value{a,b,..Value::default()})}
 fn s(&self,op:u32)->Result<isize,()>{Ok(self.ask(op)?.a)}
 fn r(&self,op:u32,rect:Rect)->Result<Value,()>{self.q(op,Value{rect,..Value::default()})}
 fn run(&self,kind:u32,input:Value)->Result<Value,()>{let mut out=Value::default();match kind{
  0=>{self.ask(0)?;let mut wrap=self.s(1)?!=0&&self.s(2)?!=0;if wrap{self.ask(3)?;wrap=self.s(2)?!=0;}else if self.s(4)?!=0{self.ask(5)?;}out.a=isize::from(wrap||self.s(4)?!=0);}
  1=>{match input.a{0=>{let on=self.s(6)?;self.a(7,isize::from(on==0))?;if self.s(8)?!=0{self.ask(9)?;}},1=>{if self.s(10)?!=0{self.ask(11)?;}else{self.a(12,1)?;}},2=>{self.ask(13)?;self.a(12,2)?;},3=>{if self.s(10)?==0&&self.ask(14)?.y>=0.0{self.ask(15)?;self.ask(16)?;}self.a(12,3)?;},_=>{}}}
  2=>{let changed=self.s(17)?!=(input.a!=0)as isize;self.a(18,isize::from(input.a!=0))?;if changed{self.ask(19)?;}self.ask(20)?;if self.s(17)?==0{self.ask(21)?;}self.ask(22)?;}
  3=>{let top=self.s(23)?;let line=top+(input.rect.bottom-1.0)as isize/self.s(24)?+1;out.a=if line<self.s(25)?{let doc=self.a(26,line)?.a;self.a(27,doc+1)?.a}else{self.s(28)?};}
  4=>{let area=self.ask(29)?.rect;let mut end=self.r(30,area)?.a;let position=input.a.min(end);let style=self.a(31,position-1)?.a;self.a(32,position)?;if end>position&&style!=self.a(31,position-1)?.a{self.ask(33)?;let area=self.ask(29)?.rect;end=self.r(30,area)?.a;self.a(32,end)?;}}
  5=>{if self.s(34)?!=0{out.a=input.a;}else{let seconds=if input.b!=0{0.005}else{0.02};let actions=self.q(35,Value{x:seconds,..Value::default()})?.a.clamp(0x200,0x20000);let styled=self.s(36)?;let line=self.a(37,styled)?.a;let last=self.ab(38,line,actions)?.a;let maximum=last.min(self.s(39)?);out.a=self.a(27,maximum)?.a.min(input.a);}}
  6=>{let idle=self.s(40)?;if idle==3||idle==2{let end=self.s(36)?;if end<self.s(28)?{self.a(41,1)?;}}else if input.a!=0{self.a(41,1)?;}
if self.s(4)?!=0{self.ask(42)?;}}
  7=>{let area=self.r(30,input.rect)?.a;let maximum=self.ab(43,area,input.a)?.a;if maximum<area{self.a(44,maximum)?;}else{self.a(45,area)?;}self.a(46,isize::from(maximum<area))?;}
  8=>{let rect=self.ask(47)?.rect;let area=self.r(30,rect)?.a;let goal=if self.s(40)?>=2{self.s(28)?}else{area};let maximum=self.ab(43,goal,0)?.a;self.a(44,maximum)?;if self.s(36)?>=goal{self.a(41,0)?;}}
  9=>{if self.s(48)?&1!=0{let upto=self.s(49)?;let line=self.a(50,upto)?.a;let pos=self.a(27,line+2)?.a;self.a(45,pos)?;}self.ask(0)?;self.ask(51)?;}
  10=>{out.a=isize::from(input.rect.empty()||self.ask(52)?.rect.contains(input.rect));}
  11=>{if self.s(53)?==0{let mut margin=self.ask(47)?.rect;margin.right=self.s(54)?as f64;out.a=self.r(55,margin)?.a;}}
  12=>{if self.s(56)?==1&&self.s(57)?==0{if input.a== -1||input.b== -1{return Ok(out);}let mut range=self.ab(58,input.a,input.b)?.rect;let text=self.ask(59)?.rect;if range.top<text.top{range.top=text.top;}
if range.bottom>text.bottom{range.bottom=text.bottom;}
if self.r(55,range)?.a==0{self.ask(60)?;self.ask(61)?;}}}
  13=>{
   if input.a!=self.a(62,0)?.a||input.b!=self.a(62,1)?.a||input.c!=self.s(64)?{
    if self.a(62,0)?.a!=input.a||input.c!=self.s(64)?{let old=self.a(62,0)?.a;self.ab(82,old,old)?;self.ab(82,input.a,input.a)?;self.ab(63,0,input.a)?;}
    if self.a(62,1)?.a!=input.b||input.c!=self.s(64)?{let old=self.a(62,1)?.a;self.ab(82,old,old)?;self.ab(82,input.b,input.b)?;self.ab(63,1,input.b)?;}
    self.a(65,input.c)?;if self.s(56)?==0{self.ask(19)?;}
   }
  }
  14=>{
   if self.s(66)?!=0{self.ask(67)?;let mut changed=false;let mut line=input.a;
    while line<input.b&&line<self.s(39)?{
     let mut wrapped=1;if self.s(1)?!=0{self.ask(68)?;self.a(69,line)?;if self.s(70)?!=0&&self.s(83)?!=0{self.ask(71)?;wrapped=self.s(72)?;}self.ask(73)?;self.ask(74)?;}
     let height=self.a(75,line)?.a+wrapped;if self.ab(76,line,height)?.a!=0{changed=true;}line+=1;
    }
    if changed{self.ask(13)?;self.ask(77)?;self.ask(19)?;}
   }
  }
  15=>{let old=self.s(66)?;if old!=input.a{let hidden=(old!=0)!=(input.a!=0);self.a(79,input.a)?;if hidden{let dir=if self.s(66)?!=0{1}else{-1};let mut line=0;while line<self.s(39)?{let annotations=self.a(75,line)?.a;if annotations>0{let height=self.a(78,line)?.a+annotations*dir;self.ab(76,line,height)?;}line+=1;}self.ask(13)?;}self.ask(19)?;}}
  16=>{if self.s(80)?!=input.a{self.a(81,input.a)?;self.ask(19)?;}}
  _=>return Err(())
 }Ok(out)}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_editor_styling(context:*mut c_void,kind:u32,input:*const Value,out:*mut Value,call:Call)->bool{match(Editor{context,call}).run(kind,unsafe{input.read()}){Ok(value)=>{unsafe{out.write(value)};true},Err(())=>false}}
#[unsafe(no_mangle)]pub extern "C" fn notex_editor_header_predicate(kind:u32,value:i32)->bool{match kind{0=>value==0||value==2,1=>value&2!=0,_=>false}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_editor_view_length(text:*const u8,length:usize)->usize{if length!=usize::MAX{return length;}let mut count=0;while unsafe{text.add(count).read()}!=0{count+=1;}count}
