//! Runtime header policies; native C++ retains generic operators and constexpr evaluation.
use core::ffi::c_void;
#[repr(C)]
pub struct Pair{a:isize,b:isize,changed:i32,reserved:i32}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_wrap_pending(kind:u32,start:isize,end:isize,first:isize,last:isize,out:*mut Pair){
 let (a,b,changed)=match kind{
  0=>(0x7ff_ffff,0x7ff_ffff,false),
  1=>(if start==first{start.wrapping_add(1)}else{start},end,false),
  2=>(start,end,start<end),
  _=>{let needed=start<end;let a=start.min(first);let b=if end<last||!needed{last}else{end};(a,b,start>first||end<last||!needed)}
 };unsafe{out.write(Pair{a,b,changed:i32::from(changed),reserved:0})};
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_work_needed(need:bool,items:i32,up_to:isize,new_items:i32,position:isize,out:*mut Pair){
 let (a,b)=if !need{(0,0)}else{(if new_items&1!=0&&up_to<position{position}else{up_to},(items|new_items)as isize)};
 unsafe{out.write(Pair{a,b,changed:0,reserved:0})};
}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut bool)->bool;
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_set_appearance(context:*mut c_void,call:Call)->bool{
 let mut changed=false;if !unsafe{call(context,0,&mut changed)}{return false;}
 if changed{if !unsafe{call(context,1,&mut changed)}{return false;}
if !unsafe{call(context,2,&mut changed)}{return false;}}
 changed
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_optional_fold(value:isize,out:*mut i32)->bool{
 if value<0{return false;}
unsafe{out.write(value as i32)};true
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_editor_scroll_equal(x:i32,top:isize,other_x:i32,other_top:isize)->bool{x==other_x&&top==other_top}
#[unsafe(no_mangle)]
pub extern "C" fn notex_editor_scroll_or(a:i32,b:i32)->i32{a|b}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_point_parameters(x:usize,y:isize,margin:i32,out:*mut f64){unsafe{out.write(x as f64-margin as f64);out.add(1).write(y as f64);}}
