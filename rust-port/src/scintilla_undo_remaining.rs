//! Undo action/scap storage sequencing and all remaining history policies.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,e:isize,f:isize}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Undo{context:*mut c_void,call:Call}
impl Undo{
 fn q(&self,op:u32,mut v:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut v)}{Ok(v)}else{Err(())}}
 fn get(&self,op:u32)->Result<Value,()>{self.q(op,Value::default())}
 fn a(&self,op:u32,a:isize)->Result<Value,()>{self.q(op,Value{a,..Value::default()})}
 fn actions(&self,kind:u32,v:Value)->Result<Value,()>{let mut out=Value::default();match kind{
  0=>{for op in 0..4{self.a(op,v.a)?;}}
  1=>{for op in 4..7{self.get(op)?;}}
  2=>{for op in 7..10{self.get(op)?;}}
  3=>{for op in 10..13{self.q(op,v)?;}}
  4=>{out.a=if v.a==0{1}else{isize::from(self.a(13,v.a.wrapping_sub(1))?.a==0)};}
  5=>{let mut sum=0usize;for index in 0..v.a as usize{sum=sum.wrapping_add(self.a(14,index as isize)?.a as usize);}out.a=sum as isize;}
  _=>return Err(())
 }Ok(out)}
 fn scraps(&self,kind:u32,v:Value)->Result<Value,()>{let mut out=Value::default();match kind{
  0=>{self.get(0)?;self.a(1,0)?;}
  1=>{let current=self.get(2)?.a as usize;let length=self.get(3)?.a as usize;if current<length{self.a(4,current as isize)?;}self.a(5,v.a)?;let current=self.get(3)?.a;self.a(1,current)?;let data=self.get(6)?.a as usize;let current=self.get(2)?.a as usize;out.a=data.wrapping_add(current).wrapping_sub(v.a as usize)as isize;}
  2=>{self.a(1,v.a)?;}
  3=>{let current=self.get(2)?.a as usize;let next=current.wrapping_add(v.a as usize);if next<=self.get(3)?.a as usize{let current=self.get(2)?.a as usize;self.a(1,current.wrapping_add(v.a as usize)as isize)?;}}
  4=>{let current=self.get(2)?.a as usize;if current>=v.a as usize{let current=self.get(2)?.a as usize;self.a(1,current.wrapping_sub(v.a as usize)as isize)?;}}
  5|6=>{let data=self.get(6)?.a as usize;let position=if kind==5{self.get(2)?.a}else{v.a};out.a=data.wrapping_add(position as usize)as isize;}
  _=>return Err(())
 }Ok(out)}
 fn delta(&self,action:isize)->Result<isize,()>{let mut change=0isize;for at in 0..action{let length=self.a(15,at)?.a;let kind=self.a(11,at)?.a;change=change.wrapping_add(if kind==0{length}else{length.wrapping_neg()});}Ok(change)}
 fn validate(&self,length:isize)->Result<bool,()>{let current=self.get(0)?.a;let change=self.delta(current)?;if change>length{return Ok(false);}let mut length=length.wrapping_sub(change);let mut at=0isize;while at<self.get(14)?.a{let delta=self.a(15,at)?.a;if self.a(16,at)?.a>length{return Ok(false);}let kind=self.a(11,at)?.a;length=length.wrapping_add(if kind==0{delta}else{delta.wrapping_neg()});if length<0{return Ok(false);}at+=1;}Ok(true)}
 fn step(&self,undo:bool)->Result<Value,()>{let current=self.get(0)?.a;let at=if undo{(current as i32).wrapping_sub(1)as isize}else{current};let flags=self.a(11,at)?;let position=self.a(16,at)?.a;let length=self.a(15,at)?.a;let data=if length!=0{let pointer=self.get(35)?.a as usize;if undo{pointer.wrapping_sub(length as usize)as isize}else{pointer as isize}}else{0};Ok(Value{a:flags.a,b:flags.b,c:position,d:data,e:length,f:0})}
 fn history(&self,kind:u32,v:Value)->Result<Value,()>{let mut out=Value::default();match kind{
  0=>{for op in[1,3,5]{self.a(op,0)?;}self.a(7,-1)?;self.get(38)?;}
  1=>out.a=(self.get(0)?.a as i32).wrapping_sub(1)as isize,
  2=>{if self.get(2)?.a==0{let current=self.get(0)?.a;if current>0{self.q(12,Value{a:(current as i32).wrapping_sub(1)as isize,b:v.a,..Value::default()})?;}}let depth=self.get(2)?.a as i32;self.a(3,depth.wrapping_add(1)as isize)?;}
  3=>{self.get(39)?;let depth=self.get(2)?.a as i32;self.a(3,depth.wrapping_sub(1)as isize)?;if self.get(2)?.a==0{let current=self.get(0)?.a;if current>0{self.q(12,Value{a:(current as i32).wrapping_sub(1)as isize,b:0,..Value::default()})?;}}}
  4=>{let current=self.get(0)?.a;out.a=if current==0{0}else{isize::from(self.a(13,(current as i32).wrapping_sub(1)as isize)?.a==0)};}
  5=>{self.a(3,0)?;}
  6=>{self.get(17)?;self.a(1,0)?;self.a(5,0)?;self.a(7,-1)?;self.get(18)?;self.get(19)?;}
  7=>{self.a(5,v.a)?;}
  8=>{let current=self.get(0)?.a;self.a(5,current)?;self.get(10)?;}
  9..=13=>{let save=self.get(4)?.a;out.a=isize::from(match kind{9=>save==self.get(0)?.a,10=>save<0||save>self.get(0)?.a,11=>save<0||save>=self.get(0)?.a,12=>save>0&&save>self.get(0)?.a,_=>save>=0&&save<=self.get(0)?.a});}
  14=>{if v.a==-1{self.get(10)?;}else{self.a(9,v.a)?;}}
  15=>{let detach=self.get(8)?;out.a=if detach.a!=0{detach.b}else{-1};}
  16|17=>{let detach=self.get(8)?;out.a=isize::from(detach.a!=0&&if kind==16{detach.b<self.get(0)?.a}else{detach.b<=self.get(0)?.a});}
  18=>out.a=self.delta(v.a)?,19=>out.a=isize::from(self.validate(v.a)?),
  20=>{self.get(19)?;let sum=self.a(20,v.a)?.a;self.a(21,sum)?;self.a(1,v.a)?;if !self.validate(v.b)?{self.a(1,0)?;self.get(23)?;self.get(24)?;}}
  21=>{let flags=self.a(11,v.a)?;out.a=flags.a|if flags.b!=0{0x100}else{0};}
  22=>{if v.a==0{self.get(19)?;}let memory=self.get(25)?;let(mut at,mut position)=if memory.a!=0&&memory.b<=v.a{(memory.b,memory.c as usize)}else{(0,0)};while at<v.a{position=position.wrapping_add(self.a(15,at)?.a as usize);at=(at as i32).wrapping_add(1)as isize;}let length=self.a(15,v.a)?.a;let data=self.a(26,position as isize)?.a;self.q(27,Value{a:v.a,b:position as isize,..Value::default()})?;out.d=data;out.e=length;}
  23=>{self.get(28)?;let size=self.get(14)?.a;self.q(29,Value{a:size.wrapping_sub(1),b:v.a&255,c:v.b,d:0,e:isize::from(v.a&0x100!=0),f:0})?;}
  24=>{self.get(31)?;let size=self.get(14)?.a;self.q(32,Value{a:size.wrapping_sub(1),b:v.a,..Value::default()})?;self.a(33,v.a)?;}
  25=>{self.a(7,v.a)?;}
  26=>{let current=self.get(0)?.a;self.a(7,current)?;}
  27=>{self.a(7,-1)?;let current=self.get(0)?.a;self.a(34,current)?;}
  28=>out.a=isize::from(self.get(6)?.a>=0),
  29=>{let tentative=self.get(6)?.a;out.a=if tentative>=0{(self.get(0)?.a as i32).wrapping_sub(tentative as i32)as isize}else{-1};}
  30=>out.a=isize::from(self.get(0)?.a>0&&self.get(14)?.a!=0),
  31=>out=self.step(true)?,
  32=>{let at=(self.get(0)?.a as i32).wrapping_sub(1)as isize;let length=self.a(15,at)?.a;self.a(36,length)?;let current=self.get(0)?.a as i32;self.a(1,current.wrapping_sub(1)as isize)?;}
  33=>{let size=self.get(14)?.a;out.a=isize::from(size>self.get(0)?.a);}
  34=>out=self.step(false)?,
  35=>{let current=self.get(0)?.a;let length=self.a(15,current)?.a;self.a(37,length)?;let current=self.get(0)?.a as i32;self.a(1,current.wrapping_add(1)as isize)?;}
  _=>return Err(())
 }Ok(out)}
}
#[unsafe(no_mangle)]pub extern "C" fn notex_undo_remaining_default(slot:u32)->isize{match slot{1=>-1,2=>1,3=>255,_=>0}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_undo_remaining(context:*mut c_void,owner:u32,kind:u32,input:*const Value,out:*mut Value,call:Call)->bool{let controller=Undo{context,call};let input=unsafe{input.read()};let result=match owner{0=>controller.actions(kind,input),1=>controller.scraps(kind,input),2=>controller.history(kind,input),_=>Err(())};match result{Ok(value)=>{unsafe{out.write(value)};true},Err(())=>false}}
