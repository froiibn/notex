//! EditView line-layout cache validation, segmentation, worker and wrapping decisions.
use std::ffi::{c_char,c_void};
#[repr(C)]#[derive(Clone,Copy,Default)]struct Value{integer:isize,real:f64,data:*mut c_void,length:usize}
type Call=unsafe extern "C" fn(*mut c_void,u32,usize,*mut Value)->bool;
unsafe extern "C"{fn notex_edit_view_case_force(operation:i32,ch:c_char,previous:c_char)->c_char;}
unsafe fn invoke(c:*mut c_void,f:Call,op:u32,index:usize,mut v:Value)->Result<Value,()>{if unsafe{f(c,op,index,&mut v)}{Ok(v)}else{Err(())}}
unsafe fn get(c:*mut c_void,f:Call,op:u32,index:usize)->Result<Value,()>{unsafe{invoke(c,f,op,index,Value::default())}}
unsafe fn integer(c:*mut c_void,f:Call,op:u32,index:usize)->Result<isize,()>{Ok(unsafe{get(c,f,op,index)}?.integer)}
unsafe fn set(c:*mut c_void,f:Call,op:u32,index:usize,value:isize)->Result<(),()>{unsafe{invoke(c,f,op,index,Value{integer:value,..Value::default()})}?;Ok(())}
unsafe fn real(c:*mut c_void,f:Call,op:u32)->Result<f64,()>{Ok(unsafe{get(c,f,op,0)}?.real)}
unsafe fn setreal(c:*mut c_void,f:Call,op:u32,value:f64)->Result<(),()>{unsafe{invoke(c,f,op,0,Value{real:value,..Value::default()})}?;Ok(())}
unsafe fn force(c:*mut c_void,f:Call,style:usize,ch:isize,previous:isize)->Result<isize,()>{let mode=unsafe{integer(c,f,12,style)}?;Ok(unsafe{notex_edit_view_case_force(mode as i32,ch as c_char,previous as c_char)}as isize)}
unsafe fn layout(c:*mut c_void,f:Call,mut width:i32,multi:bool)->Result<(),()>{
 let line=unsafe{integer(c,f,0,0)}?;
 unsafe{set(c,f,1,0,line)}?;
 let start=unsafe{invoke(c,f,2,0,Value{integer:line,..Value::default()})}?.integer;
 let next=unsafe{invoke(c,f,2,0,Value{integer:line.wrapping_add(1),..Value::default()})}?.integer;
 let maximum=start.wrapping_add(unsafe{integer(c,f,3,0)}?);
 let end=if maximum<next{maximum}else{next};
 width=width.max(20);
 if unsafe{integer(c,f,4,0)}?==1 {
  let length=if unsafe{integer(c,f,5,0)}?!=0{end-start}else{unsafe{invoke(c,f,6,0,Value{integer:line,..Value::default()})}?.integer-start};
  if length==unsafe{integer(c,f,7,0)}?{
   let mut same=true;let mut previous=0;
   for index in 0..length{
    let position=index.wrapping_add(start);
    let ch=unsafe{invoke(c,f,8,0,Value{integer:position,..Value::default()})}?.integer;
    let style=unsafe{invoke(c,f,9,0,Value{integer:position,..Value::default()})}?.integer;
    if same{same=unsafe{integer(c,f,10,index as usize)}?==style;}
    if same{same=unsafe{integer(c,f,11,index as usize)}?==unsafe{force(c,f,style as usize,ch,previous)}?;}
    previous=ch;
   }
   let last=if end>start{unsafe{invoke(c,f,9,0,Value{integer:end-1,..Value::default()})}?.integer}else{0};
   if same{same=unsafe{integer(c,f,10,length as usize)}?==last;}
   let validity=if same{if unsafe{integer(c,f,13,0)}?!=width as isize{2}else{3}}else{0};
   unsafe{set(c,f,14,0,validity)}?;
  }else{unsafe{set(c,f,14,0,0)}?;}
 }
 if unsafe{integer(c,f,4,0)}?==0 {
  unsafe{set(c,f,15,0,0x7ffffff)}?;unsafe{set(c,f,16,0,1)}?;
  let edge=if unsafe{integer(c,f,17,0)}?==2 {let found=unsafe{invoke(c,f,19,0,Value{integer:line,..Value::default()})}?.integer;if found>=start{found-start}else{found}}else{-1};
  unsafe{set(c,f,20,0,edge as i32 as isize)}?;
  let length=(end-start)as i32 as isize;
  unsafe{invoke(c,f,21,0,Value{integer:start,length:length as usize,..Value::default()})}?;
  unsafe{invoke(c,f,22,0,Value{integer:start,length:length as usize,..Value::default()})}?;
  let before=(unsafe{invoke(c,f,6,0,Value{integer:line,..Value::default()})}?.integer-start)as i32 as isize;
  let count=if unsafe{integer(c,f,5,0)}?!=0{length}else{before};
  let last=if length>0{unsafe{integer(c,f,10,(length-1)as usize)}?}else{0};
  if unsafe{integer(c,f,23,0)}?!=0 {let mut previous=0;for index in 0..length {let ch=unsafe{integer(c,f,11,index as usize)}?;let style=unsafe{integer(c,f,10,index as usize)}?;let changed=unsafe{force(c,f,style as usize,ch,previous)}?;unsafe{set(c,f,24,index as usize,changed)}?;previous=ch;}}
  unsafe{set(c,f,26,0,0)}?;unsafe{set(c,f,24,count as usize,0)}?;unsafe{set(c,f,25,count as usize,last)}?;
  unsafe{get(c,f,27,0)}?;
  if count>2000{unsafe{set(c,f,28,0,multi as isize)}?;}
  unsafe{invoke(c,f,29,0,Value{integer:start,length:count as usize,..Value::default()})}?;
  if unsafe{integer(c,f,30,0)}?==1{
   while unsafe{integer(c,f,31,0)}?!=0{if unsafe{integer(c,f,32,0)}?==0{unsafe{get(c,f,33,0)}?;}}
  }else{while unsafe{integer(c,f,31,0)}?!=0{unsafe{get(c,f,33,0)}?;}}
  let segments=unsafe{integer(c,f,34,0)}?as usize;
  if segments!=0 {
   let per_length=(count as i32/1000).max(1)as usize;
   let mut threads=segments.min(per_length).min(unsafe{integer(c,f,35,0)}?as usize);
   if unsafe{integer(c,f,36,0)}?==0 || multi{threads=1;}
   let unicode=unsafe{integer(c,f,37,0)}?==65001;
   unsafe{invoke(c,f,38,0,Value{integer:unicode as isize,real:((threads>1)||multi)as u8 as f64,length:threads,..Value::default()})}?;
  }
  unsafe{set(c,f,39,0,count)}?;unsafe{set(c,f,40,0,before)}?;
  unsafe{set(c,f,41,0,line)}?;unsafe{set(c,f,14,0,2)}?;
  unsafe{get(c,f,52,0)}?;
 }
 if unsafe{integer(c,f,4,0)}?==2 || unsafe{integer(c,f,13,0)}?!=width as isize {
  unsafe{set(c,f,15,0,width as isize)}?;
  let no_wrap=if width==0x7ffffff{true}else{let count=unsafe{integer(c,f,7,0)}?;width as f64>unsafe{invoke(c,f,42,0,Value{integer:count,..Value::default()})}?.real};
  if no_wrap {unsafe{set(c,f,16,0,1)}?;}else{
   if unsafe{integer(c,f,43,0)}?&1!=0{width=width.wrapping_sub(unsafe{real(c,f,44)}?as i32);}
   let mode=unsafe{integer(c,f,45,0)}?;
   let add=match mode{
    0=>unsafe{integer(c,f,46,0)}?as f64*unsafe{real(c,f,44)}?,
    2=>unsafe{integer(c,f,47,0)}?as f64*unsafe{real(c,f,48)}?,
    3=>(unsafe{integer(c,f,47,0)}?as i32).wrapping_mul(2)as f64*unsafe{real(c,f,48)}?,_=>0.0};
   unsafe{setreal(c,f,49,add)}?;
   if unsafe{integer(c,f,45,0)}?!=0{let mut index=0;while index<unsafe{integer(c,f,7,0)}? {let ch=unsafe{integer(c,f,11,index as usize)}?;if ch!=b' ' as isize&&ch!=b'\t' as isize{let at=unsafe{invoke(c,f,42,0,Value{integer:index,..Value::default()})}?.real;let indent=unsafe{real(c,f,50)}?;unsafe{setreal(c,f,49,indent+at)}?;break;}index+=1;}}
   let threshold=width.wrapping_sub((unsafe{real(c,f,44)}?as i32).wrapping_mul(15));
   if unsafe{real(c,f,50)}?>threshold as f64{unsafe{setreal(c,f,49,add)}?;}
   if unsafe{integer(c,f,43,0)}?&2!=0&&unsafe{real(c,f,50)}?<unsafe{real(c,f,44)}?{let average=unsafe{real(c,f,44)}?;unsafe{setreal(c,f,49,average)}?;}
   unsafe{invoke(c,f,51,0,Value{integer:start,length:width as usize,..Value::default()})}?;
  }
  unsafe{set(c,f,14,0,3)}?;
 }
 Ok(())
}
#[unsafe(no_mangle)]unsafe extern "C" fn notex_edit_view_layout(c:*mut c_void,f:Call,present:bool,width:i32,multi:bool)->bool{!present||unsafe{layout(c,f,width,multi)}.is_ok()}
