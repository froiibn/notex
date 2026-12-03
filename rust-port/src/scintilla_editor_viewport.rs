//! Editor styling, repaint and viewport geometry policy.
use core::ffi::c_void;
#[repr(C)]
#[derive(Clone,Copy,Default,PartialEq)]
pub struct Rect{left:f64,top:f64,right:f64,bottom:f64}
#[repr(C)]
#[derive(Clone,Copy,Default)]
pub struct Value{a:isize,b:isize,x:f64,y:f64,rect:Rect}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Editor{context:*mut c_void,call:Call}
impl Editor{
 fn query(&self,op:u32,mut value:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut value)}{Ok(value)}else{Err(())}}
 fn ask(&self,op:u32)->Result<Value,()>{self.query(op,Value::default())}
 fn arg(&self,op:u32,a:isize)->Result<Value,()>{self.query(op,Value{a,..Value::default()})}
 fn scalar(&self,op:u32)->Result<isize,()>{Ok(self.ask(op)?.a)}
 fn rectangle(&self,op:u32,rect:Rect)->Result<Value,()>{self.query(op,Value{rect,..Value::default()})}
 fn run(&self,kind:u32,input:Value)->Result<Value,()>{
  let mut out=Value::default();
  match kind{
   0=>{self.arg(1,0)?;self.ask(2)?;self.ask(3)?;self.ask(4)?;self.ask(5)?;}
   1=>{self.ask(6)?;self.ask(7)?;self.ask(8)?;}
   2=>{if self.scalar(0)?==0{self.arg(1,1)?;if self.scalar(9)?!=0{self.ask(10)?;}self.ask(11)?;self.ask(12)?;self.ask(13)?;}}
   3=>{out.x=input.x;out.y=input.y;if self.scalar(14)?!=0{let origin=self.ask(15)?;out.x+=origin.x;out.y+=origin.y;}else{out.x+=self.scalar(16)? as f64;let top=self.scalar(17)?;out.y+=(top*self.scalar(18)?)as f64;}}
   4=>{out.a=if self.scalar(14)?!=0{0}else{self.scalar(17)?};}
   5=>{let r=self.ask(19)?.rect;out.x=r.right-r.left;out.y=r.bottom-r.top;}
   6=>{out.rect=self.ask(19)?.rect;out.rect.left+=self.scalar(20)? as f64;out.rect.right-=self.scalar(21)? as f64;}
   7=>{let height=self.ask(22)?.y as i32;out.a=(height/self.scalar(18)? as i32)as isize;}
   8=>{out.a=(self.scalar(23)?-1).max(1);}
   9=>{let mut maximum=self.scalar(24)?;if self.scalar(25)?!=0{maximum-=self.scalar(23)?;}else{maximum-=1;}out.a=maximum.max(0);}
   10=>{if self.scalar(17)?!=input.a&&input.a>=0{self.arg(26,input.a)?;self.ask(27)?;}let top=self.scalar(17)?;let doc=self.arg(28,top)?.a;let position=self.arg(29,doc)?.a;self.arg(30,position)?;}
   11=>{if self.scalar(31)?==1&&self.scalar(32)?==0{self.arg(33,2)?;}out.a=isize::from(self.scalar(31)?==2);}
   12=>{let mut r=input.rect;let client=self.ask(19)?.rect;if r.top<client.top{r.top=client.top;}
if r.bottom>client.bottom{r.bottom=client.bottom;}
if r.left<client.left{r.left=client.left;}
if r.right>client.right{r.right=client.right;}
if r.bottom>r.top&&r.right>r.left{self.rectangle(34,r)?;}}
   13=>{if self.scalar(35)?!=0{return Ok(out);}let client=self.ask(19)?.rect;self.rectangle(34,client)?;if self.scalar(14)?!=0{self.ask(36)?;}else if self.scalar(31)?==0{self.arg(37,1)?;}}
   14=>{
    let markers=self.scalar(38)?!=0||self.scalar(39)?!=0;
    if (self.scalar(14)?==0||markers)&&self.scalar(40)?!=0{return Ok(out);}
    if self.scalar(14)?!=0&&markers{self.ask(8)?;return Ok(out);}
    if self.scalar(41)?!=0{return Ok(out);}
    let mut r=self.ask(19)?.rect;
    if !markers{r.right=r.left+self.scalar(42)?as f64;}let full=r;
    if input.a != -1{
     let position=self.arg(29,input.a)?.a;
     let mut line=self.query(43,Value{a:position,b:position,..Value::default()})?.rect;
     if self.scalar(44)?>self.scalar(18)?{
      let delta=(self.scalar(44)?-self.scalar(18)?+1)/2;
      line.top-=delta as f64;line.bottom+=delta as f64;
      if line.top<r.top{line.top=r.top;}
if line.bottom>r.bottom{line.bottom=r.bottom;}
     }
     r.top=line.top;if input.b==0{r.bottom=line.bottom;}
     if r.bottom-r.top<=0.0||r.right-r.left<=0.0{return Ok(out);}
    }
    if self.scalar(14)?!=0{let origin=self.ask(15)?;r.left-=origin.x;r.right-=origin.x;r.top-=origin.y;r.bottom-=origin.y;self.rectangle(45,r)?;}else{self.rectangle(34,r)?;if r==full{self.arg(46,1)?;}}
   }
   15=>{
    let first=self.arg(47,input.a)?.a;let minimum=self.arg(48,first)?.a;let mut last=first;
    if input.b>=self.arg(29,first+1)?.a{last=self.arg(47,input.b)?.a;}
    let maximum=self.arg(49,last)?.a;let client=self.ask(50)?.rect;
    let overlap=isize::from(self.scalar(16)?==0&&self.scalar(51)?>0);
    out.rect.left=(self.scalar(20)?-overlap)as f64;
    let top=self.scalar(52)?;out.rect.top=((minimum-top)*self.scalar(18)?-input.x as isize)as f64;
    if out.rect.top<client.top{out.rect.top=client.top;}
    out.rect.right=client.right;
    let top=self.scalar(52)?;out.rect.bottom=((maximum-top+1)*self.scalar(18)?+input.x as isize)as f64;
   }
   16=>{if self.scalar(35)?!=0{return Ok(out);}let overlap=if self.scalar(53)?!=0{self.scalar(54)?}else{0};let rect=self.query(55,Value{a:input.a,b:input.b,x:overlap as f64,..Value::default()})?.rect;self.rectangle(56,rect)?;}
   17=>{}
   _=>return Err(())
  }Ok(out)
 }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_viewport(context:*mut c_void,kind:u32,input:*const Value,out:*mut Value,call:Call)->bool{
 let result=Editor{context,call}.run(kind,unsafe{input.read()});
 match result{Ok(value)=>{unsafe{out.write(value)};true},Err(())=>false}
}
