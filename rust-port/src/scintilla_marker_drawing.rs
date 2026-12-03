//! Margin marker geometry and dispatch. Native callbacks own Surface and image objects.
use std::ffi::c_void;
#[repr(C)]pub struct Value{pub a:isize,pub b:isize,pub x:f64,pub y:f64,pub rect:[f64;4],pub points:[f64;24]}
type Native=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Marker{context:*mut c_void,native:Native,v:Value}
impl Marker{
 fn call(&mut self,op:u32)->Option<isize>{unsafe{(self.native)(self.context,op,&mut self.v)}.then_some(self.v.a)}
 fn number(&mut self,op:u32)->Option<f64>{self.call(op)?;Some(self.v.x)}
 fn polygon(&mut self,points:&[[f64;2]])->Option<()>{for(i,p)in points.iter().enumerate(){self.v.points[i*2]=p[0];self.v.points[i*2+1]=p[1];}self.v.a=points.len()as isize;self.call(15)?;Some(())}
 fn fill(&mut self,rect:[f64;4],op:u32)->Option<()>{self.v.rect=rect;self.call(op)?;Some(())}
 fn aligned(&mut self,count:usize)->Option<()>{
  let movement=self.number(11)?/2.;for i in 0..count{self.v.a=i as isize;self.call(26)?;self.v.x+=movement;self.v.y+=movement;self.call(27)?;}self.call(28)?;Some(())
 }
 fn draw(&mut self)->Option<()>{
  if self.call(0)?!=0{self.call(1)?;return Some(())}
  if self.call(2)?==25&&self.call(3)?!=0{self.call(4)?;return Some(())}
  if self.call(2)?==30&&self.call(5)?!=0{
   self.call(10)?;let [left,top,right,bottom]=self.v.rect;
   let image_top=((top+bottom)-self.number(6)?)/2.;let image_bottom=image_top+self.number(6)?;
   let image_left=((left+right)-self.number(7)?)/2.;let image_right=image_left+self.number(7)?;
   self.v.rect=[image_left,image_top,image_right,image_bottom];self.call(8)?;return Some(())
  }
  if self.call(2)?>=9&&self.call(2)?<=21{self.call(9)?;return Some(())}
  self.call(10)?;let whole=self.v.rect;let [left,top,right,bottom]=whole;
  let rc=[left,top+1.,right,bottom-1.];let width=right-left;let height=bottom-top;
  let min_dim=if height-2.<width{height-2.}else{width}-1.;
  let mut cx=((left+right)/2.).floor();let cy=((top+bottom)/2.).floor();let half=(min_dim/2.).floor();let quarter=(min_dim/4.).floor();
  let stroke=self.number(11)?;let bar=if stroke<1.{1.}else{stroke}.round();let arm=half-2.*bar;
  if matches!(self.call(12)?,1|4|5){cx=left+half+1.;}
  match self.call(2)?{
   1=>self.fill([rc[0]+1.,rc[1],rc[2]-1.,rc[3]],13)?,
   0=>self.fill([cx-half,cy-half,cx+half,cy+half],14)?,
   2=>self.polygon(&[[cx-quarter,cy-half],[cx-quarter,cy+half],[cx+half-quarter,cy]])?,
   6=>self.polygon(&[[cx-half,cy-quarter],[cx+half,cy-quarter],[cx,cy+half-quarter]])?,
   8=>self.polygon(&[[cx-arm,cy-bar],[cx-bar,cy-bar],[cx-bar,cy-arm],[cx+bar,cy-arm],[cx+bar,cy-bar],[cx+arm,cy-bar],[cx+arm,cy+bar],[cx+bar,cy+bar],[cx+bar,cy+arm],[cx-bar,cy+arm],[cx-bar,cy+bar],[cx-arm,cy+bar]])?,
   7=>self.polygon(&[[cx-arm,cy-bar],[cx+arm,cy-bar],[cx+arm,cy+bar],[cx-arm,cy+bar]])?,
   3=>self.fill([rc[0]+1.,rc[1]+2.,rc[2]-1.,rc[3]-2.],16)?,
   5|22|28|29=>{},
   23=>{let mut x=(cx-6.).floor();for _ in 0..3{self.fill([x,rc[3]-4.,x+2.,rc[3]-2.],18)?;x+=5.;}},
   24=>{let mut x=cx-4.+self.number(11)?/2.;let middle=cy+self.number(11)?/2.;let length=(half-self.number(11)?).round();for _ in 0..3{
    self.v.points[..6].copy_from_slice(&[x-length,middle-length,x,middle,x-length,middle+length]);self.v.a=3;self.call(19)?;x+=self.number(11)?+3.;
   }},
   4=>self.polygon(&[[cx,cy+half],[cx+half,cy],[cx,cy-half],[cx,cy-quarter],[cx-quarter,cy-quarter],[cx-quarter,cy+quarter],[cx,cy+quarter],[cx,cy+half]])?,
   26=>self.fill(whole,17)?,27=>self.fill([left,top,left+4.,bottom],17)?,
   33=>{let width=(width/3.).ceil();let x=cx-(width/2.).floor();let mut rect=[x,top,x+width,bottom];self.call(20)?;
    match self.call(22)?{4=>self.fill(rect,16)?,1=>{rect[3]+=5.;self.fill(rect,16)?;},3=>{rect[1]-=5.;self.fill(rect,16)?;},2=>{rect[1]-=5.;rect[3]+=5.;self.fill(rect,16)?;},_=>{}}self.call(21)?;
   },
   31=>{let half_height=(min_dim/3.).floor();let s=self.number(11)?;let middle_stroke=self.number(11)?;let bottom_stroke=self.number(11)?;
    self.polygon(&[[left,cy-half_height],[right-s-2.,cy-half_height],[right-middle_stroke-2.-half_height,cy],[right-bottom_stroke-2.,cy+half_height],[left,cy+half_height]])?;
   },
   32=>{let half_width=(min_dim/3.).floor();self.polygon(&[[cx-half_width,cy-half],[cx+half_width,cy-half],[cx+half_width,cy+half],[cx,cy+half-half_width],[cx-half_width,cy+half]])?;},
   mark=>{if mark>=10000{self.v.a=self.call(2)?-10000;self.call(23)?;let measured=self.number(24)?;let mut rect=rc;rect[0]+=(rc[2]-rc[0]-measured)/2.;rect[2]=rect[0]+measured;self.v.rect=rect;self.v.y=rect[3]-2.;self.call(25)?;}else{self.fill(whole,17)?;}},
  }Some(())
 }
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_marker_drawing(context:*mut c_void,native:Native,kind:u32,count:usize)->bool{
 let mut marker=Marker{context,native,v:Value{a:0,b:0,x:0.,y:0.,rect:[0.;4],points:[0.;24]}};
 (if kind==0{marker.draw()}else{marker.aligned(count)}).is_some()
}
