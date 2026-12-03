//! Measured completion-list bounds. Surface allocation stays on the native side.
use std::ffi::{c_char,c_void};
use crate::scintilla_listbox_geometry::Rect;
#[repr(C)] #[derive(Default)]
pub struct Frame{pub rect:Rect,pub text:*const c_char,pub value:f64}
pub type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,*mut Frame,*mut isize)->bool;
struct List{context:*mut c_void,callback:Callback,frame:*mut Frame}
impl List{
fn q(&mut self,op:u32,a:isize)->Result<isize,()>{let mut out=0;if unsafe{(self.callback)(self.context,op,a,self.frame,&mut out)}{Ok(out)}else{Err(())}}
fn run(&mut self)->Result<(),()>{self.q(0,0)?;let mut rect=unsafe{(*self.frame).rect};let mut rows=self.q(1,0)? as i32;let desired=self.q(2,0)? as i32;if rows==0||rows>desired{rows=desired;}rect.bottom=rect.top+(self.q(3,0)? as i32).wrapping_mul(rows) as f64;
let minimum=self.q(4,0)? as i32;let mut text_size=0;self.q(5,0)?;self.q(6,0)?;self.q(7,0)?;let count=self.q(8,0)?;
for index in 0..count {self.q(9,index)?;self.q(10,0)?;text_size=text_size.max(unsafe{(*self.frame).value}.ceil() as i32);}
self.q(11,0)?;let max=unsafe{(*self.frame).value}.ceil() as i32;self.q(12,max as isize)?;
self.q(13,0)?;let average=unsafe{(*self.frame).value} as i32;let maximum=self.q(14,0)? as i32;let width=minimum.max(text_size).max(maximum.wrapping_add(1).wrapping_mul(average));
rect.right=rect.left+self.q(15,0)? as f64+width as f64+4.;if self.q(1,0)? as i32>rows{rect.right+=self.q(16,0)? as f64;}
unsafe{(*self.frame).rect=rect;}self.q(17,0)?;Ok(())}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_listbox_measure(context:*mut c_void,callback:Callback,frame:*mut Frame){let _=List{context,callback,frame}.run();}
