//! Marker linked-list traversal and per-line marker queries.
use std::ffi::c_void;
#[repr(C)]
pub struct ListRequest{target:i32,handle:i32,number:i32,done:bool,found:bool,result:i32,pointer:*const c_void}
type ListCall=unsafe extern "C" fn(*mut c_void,i32,*mut ListRequest);
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_marker_list_query(method:i32,ctx:*mut c_void,call:ListCall,r:*mut ListRequest){
 let mut bits=0u32;let mut which=unsafe{(*r).target};
 loop{
  unsafe{call(ctx,0,r);}if unsafe{(*r).done}{break;}
  unsafe{call(ctx,1,r);}
  match method{
   0=>bits|=1u32.wrapping_shl(unsafe{(*r).number} as u32),
   1=>if unsafe{(*r).handle==(*r).target}{unsafe{(*r).found=true;}return;},
   2=>{if which==0{return;}which=which.wrapping_sub(1);},
   _=>return,
  }
  unsafe{call(ctx,2,r);}
 }
 unsafe{(*r).pointer=std::ptr::null();(*r).result=bits as i32;}
}
#[unsafe(no_mangle)]
extern "C" fn notex_marker_handle_matches(value:i32,target:i32)->bool{value==target}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_marker_number_remove(number:i32,target:i32,all:bool,performed:*mut bool)->bool{
 if (all||!unsafe{performed.read()})&&number==target{unsafe{performed.write(true);}true}else{false}
}
#[repr(C)]
pub struct LineRequest{line:isize,index:i32,mask:i32,result:isize,slot:*const c_void,node:*const c_void,length:isize,flag:bool,value:i32}
type LineCall=unsafe extern "C" fn(*mut c_void,i32,*mut LineRequest);
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_line_marker_query(method:i32,ctx:*mut c_void,call:LineCall,r:*mut LineRequest){
 macro_rules! call{($op:expr)=>{unsafe{call(ctx,$op,r);}}}
 unsafe{(*r).result=if method==3{0}else{-1};}
 match method{
  0=>{unsafe{(*r).line=0;}loop{call!(0);if unsafe{(*r).line>=(*r).length}{break;}call!(1);if !unsafe{(*r).slot.is_null()}{call!(2);if unsafe{(*r).flag}{unsafe{(*r).result=(*r).line;}return;}}
unsafe{(*r).line=(*r).line.wrapping_add(1);}}},
  1..=3=>{
   call!(0);if unsafe{(*r).length==0||(*r).line<0}{return;}call!(0);if unsafe{(*r).line>=(*r).length}{return;}call!(1);if unsafe{(*r).slot.is_null()}{return;}
   if method==3{call!(4);unsafe{(*r).result=(*r).value as isize;}}else{call!(3);if !unsafe{(*r).node.is_null()}{call!(if method==1{5}else{6});unsafe{(*r).result=(*r).value as isize;}}}
  },
  4=>{unsafe{(*r).line=(*r).line.max(0);}call!(0);let length=unsafe{(*r).length};while unsafe{(*r).line}<length{call!(1);if !unsafe{(*r).slot.is_null()}{call!(4);if unsafe{(*r).value&(*r).mask}!=0{unsafe{(*r).result=(*r).line;}return;}}
unsafe{(*r).line=(*r).line.wrapping_add(1);}}},
  _=>{},
 }
}
