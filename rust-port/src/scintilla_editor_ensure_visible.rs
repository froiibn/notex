//! Recursive fold visibility and viewport policy, with live editor-state reads.
use std::ffi::c_void;
type Native=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut isize)->bool;
struct Editor{context:*mut c_void,native:Native}
impl Editor{
 fn q(&self,op:u32,a:isize,b:isize)->Option<isize>{let mut result=0;unsafe{(self.native)(self.context,op,a,b,&mut result)}.then_some(result)}
 fn get(&self,op:u32)->Option<isize>{self.q(op,0,0)}
 fn flag(&self,flag:isize)->Option<bool>{Some(self.get(13)?&flag!=0)}
 fn bottom(&self)->Option<isize>{
  // Binary + evaluates the stored left operand before the native call here.
  let top=self.get(14)?;Some(top+self.get(16)?-1)
 }
 fn set_top(&self,position:isize)->Option<()>{self.q(18,position,0)?;self.get(19)?;self.get(3)?;Some(())}
 fn ensure(&self,line:isize,enforce:bool)->Option<()>{
  if line>=self.get(0)?&& self.get(1)?!=0{self.get(3)?;}
  if self.q(4,line,0)?==0{
   let mut look=line;let mut level=self.q(5,look,0)?;
   while look>0&&level&0x1000!=0{look-=1;level=self.q(5,look,0)?;}
   let mut parent=self.q(6,look,0)?;if parent<0{parent=self.q(6,line,0)?;}
   if parent>=0{if line!=parent{self.ensure(parent,enforce)?;}
if self.q(7,parent,0)?==0{self.q(8,parent,1)?;self.q(9,parent,0)?;}}
   self.get(10)?;self.get(3)?;
  }
  if enforce{
   let display=self.q(12,line,0)?;
   if self.flag(1)?{
    if self.get(14)?>display || (self.flag(4)? && self.get(14)?+self.get(15)?>display){
     let max=self.get(17)?;let position=display-self.get(15)?;self.set_top(position.max(0).min(max))?;
    }else if display>self.bottom()? || (self.flag(4)? && display>self.bottom()?-self.get(15)?){
     let max=self.get(17)?;let position=display-self.get(16)?+1+self.get(15)?;self.set_top(position.max(0).min(max))?;
    }
   }else if self.get(14)?>display || display>self.bottom()? || self.flag(4)?{
    let max=self.get(17)?;let position=display-self.get(16)?/2+1;self.set_top(position.max(0).min(max))?;
   }
  }Some(())
 }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_ensure_visible(context:*mut c_void,native:Native,line:isize,enforce:bool)->bool{Editor{context,native}.ensure(line,enforce).is_some()}
