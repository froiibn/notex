//! Direct2D gradient, image, pattern, copy and stadium construction policies.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Rect{left:f64,top:f64,right:f64,bottom:f64}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Point{x:f64,y:f64}
#[repr(C)]#[derive(Clone,Copy)]pub struct Request{rect:Rect,start:Point,end:Point,points:*const Point,count:usize,stroke:u32,fill:u32,width:f64,corner:f64,image_width:i32,image_height:i32,options:u32,reserved:u32,pixels:*const u8}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,x:f64,y:f64,rect:Rect}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
unsafe extern "C"{fn notex_rgba_to_bgra(dest:*mut u8,source:*const u8,count:usize);}
struct Bitmap{context:*mut c_void,call:Call}
fn floats(r:Rect)->Rect{Rect{left:r.left as f32 as f64,top:r.top as f32 as f64,right:r.right as f32 as f64,bottom:r.bottom as f32 as f64}}
fn inset_f(r:Rect,d:f32)->Rect{Rect{left:(r.left as f32+d)as f64,top:(r.top as f32+d)as f64,right:(r.right as f32-d)as f64,bottom:(r.bottom as f32-d)as f64}}
impl Bitmap{
 fn q(&self,operation:u32,mut value:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,operation,&mut value)}{Ok(value)}else{Err(())}}
 fn get(&self,operation:u32)->Result<Value,()>{self.q(operation,Value::default())}
 fn a(&self,operation:u32,a:isize)->Result<Value,()>{self.q(operation,Value{a,..Value::default()})}
 fn point(&self,op:u32,x:f64,y:f64,radius:f32)->Result<(),()>{self.q(op,Value{x:x as f32 as f64,y:y as f32 as f64,rect:Rect{left:radius as f64,..Rect::default()},..Value::default()})?;Ok(())}
 fn rect(&self,op:u32,rect:Rect,width:f32,radius:f32)->Result<(),()>{self.q(op,Value{rect,x:width as f64,y:radius as f64,..Value::default()})?;Ok(())}
 fn colour(&self,colour:u32)->Result<(),()>{self.a(31,colour as isize)?;Ok(())}
 fn run(&self,kind:u32,r:Request)->Result<(),()>{match kind{
  7=>{if self.get(1)?.a==0{self.get(2)?;return Ok(());}let hr=self.get(3)?.a as i32;if hr>=0&&self.get(5)?.a!=0{let hr=self.q(6,Value{a:1,b:1,c:0,..Value::default()})?.a as i32;if hr>=0&&self.get(7)?.a!=0{self.rect(8,floats(r.rect),0.0,0.0)?;}}}
  10=>{if self.get(0)?.a!=0{let end=if r.options==0{Point{x:r.rect.right,y:r.rect.top}}else{Point{x:r.rect.left,y:r.rect.bottom}};let count=self.get(9)?.a as usize;for index in 0..count{let stop=self.a(10,index as isize)?;self.q(11,Value{a:stop.a,x:stop.x as f32 as f64,..Value::default()})?;}
   let hr=self.get(12)?.a as i32;if hr<0||self.get(13)?.a==0{return Ok(());}let hr=self.q(14,Value{rect:Rect{left:r.rect.left as f32 as f64,top:r.rect.top as f32 as f64,right:end.x as f32 as f64,bottom:end.y as f32 as f64},..Value::default()})?.a as i32;if hr>=0&&self.get(15)?.a!=0{self.rect(16,floats(Rect{left:r.rect.left.round(),right:r.rect.right.round(),..r.rect}),0.0,0.0)?;}
  }}
  11=>{if self.get(0)?.a!=0{let mut rect=r.rect;if rect.right-rect.left>r.image_width as f64{rect.left+=((rect.right-rect.left-r.image_width as f64)/2.0).floor();}rect.right=rect.left+r.image_width as f64;if rect.bottom-rect.top>r.image_height as f64{rect.top+=((rect.bottom-rect.top-r.image_height as f64)/2.0).floor();}rect.bottom=rect.top+r.image_height as f64;
   let byte_count=4i32.wrapping_mul(r.image_height).wrapping_mul(r.image_width);self.a(17,byte_count as isize)?;let dest=self.get(18)?.a as *mut u8;let count=(r.image_height as isize).wrapping_mul(r.image_width as isize)as usize;unsafe{notex_rgba_to_bgra(dest,r.pixels,count)};
   let hr=self.q(19,Value{a:r.image_width as isize,b:r.image_height as isize,c:87,d:1,x:72.0,y:72.0,..Value::default()})?.a as i32;if hr>=0{self.rect(20,floats(rect),0.0,0.0)?;}
  }}
  13=>self.stadium(r)?,
  14=>{self.get(4)?;let hr=self.get(3)?.a as i32;if hr>=0&&self.get(5)?.a!=0{let source=floats(Rect{left:r.start.x,top:r.start.y,right:r.start.x+(r.rect.right-r.rect.left),bottom:r.start.y+(r.rect.bottom-r.rect.top)});self.rect(38,source,0.0,0.0)?;self.rect(37,floats(r.rect),0.0,0.0)?;}}
  _=>return Err(())
 }Ok(())}
 fn stadium(&self,r:Request)->Result<(),()>{if self.get(0)?.a==0{return Ok(());}
if r.rect.right-r.rect.left<r.rect.bottom-r.rect.top{self.get(34)?;return Ok(());}let radius=((r.rect.bottom-r.rect.top)/2.0)as f32;let width=r.width as f32;let fill_radius=radius-width;let half=width/2.0;
  if r.options==0{let rect=floats(r.rect);self.colour(r.fill)?;self.rect(35,inset_f(rect,width),0.0,fill_radius)?;self.colour(r.stroke)?;self.rect(36,inset_f(rect,half),width,radius)?;return Ok(());}
  let inner_left=r.rect.left+radius as f64;let inner_right=r.rect.right-radius as f64;
  self.get(21)?;if self.get(22)?.a==0{return Ok(());}self.get(23)?;if self.get(24)?.a!=0{
   let half=half as f64;let centre_y=(r.rect.top+r.rect.bottom)/2.0;
   match r.options&15{
    1=>{self.point(25,r.rect.left+half,r.rect.top+half,0.0)?;self.point(26,r.rect.left+half,r.rect.bottom-half,0.0)?;}
    2=>{self.point(25,inner_left+half,r.rect.top+half,0.0)?;self.point(26,r.rect.left+half,centre_y,0.0)?;self.point(26,inner_left+half,r.rect.bottom-half,0.0)?;}
    _=>{self.point(25,inner_left+half,r.rect.top+half,0.0)?;self.point(27,inner_left+half,r.rect.bottom-half,fill_radius)?;}
   }
   match r.options&240{
    16=>{self.point(26,r.rect.right-half,r.rect.bottom-half,0.0)?;self.point(26,r.rect.right-half,r.rect.top+half,0.0)?;}
    32=>{self.point(26,inner_right-half,r.rect.bottom-half,0.0)?;self.point(26,r.rect.right-half,centre_y,0.0)?;self.point(26,inner_right-half,r.rect.top+half,0.0)?;}
    _=>{self.point(26,inner_right-half,r.rect.bottom-half,0.0)?;self.point(27,inner_right-half,r.rect.top+half,fill_radius)?;}
   }
   self.get(28)?;self.get(29)?;self.get(30)?;
  }self.colour(r.fill)?;self.get(32)?;self.colour(r.stroke)?;self.rect(33,Rect::default(),width,0.0)?;Ok(())
 }
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_d2d_bitmap(context:*mut c_void,kind:u32,request:*const Request,call:Call)->bool{Bitmap{context,call}.run(kind,unsafe{request.read()}).is_ok()}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_d2d_scalars(kind:u32,input:*const f64,output:*mut f32,colour:u32){
 let get=|index|unsafe{input.add(index).read()};let values=match kind{
  0=>[get(0)as f32,get(1)as f32,get(2)as f32,get(3)as f32],
  1=>[get(0)as f32,get(1)as f32,0.0,0.0],
  2=>{let d=get(4)as f32;[get(0)as f32+d,get(1)as f32+d,get(2)as f32-d,get(3)as f32-d]},
  3=>[(colour&255)as f32/255.0,((colour>>8)&255)as f32/255.0,((colour>>16)&255)as f32/255.0,(colour>>24)as f32/255.0],_=>[0.0;4]
 };for(index,value)in values.into_iter().enumerate(){unsafe{output.add(index).write(value)};}
}
