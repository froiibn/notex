//! GDI shape, bitmap, gradient and image algorithms; Win32 drawing stays typed ABI.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Rect{left:f64,top:f64,right:f64,bottom:f64}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Point{x:f64,y:f64}
#[repr(C)]#[derive(Clone,Copy)]pub struct Request{rect:Rect,start:Point,end:Point,points:*const Point,count:usize,stroke:u32,fill:u32,width:f64,corner:f64,image_width:i32,image_height:i32,options:u32,reserved:u32,pixels:*const u8}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,c:isize,d:isize,x:f64,y:f64,rect:Rect}
#[repr(C)]pub struct Stop{position:f64,colour:u32}
unsafe extern "C"{fn notex_geometry_mix_proportion(a:u32,b:u32,proportion:f64)->u32;fn notex_rgba_to_bgra(dest:*mut u8,source:*const u8,count:usize);}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Gdi{context:*mut c_void,call:Call}
fn premultiply(colour:u32)->u32{let a=colour>>24;let r=(colour&255)*a/255;let g=((colour>>8)&255)*a/255;let b=((colour>>16)&255)*a/255;(a<<24)|(r<<16)|(g<<8)|b}
fn integer_rect(r:Rect)->Rect{Rect{left:r.left as i32 as f64,top:r.top as i32 as f64,right:r.right as i32 as f64,bottom:r.bottom as i32 as f64}}
unsafe fn pixel(pixels:*mut u32,width:i32,x:i32,y:i32,value:u32){let index=y.wrapping_mul(width).wrapping_add(x);unsafe{pixels.offset(index as isize).write(value)};}
unsafe fn symmetric(pixels:*mut u32,width:i32,height:i32,x:i32,y:i32,value:u32){let other_x=width.wrapping_sub(1).wrapping_sub(x);let other_y=height.wrapping_sub(1).wrapping_sub(y);for(x,y)in[(x,y),(other_x,y),(x,other_y),(other_x,other_y)]{unsafe{pixel(pixels,width,x,y,value)};}}
impl Gdi{
 fn q(&self,op:u32,mut v:Value)->Result<Value,()>{if unsafe{(self.call)(self.context,op,&mut v)}{Ok(v)}else{Err(())}}
 fn ask(&self,op:u32)->Result<Value,()>{self.q(op,Value::default())}
 fn a(&self,op:u32,a:isize)->Result<Value,()>{self.q(op,Value{a,..Value::default()})}
 fn colour(&self,op:u32,colour:u32,width:f64)->Result<(),()>{self.q(op,Value{a:colour as isize,x:width,..Value::default()})?;Ok(())}
 fn rectangle(&self,op:u32,rect:Rect,colour:u32,width:f64)->Result<(),()>{self.q(op,Value{a:colour as isize,x:width,rect,..Value::default()})?;Ok(())}
 fn section(&self,width:i32,height:i32)->Result<Option<*mut u32>,()>{self.q(30,Value{a:width as isize,b:height as isize,..Value::default()})?;if self.ask(31)?.a==0{Ok(None)}else{Ok(Some(self.ask(32)?.a as *mut u32))}}
 fn blend(&self,rect:Rect,width:i32,height:i32)->Result<(),()>{self.q(33,Value{a:width as isize,b:height as isize,c:width as isize,d:height as isize,rect,..Value::default()})?;Ok(())}
 fn run(&self,kind:u32,r:Request)->Result<(),()>{match kind{
  0=>{self.colour(1,r.stroke,r.width)?;self.q(22,Value{x:r.start.x,y:r.start.y,..Value::default()})?;self.q(23,Value{x:r.end.x,y:r.end.y,..Value::default()})?;}
  1|2=>{if kind==1{self.ask(0)?;if r.count<=1{return Ok(());}}self.colour(1,if kind==2{r.stroke&0xff_ffff}else{r.stroke},r.width)?;if kind==2{self.colour(2,r.fill&0xff_ffff,0.0)?;}for index in 0..r.count{let point=unsafe{r.points.add(index).read()};self.q(3,Value{a:point.x as i32 as isize,b:point.y as i32 as isize,..Value::default()})?;}self.ask(if kind==1{4}else{5})?;}
  3=>{self.rectangle(6,r.rect,r.stroke,r.width)?;let inset=Rect{left:r.rect.left+r.width,top:r.rect.top+r.width,right:r.rect.right-r.width,bottom:r.rect.bottom-r.width};self.rectangle(7,inset,r.fill,0.0)?;}
  4=>{self.colour(2,r.stroke,0.0)?;self.rectangle(8,r.rect,0,0.0)?;}
  5=>{if r.fill>>24==255{self.colour(9,r.fill&0xff_ffff,0.0)?;self.rectangle(10,r.rect,0,0.0)?;}else{self.rectangle(11,r.rect,r.fill,0.0)?;}}
  6=>{let rect=self.q(12,Value{rect:r.rect,..Value::default()})?.rect;self.rectangle(7,rect,r.fill,0.0)?;}
  7=>{if self.ask(13)?.a!=0&&self.ask(14)?.a!=0{self.ask(15)?;}else{self.a(16,255)?;}self.rectangle(17,r.rect,0,0.0)?;self.ask(18)?;}
  8=>{self.colour(1,r.stroke,r.width)?;self.colour(2,r.fill,0.0)?;let mut rect=integer_rect(r.rect);rect.left+=1.0;rect.right-=1.0;self.q(19,Value{a:8,b:8,rect,..Value::default()})?;}
  9=>self.alpha(r)?,10=>self.gradient(r)?,11=>self.image(r)?,
  12=>{self.colour(1,r.stroke,r.width)?;self.colour(2,r.fill,0.0)?;self.rectangle(20,r.rect,0,0.0)?;}
  13=>{self.ask(24)?;}
  14=>{self.q(21,Value{a:(r.rect.right-r.rect.left)as i32 as isize,b:(r.rect.bottom-r.rect.top)as i32 as isize,x:r.start.x,y:r.start.y,rect:r.rect,..Value::default()})?;}
  _=>return Err(())
 }Ok(())}
 fn alpha(&self,r:Request)->Result<(),()>{let rect=integer_rect(r.rect);let width=(rect.right as i32).wrapping_sub(rect.left as i32);let height=(rect.bottom as i32).wrapping_sub(rect.top as i32);
  if width>0{if let Some(pixels)=self.section(width,height)?{
   let corner=(r.corner as i32).min(width.min(height)/2-2);let fill=premultiply(r.fill);let outline=premultiply(r.stroke);
   for y in 0..height{for x in 0..width{let value=if x==0||x==width-1||y==0||y==height-1{outline}else{fill};unsafe{pixel(pixels,width,x,y,value)};}}
   for c in 0..corner{for x in 0..c+1{unsafe{symmetric(pixels,width,height,x,c-x,0)};}}
   for x in 1..corner{unsafe{symmetric(pixels,width,height,x,corner-x,outline)};}
   self.blend(rect,width,height)?;
  }}else{self.colour(35,r.stroke,0.0)?;self.rectangle(36,rect,0,0.0)?;}Ok(())
 }
 fn gradient(&self,r:Request)->Result<(),()>{let rect=integer_rect(r.rect);let width=(rect.right as i32).wrapping_sub(rect.left as i32);let height=(rect.bottom as i32).wrapping_sub(rect.top as i32);
  if let Some(pixels)=self.section(width,height)?{
   if r.options==1{for y in 0..height{let proportion=y as f64/(r.rect.bottom-r.rect.top-1.0);let colour=self.q(34,Value{x:proportion,..Value::default()})?.a as u32;let value=premultiply(colour);for x in 0..width{unsafe{pixel(pixels,width,x,y,value)};}}}
   else{for x in 0..width{let proportion=x as f64/(r.rect.right-r.rect.left-1.0);let colour=self.q(34,Value{x:proportion,..Value::default()})?.a as u32;let value=premultiply(colour);for y in 0..height{unsafe{pixel(pixels,width,x,y,value)};}}}
   self.blend(rect,width,height)?;
  }Ok(())
 }
 fn image(&self,r:Request)->Result<(),()>{let mut rect=r.rect;if rect.right-rect.left>0.0{
  if rect.right-rect.left>r.image_width as f64{rect.left+=((rect.right-rect.left-r.image_width as f64)/2.0).floor();}rect.right=rect.left+r.image_width as f64;
  if rect.bottom-rect.top>r.image_height as f64{rect.top+=((rect.bottom-rect.top-r.image_height as f64)/2.0).floor();}rect.bottom=rect.top+r.image_height as f64;
  if let Some(pixels)=self.section(r.image_width,r.image_height)?{unsafe{notex_rgba_to_bgra(pixels.cast(),r.pixels,(r.image_width as usize).wrapping_mul(r.image_height as usize))};self.blend(rect,r.image_width,r.image_height)?;}
 }Ok(())}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_gdi_draw(context:*mut c_void,kind:u32,request:*const Request,call:Call)->bool{Gdi{context,call}.run(kind,unsafe{request.read()}).is_ok()}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_gdi_gradient(stops:*const Stop,count:usize,proportion:f64)->u32{for index in 0..count.saturating_sub(1){let first=unsafe{(*stops.add(index)).position};let last=unsafe{(*stops.add(index+1)).position};if proportion>=first&&proportion<=last{let amount=(proportion-first)/(last-first);let a=unsafe{(*stops.add(index)).colour};let b=unsafe{(*stops.add(index+1)).colour};return unsafe{notex_geometry_mix_proportion(a,b,amount)};}}0}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_gdi_pixel(pixels:*mut u32,width:i32,x:i32,y:i32,value:u32){unsafe{pixel(pixels,width,x,y,value)};}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_gdi_symmetric(pixels:*mut u32,width:i32,height:i32,x:i32,y:i32,value:u32){unsafe{symmetric(pixels,width,height,x,y,value)};}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_gdi_bitmap_height(height:i32)->i32{height.wrapping_neg()}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_gdi_dib_valid(bitmap:bool,pixels:usize)->bool{bitmap&&pixels!=0}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_gdi_pixel_pack(b:u8,g:u8,r:u8,a:u8)->u32{(a as u32)<<24|(r as u32)<<16|(g as u32)<<8|b as u32}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_gdi_alpha_scaled(component:u8,alpha:u32)->u8{(component as u32).wrapping_mul(alpha).wrapping_div(255)as u8}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_gdi_premultiplied(colour:u32)->u32{premultiply(colour)}
