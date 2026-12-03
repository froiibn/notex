//! Document attachment lifecycle and capability query orchestration.
use core::ffi::c_void;
type Call=unsafe extern "C" fn(*mut c_void,u32,isize,*mut isize)->bool;
struct Editor{context:*mut c_void,call:Call}
impl Editor{
 fn q(&self,op:u32,value:isize)->Result<isize,()>{let mut out=0;if unsafe{(self.call)(self.context,op,value,&mut out)}{Ok(out)}else{Err(())}}
 fn run(&self,kind:u32,input:isize)->Result<isize,()>{
  if kind==1{self.q(26,0)?;return self.q(27,input);}
  self.q(0,0)?;self.q(1,0)?;self.q(if input!=0{2}else{3},0)?;
  self.q(4,0)?;self.q(5,0)?;let large=self.q(6,0)?;self.q(7,large)?;
  self.q(8,0)?;self.q(9,0)?;for index in 0..2{self.q(10,index)?;}
  self.q(11,0)?;self.q(12,0)?;self.q(13,0)?;self.q(14,0)?;
  let lines=self.q(15,0)?;self.q(16,lines-1)?;let lines=self.q(15,0)?;self.q(17,lines)?;
  self.q(18,0)?;self.q(19,0)?;self.q(20,0)?;self.q(21,-1)?;self.q(22,0)?;
  self.q(23,0)?;self.q(24,0)?;self.q(25,0)?;Ok(0)
 }
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_editor_document_swap(context:*mut c_void,kind:u32,input:isize,call:Call)->isize{Editor{context,call}.run(kind,input).unwrap_or(0)}
