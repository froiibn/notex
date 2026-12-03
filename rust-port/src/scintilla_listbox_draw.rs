//! Completion list drawing and bitmap/D2D resource controllers.
use std::ffi::{c_char,c_void};
use crate::scintilla_listbox_geometry::Rect;
#[repr(C)] #[derive(Default)]
pub struct Frame{pub rect:Rect,pub text:*const c_char,pub value:f64,pub fore:u32,pub back:u32,pub image:i32,pub width:i32,pub height:i32}
pub type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,*mut Frame,*mut isize)->bool;
struct List{context:*mut c_void,callback:Callback,frame:*mut Frame}
impl List{
fn q(&mut self,op:u32,a:isize)->Result<isize,()>{let mut out=0;if unsafe{(self.callback)(self.context,op,a,self.frame,&mut out)}{Ok(out)}else{Err(())}}
fn put(&mut self,r:Rect){unsafe{(*self.frame).rect=r;}}
fn colour(&mut self,kind:isize)->Result<u32,()>{Ok(self.q(10,kind)? as u32)}
fn fill(&mut self,r:Rect,c:u32)->Result<(),()>{self.put(r);unsafe{(*self.frame).back=c;}self.q(11,0)?;Ok(())}
fn draw(&mut self)->Result<(),()>{let action=self.q(0,0)?;if action!=1&&action!=2{return Ok(());}
if self.q(1,0)?==0 {self.q(2,0)?;if self.q(1,0)?==0{self.q(3,0)?;return Ok(());}}
if self.q(4,0)?!=0{self.q(5,0)?;}
self.q(6,0)?;let base=unsafe{(*self.frame).rect};let scale=self.q(7,0)? as i32;
let item=Rect{left:0.,top:0.,right:(base.right-base.left)*scale as f64,bottom:(base.bottom-base.top)*scale as f64};let mut area=item;area.left+=self.q(8,0)? as f64;
let(back,fore)=if self.q(9,0)?!=0{
let mut image=item;image.right=area.left;let normal=self.colour(0)?;self.fill(image,normal)?;let back=self.colour(1)?;self.fill(area,back)?;let fore=self.colour(3)?;(back,fore)
}else{let back=self.colour(0)?;self.fill(item,back)?;let fore=self.colour(2)?;(back,fore)};
self.q(12,0)?;let image=unsafe{(*self.frame).image};let text=unsafe{(*self.frame).text};let rtext=Rect{left:area.left+2.,top:area.top,right:area.right-2.,bottom:area.bottom};
self.q(13,0)?;let ascent=unsafe{(*self.frame).value};self.put(rtext);unsafe{(*self.frame).value=rtext.top+ascent;(*self.frame).text=text;(*self.frame).fore=fore;(*self.frame).back=back;}
self.q(14,0)?;
if self.q(15,image as isize)?!=0{let mut rect=item;rect.left=item.left+1.;rect.right=rect.left+self.q(16,0)? as f64;rect.bottom=rect.top+base.bottom-base.top;self.put(rect);self.q(17,0)?;}
if self.q(4,0)?!=0&&(self.q(18,0)? as i32)<0{return Ok(());}
self.q(6,0)?;let r=unsafe{(*self.frame).rect};let width=(r.right-r.left) as i32;let height=(r.bottom-r.top) as i32;unsafe{(*self.frame).width=width.wrapping_mul(scale);(*self.frame).height=height.wrapping_mul(scale);}
self.q(if scale==1{19}else{20},0)?;Ok(())}
fn allocate(&mut self)->Result<(),()>{let scale=self.q(30,0)? as i32;let width=(self.q(31,0)? as i32).wrapping_mul(scale);let height=(self.q(32,0)? as i32).wrapping_mul(scale);unsafe{(*self.frame).width=width;(*self.frame).height=height;}
self.q(33,0)?;if self.q(34,0)?==0{return Ok(());}self.q(35,0)?;self.q(36,0)?;
if self.q(44,0)?!=0&&self.q(37,0)?!=0{if self.q(38,0)?==0{return Ok(());}let hr=self.q(39,scale as isize)? as i32;if hr<0||self.q(40,0)?==0{return Ok(());}
unsafe{(*self.frame).width=width;(*self.frame).height=height;}if self.q(41,0)? as i32>=0{self.q(42,0)?;}return Ok(());}
self.q(43,0)?;Ok(())}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_listbox_draw(context:*mut c_void,kind:u32,callback:Callback,frame:*mut Frame){let mut list=List{context,callback,frame};let _=if kind==0{list.draw()}else{list.allocate()};}
