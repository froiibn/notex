//! Image metadata, construction, bounds, placement and set-cache policies.
//! Vector/map allocation and native Surface exception scopes remain in the ABI.
use std::ffi::{c_char,c_void};
use crate::scintilla_listbox_geometry::Rect;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Header{pub width:i32,pub height:i32,pub colours:i32,pub bytes:i32}
#[repr(C)]pub struct Frame{pub header:Header,pub pixels:*mut u8,pub size:usize,pub rect:Rect,pub value:u32,pub first:i32,pub y:i32,pub last:i32,pub palette:*mut u32,pub line:*const c_char}
impl Default for Frame{fn default()->Self{unsafe{std::mem::zeroed()}}}
pub type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut Frame,*mut isize)->bool;
unsafe extern "C"{fn strlen(text:*const c_char)->usize;fn memcmp(a:*const c_void,b:*const c_void,count:usize)->i32;fn notex_xpm_header(text:*const u8,header:*mut Header)->bool;fn notex_xpm_decode(lines:*const *const u8,header:Header,pixels:*mut u8,palette:*mut u32)->u8;fn notex_rgba_set_pixel(pixels:*mut u8,colour:u32);}
struct Image{context:*mut c_void,callback:Callback,frame:Frame}
impl Image{
fn q(&mut self,op:u32,a:isize,b:isize)->Result<isize,()>{let mut out=0;if unsafe{(self.callback)(self.context,op,a,b,&mut self.frame,&mut out)}{Ok(out)}else{Err(())}}
fn emit(&mut self,code:i32,first:i32,y:i32,last:i32)->Result<(),()>{if code!=self.frame.value as i32&&first!=last{self.frame.rect=Rect{left:first as f64,top:y as f64,right:last as f64,bottom:y.wrapping_add(1) as f64};self.q(25,code as isize,0)?;self.q(23,0,0)?;}Ok(())}
fn draw_runs(&mut self)->Result<(),()>{let origin_x=self.frame.first;let origin_y=self.frame.y;self.q(23,0,0)?;let mut y=0i32;while y<self.frame.header.height{let mut previous=0i32;let mut first=0i32;let mut x=0i32;while x<self.frame.header.width{let index=(y as usize).wrapping_mul(self.frame.header.width as usize).wrapping_add(x as usize);if index>=self.frame.size{return Ok(());}let code=unsafe{*self.frame.pixels.add(index)} as i32;if code!=previous{self.emit(previous,origin_x.wrapping_add(first),origin_y.wrapping_add(y),origin_x.wrapping_add(x))?;first=x;previous=code;}x+=1;}self.emit(previous,origin_x.wrapping_add(first),origin_y.wrapping_add(y),origin_x.wrapping_add(self.frame.header.width))?;y+=1;}Ok(())}
fn text_lines(&mut self,text:*const c_char)->Result<bool,()>{
 let length=unsafe{strlen(text)};let bytes=text.cast::<u8>();let mut cursor=0usize;
 let next=|cursor:&mut usize|->Option<usize>{while *cursor<length{let index=*cursor;*cursor+=1;if unsafe{*bytes.add(index)}==b'"'{return Some(index);}}None};
 let(Some(first),Some(mut last))=(next(&mut cursor),next(&mut cursor))else{return Ok(false);};
 // Same field/atoi behavior as the existing Rust XPM text parser, without a
 // borrowed input slice or foreign unwind surviving a native allocation call.
 fn next_field(text:&[u8])->&[u8]{let start=text.iter().position(|&b|b!=b' ').unwrap_or(text.len());let after=text[start..].iter().position(|&b|b==b' ').unwrap_or(text.len()-start);let rest=&text[start+after..];let field=rest.iter().position(|&b|b!=b' ').unwrap_or(rest.len());&rest[field..]}
 fn integer(text:&[u8])->i32{let start=text.iter().position(|b|!b.is_ascii_whitespace()).unwrap_or(text.len());let text=&text[start..];let(negative,text)=match text{[b'-',rest @ ..]=>(true,rest),[b'+',rest @ ..]=>(false,rest),_=>(false,text)};let mut value=0i32;for &byte in text.iter().take_while(|b|b.is_ascii_digit()){value=value.saturating_mul(10).saturating_add((byte-b'0') as i32);}if negative{-value}else{value}}
 let rows={let header=unsafe{std::slice::from_raw_parts(bytes.add(first+1),last-first-1)};let height=next_field(header);let colours=next_field(height);i64::from(integer(height))+i64::from(integer(colours))};let Ok(rows)=usize::try_from(rows)else{return Ok(false);};
 self.frame.line=unsafe{text.add(first+1)};self.q(32,0,0)?;
 for _ in 0..rows{let(Some(start),Some(end))=(next(&mut cursor),next(&mut cursor))else{return Ok(false);};self.frame.line=unsafe{text.add(start+1)};self.q(32,0,0)?;last=end;}
 Ok(last+1<length)
}
#[expect(clippy::too_many_arguments, reason = "Native adapter keeps pointer ownership and call arguments explicit")]
fn run(&mut self,kind:u32,text:*const c_char,lines:*const *const u8,a:isize,b:isize,c:isize,d:isize)->Result<isize,()>{match kind{
0=>{let marker=!text.is_null()&&unsafe{memcmp(text.cast(),b"/* X".as_ptr().cast(),4)}==0&&unsafe{memcmp(text.cast(),b"/* XPM */".as_ptr().cast(),9)}==0;if marker{self.q(10,0,0)?;if self.q(11,0,0)?!=0{self.q(12,0,0)?;}}else{self.q(13,0,0)?;}},
1=>{self.frame.header=Header{width:1,height:1,colours:1,bytes:0};self.q(0,0,0)?;self.q(1,0,0)?;self.q(2,32,0)?;if lines.is_null(){return Ok(0);}let mut palette=[0xff000000u32;256];self.frame.palette=palette.as_mut_ptr();self.q(3,0,0)?;
if !unsafe{notex_xpm_header(*lines,&mut self.frame.header)}{return Ok(0);}self.q(4,0,0)?;let size=(self.frame.header.width as usize).wrapping_mul(self.frame.header.height as usize);self.q(5,size as isize,0)?;if self.frame.header.bytes!=1{return Ok(0);}palette.fill(0xff000000);let transparent=unsafe{notex_xpm_decode(lines,self.frame.header,self.frame.pixels,palette.as_mut_ptr())};self.q(2,transparent as isize,0)?;self.q(3,0,0)?;},
2=>{if self.q(20,0,0)?!=0{return Ok(0);}self.q(21,0,0)?;self.q(22,0,0)?;let r=self.frame.rect;let h=self.frame.header;self.frame.y=(r.top+((r.bottom-r.top-h.height as f64)/2.)) as i32;self.frame.first=(r.left+((r.right-r.left-h.width as f64)/2.)) as i32;self.draw_runs()?;},
3=>{if !self.text_lines(text)?{self.q(31,0,0)?;}},
4=>{let size=self.q(40,0,0)?;self.q(if text.is_null(){42}else{41},size,0)?;},
5=>{let size=self.q(40,0,0)?;self.q(42,size,0)?;let mut y=0isize;while y<self.q(44,0,0)?{let mut x=0isize;while x<self.q(45,0,0)?{self.q(46,x,y)?;self.q(47,x,y)?;x+=1;}y+=1;}},
6=>{if a!=self.q(24,0,0)?&&b!=d{self.frame.rect=Rect{left:b as i32 as f64,top:c as i32 as f64,right:d as i32 as f64,bottom:(c as i32).wrapping_add(1) as f64};self.q(25,a,0)?;}},
7|8|12=>{if kind==7{self.q(50,0,0)?;}else if kind==8{self.q(52,0,0)?;}self.q(67,-1,0)?;self.q(68,-1,0)?;},
9=>{if self.q(53,0,0)?!=0{return self.q(54,0,0);}return Ok(0);},
10|11=>{let dimension=kind-10;let getter=60+dimension;let setter=67+dimension;let item=64+dimension;let mut maximum=self.q(getter,0,0)? as i32;if maximum<0{self.q(62,0,0)?;while self.q(63,0,0)?!=0{maximum=maximum.max(self.q(item,0,0)? as i32);self.q(setter,maximum as isize,0)?;self.q(66,0,0)?;}}return Ok(maximum.max(0) as isize);},_=>{}}Ok(0)}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_images_controller(context:*mut c_void,kind:u32,text:*const c_char,lines:*const *const u8,a:isize,b:isize,c:isize,d:isize,callback:Callback)->isize{Image{context,callback,frame:Frame::default()}.run(kind,text,lines,a,b,c,d).unwrap_or(0)}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_xpm_pixel_at(pixels:*const u8,count:usize,width:i32,height:i32,colours:*const u32,x:i32,y:i32)->u32{if count==0||x<0||x>=width||y<0||y>=height{return 0;}let index=(y as usize).wrapping_mul(width as usize).wrapping_add(x as usize);if index>=count{return 0;}
unsafe{*colours.add(*pixels.add(index) as usize)}}
#[unsafe(no_mangle)]pub extern "C" fn notex_rgba_count_bytes(width:i32,height:i32)->i32{width.wrapping_mul(height).wrapping_mul(4)}
#[unsafe(no_mangle)]pub extern "C" fn notex_rgba_scaled(value:i32,scale:f32)->f32{value as f32/scale}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_rgba_pixel_at(pixels:*mut u8,count:usize,width:i32,x:i32,y:i32,colour:u32){let pixel=(y as isize).wrapping_mul(width as isize).wrapping_add(x as isize);if pixel>=0&&(pixel as usize)<count/4{unsafe{notex_rgba_set_pixel(pixels.add(pixel as usize*4),colour);}}}

#[unsafe(no_mangle)]pub extern "C" fn notex_rgba_default_scale()->f32{1.}
