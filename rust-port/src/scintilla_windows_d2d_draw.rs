//! Direct2D geometry and raster command policies; COM resources stay native.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Rect{left:f64,top:f64,right:f64,bottom:f64}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Point{x:f64,y:f64}
#[repr(C)]#[derive(Clone,Copy)]pub struct Request{rect:Rect,start:Point,end:Point,points:*const Point,count:usize,stroke:u32,fill:u32,width:f64,corner:f64,image_width:i32,image_height:i32,options:u32,reserved:u32,pixels:*const u8}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,x:f64,y:f64,rect:Rect}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Draw{context:*mut c_void,call:Call}
fn floats(r:Rect)->Rect{Rect{left:r.left as f32 as f64,top:r.top as f32 as f64,right:r.right as f32 as f64,bottom:r.bottom as f32 as f64}}
fn inset(r:Rect,d:f64)->Rect{Rect{left:r.left+d,top:r.top+d,right:r.right-d,bottom:r.bottom-d}}
fn inset_f(r:Rect,d:f32)->Rect{Rect{left:(r.left as f32+d)as f64,top:(r.top as f32+d)as f64,right:(r.right as f32-d)as f64,bottom:(r.bottom as f32-d)as f64}}
fn minimum(a:f64,b:f64)->f64{if b<a{b}else{a}}
impl Draw{
 fn q(&self,operation:u32,mut value:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,operation,&mut value)}{Ok(value)}else{Err(())}}
 fn get(&self,operation:u32)->Result<Value,()>{self.q(operation,Value::default())}
 fn a(&self,operation:u32,a:isize)->Result<Value,()>{self.q(operation,Value{a,..Value::default()})}
 fn colour(&self,colour:u32)->Result<(),()>{self.a(0,colour as isize)?;Ok(())}
 fn rect(&self,op:u32,rect:Rect,width:f64,radius:f64)->Result<(),()>{self.q(op,Value{x:width as f32 as f64,y:radius,rect,..Value::default()})?;Ok(())}
 fn point(&self,operation:u32,point:Point,mode:isize)->Result<(),()>{self.q(operation,Value{a:mode,x:point.x as f32 as f64,y:point.y as f32 as f64,..Value::default()})?;Ok(())}
 fn figure(&self,r:Request)->Result<(),()>{if self.get(10)?.a!=0&& self.get(11)?.a!=0{let first=unsafe{r.points.read()};self.point(12,first,r.options as isize)?;for index in 1..r.count{let point=unsafe{r.points.add(index).read()};self.point(13,point,0)?;}self.a(14,isize::from(r.options==0))?;self.get(15)?;self.get(16)?;}Ok(())}
 fn run(&self,kind:u32,r:Request)->Result<(),()>{match kind{
  0=>{self.colour(r.stroke)?;if self.q(1,Value{a:1,x:4.0,..Value::default()})?.a!=0{self.q(2,Value{x:r.width as f32 as f64,rect:Rect{left:r.start.x as f32 as f64,top:r.start.y as f32 as f64,right:r.end.x as f32 as f64,bottom:r.end.y as f32 as f64},..Value::default()})?;}}
  1=>{self.get(3)?;if self.get(4)?.a==0||r.count<=1{return Ok(());}let exists=self.a(5,1)?.a;self.get(6)?;if exists==0{return Ok(());}self.colour(r.stroke)?;if self.q(1,Value{a:2,x:4.0,..Value::default()})?.a!=0{self.rect(7,Rect::default(),r.width,0.0)?;}}
  2=>{self.get(8)?;if self.get(4)?.a!=0{let exists=self.a(5,0)?.a;self.get(6)?;if exists!=0{self.colour(r.fill)?;self.get(9)?;self.colour(r.stroke)?;self.rect(17,Rect::default(),r.width,0.0)?;}}}
  3|9=>{let rect=floats(r.rect);let width=r.width as f32;let fill=inset_f(rect,width);let outline=inset_f(rect,width/2.0);if self.get(4)?.a!=0{self.colour(r.fill)?;if kind==3||r.corner==0.0{self.rect(18,fill,0.0,0.0)?;self.colour(r.stroke)?;self.rect(19,outline,r.width,0.0)?;}else{let corner=r.corner as f32;self.rect(20,fill,0.0,(corner-1.0)as f64)?;self.colour(r.stroke)?;self.rect(21,outline,r.width,corner as f64)?;}}}
  4=>{if self.get(4)?.a!=0{let rect=floats(inset(r.rect,r.width/2.0));self.colour(r.stroke)?;self.rect(19,rect,r.width,0.0)?;}}
  5=>{if self.get(4)?.a!=0{self.colour(r.fill)?;self.rect(18,floats(r.rect),0.0,0.0)?;}}
  6=>{let divisions=self.get(22)?.a;let rect=self.q(23,Value{a:divisions,rect:r.rect,..Value::default()})?.rect;self.q(24,Value{a:r.fill as isize,rect,..Value::default()})?;}
  8=>{if self.get(4)?.a!=0{let min_dimension=(minimum(r.rect.right-r.rect.left,r.rect.bottom-r.rect.top)as f32)/2.0;let radius=minimum(4.0,min_dimension as f64)as f32;self.colour(r.fill)?;if r.fill==r.stroke{self.rect(20,floats(r.rect),0.0,radius as f64)?;}else{self.rect(20,floats(inset(r.rect,1.0)),0.0,(radius-1.0)as f64)?;self.colour(r.stroke)?;self.rect(21,floats(inset(r.rect,0.5)),r.width,radius as f64)?;}}}
  12=>{if self.get(4)?.a!=0{let centre=Rect{left:((r.rect.left+r.rect.right)/2.0)as f32 as f64,top:((r.rect.top+r.rect.bottom)/2.0)as f32 as f64,..Rect::default()};let radius=((r.rect.right-r.rect.left)/2.0-r.width)as f32;self.colour(r.fill)?;self.rect(25,centre,0.0,radius as f64)?;let radius=((r.rect.right-r.rect.left)/2.0-r.width/2.0)as f32;self.colour(r.stroke)?;self.rect(26,centre,r.width,radius as f64)?;}}
  15=>self.figure(r)?,_=>return Err(())
 }Ok(())}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_d2d_draw(context:*mut c_void,kind:u32,request:*const Request,call:Call)->bool{Draw{context,call}.run(kind,unsafe{request.read()}).is_ok()}
