//! Completion popup size, hit testing, resize anchoring and item centring.
use std::ffi::c_void;
#[repr(C)] #[derive(Clone,Copy,Default,Debug,PartialEq)]
pub struct Rect{pub left:f64,pub top:f64,pub right:f64,pub bottom:f64}
#[repr(C)] #[derive(Clone,Copy,Default)]
pub struct Point{pub x:f64,pub y:f64}
#[repr(C)] #[derive(Default)]
pub struct Frame{pub rect:Rect,pub point:Point}
pub type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut Frame,*mut isize)->bool;
struct List{context:*mut c_void,callback:Callback,frame:*mut Frame}
impl List{
fn q(&mut self,op:u32,a:isize,b:isize)->Result<isize,()>{let mut result=0;if unsafe{(self.callback)(self.context,op,a,b,self.frame,&mut result)}{Ok(result)}else{Err(())}}
fn rect(&self)->Rect{unsafe{(*self.frame).rect}}
fn point(&self)->Point{unsafe{(*self.frame).point}}
fn put_rect(&mut self,r:Rect){unsafe{(*self.frame).rect=r;}}
fn put_point(&mut self,p:Point){unsafe{(*self.frame).point=p;}}
fn height(&mut self)->Result<i32,()>{let line=self.q(3,0,0)? as i32;let image=self.q(4,0,0)? as i32;Ok(line.max(image))}
fn width(&mut self)->Result<i32,()>{let a=self.q(5,0,0)? as u32;Ok(12u32.wrapping_mul(a.wrapping_add(a/3)) as i32)}
fn offset(&mut self)->Result<i32,()>{let width=self.q(6,0,0)? as i32;Ok(if width==0{0}else{width.wrapping_add(2)})}
fn track(&mut self,maximum:bool)->Result<(),()>{
    let(width,height)=if maximum{
        // The original FromInts call has only pure scalar/storage operands except
        // SystemMetricsForDpi; keep that Win32 query at its original evaluation point.
        let height=self.height()?.wrapping_mul(self.q(11,0,0)? as i32);
        let chars=self.q(9,0,0)? as u32;
        let length=self.q(10,0,0)? as u32;
        let offset=self.offset()? as u32;
        let metric=self.q(8,0,0)? as u32;
        let wanted=chars.wrapping_mul(length).wrapping_add(4).wrapping_add(offset).wrapping_add(metric) as i32;
        (self.width()?.max(wanted),height)
    }else{let height=self.height()?;let width=self.width()?;(width,height)};
    self.put_rect(Rect{left:0.,top:0.,right:width as f64,bottom:height as f64});self.q(12,0,0)?;
    let r=self.rect();self.put_point(Point{x:(r.right-r.left) as i32 as f64,y:(r.bottom-r.top) as i32 as f64});Ok(())
}
fn run(&mut self,kind:u32,a:isize,b:isize)->Result<isize,()>{match kind{
0=>Ok(self.offset()? as isize),1=>Ok(self.height()? as isize),2=>Ok(self.width()? as isize),
3|4=>{self.track(kind==4)?;Ok(0)},
5=>{self.put_rect(Rect::default());self.q(12,0,0)?;let left=self.rect().left;let offset=self.offset()?;Ok(offset.wrapping_add((1.-left) as i32) as isize)},
6=>{
 self.q(0,0,0)?;let mut rect=self.rect();self.q(1,0,0)?;let cursor=self.point();self.q(17,0,0)?;let offset=self.point();let point=Point{x:cursor.x+offset.x,y:cursor.y+offset.y};
 match self.q(16,0,0)? {10=>rect.left=point.x,11=>rect.right=point.x,12=>rect.top=point.y,13=>{rect.top=point.y;rect.left=point.x},14=>{rect.top=point.y;rect.right=point.x},15=>rect.bottom=point.y,16=>{rect.bottom=point.y;rect.left=point.x},17=>{rect.bottom=point.y;rect.right=point.x},_=>{}}
 self.q(13,0,0)?;let min=self.point();self.q(14,0,0)?;let max=self.point();self.q(15,0,0)?;let pre=self.rect();
 // Match std::clamp's ordered comparisons, including its defined NaN behavior.
 fn clamp(v:f64,low:f64,high:f64)->f64{
   // Inverted bounds violate the original std::clamp precondition. Match each
   // supported release STL's deterministic guard as well as all defined inputs.
   #[cfg(target_env="msvc")] {if v<low{low}else if high<v{high}else{v}}
   #[cfg(not(target_env="msvc"))] {let lower=if v<low{low}else{v};if high<lower{high}else{lower}}
 }
 rect.left=clamp(rect.left,pre.right-max.x,pre.right-min.x);rect.top=clamp(rect.top,pre.bottom-max.y,pre.bottom-min.y);
 rect.right=clamp(rect.right,pre.left+min.x,pre.left+max.x);rect.bottom=clamp(rect.bottom,pre.top+min.y,pre.top+max.y);
 self.put_rect(rect);self.q(18,0,0)?;Ok(0)
},
7=>{self.q(0,0,0)?;self.q(20,0,0)?;self.q(1,0,0)?;let cursor=self.point();self.q(15,0,0)?;let pre=self.rect();
let (x,y)=match a{11|15|17=>(pre.right,pre.bottom),14=>(pre.right,pre.top),10|12|13=>(pre.left,pre.top),16=>(pre.left,pre.bottom),_=>return Ok(0)};
self.put_point(Point{x:x-cursor.x,y:y-cursor.y});self.q(21,0,0)?;self.q(19,0,0)?;self.q(16,a,1)?;Ok(0)},
8=>{self.q(0,0,0)?;let rect=self.rect();let mut hit=self.q(22,a,b)?;
if (12..=14).contains(&hit){let min=self.q(23,0,0)?;let y=((b as usize>>16) as u16 as i16) as i32;if rect.bottom-rect.top<(min as f64)&&(y as f64)>(rect.top+rect.bottom)/2.{hit+=3;}}
match hit{10|13|16=>hit= -2,12|14=>{self.q(24,0,0)?;if self.point().y<rect.top{hit= -2;}},15|17=>{self.q(24,0,0)?;if rect.bottom<=self.point().y{hit= -2;}},_=>{}}Ok(hit)},
9=>{if a>=0{self.q(25,0,0)?;let extent=self.point();let height=self.height()?;let visible=if height==0{0}else{(extent.y as i32).wrapping_div(height)};if visible<(self.q(26,0,0)? as i32){let top=self.q(27,0,0)? as i32;let half=visible.wrapping_sub(1)/2;if a as i32>top.wrapping_add(half){self.q(28,(a as i32).wrapping_sub(half) as isize,0)?;}}}Ok(0)},
_=>Ok(0)}}}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_listbox_geometry(context:*mut c_void,kind:u32,a:isize,b:isize,callback:Callback,frame:*mut Frame)->isize{List{context,callback,frame}.run(kind,a,b).unwrap_or(0)}
#[unsafe(no_mangle)]
pub extern "C" fn notex_listbox_scale(scale:f32)->i32{scale.ceil() as i32}
