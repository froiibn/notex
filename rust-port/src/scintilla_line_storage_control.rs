//! Remaining line-marker slot and fold-level storage controllers.
use std::ffi::c_void;
#[repr(C)]
pub struct MarkerRequest{line:isize,next:isize,handle:i32,number:i32,all:bool,changed:bool,empty:bool,pointer:*const c_void}
type MarkerCall=unsafe extern "C" fn(*mut c_void,i32,*mut MarkerRequest)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_marker_slot_control(method:i32,ctx:*mut c_void,call:MarkerCall,r:*mut MarkerRequest)->bool{
 macro_rules! call{($op:expr)=>{if !unsafe{call(ctx,$op,r)}{return false;}}}
 unsafe{(*r).next=(*r).line.wrapping_add(1);}
 match method{
  0|1=>{call!(0);if unsafe{(*r).pointer.is_null()}{call!(1);}
if method==0{call!(2);call!(3);}else{call!(4);}},
  2|3=>{call!(if method==2{5}else{8});call!(6);if unsafe{(*r).empty}{call!(7);}},
  _=>return false,
 }true
}
#[repr(C)]
pub struct LevelRequest{line:isize,count:isize,gap:isize,index:isize,value:i32,pointer:*const i32,result:isize}
type LevelCall=unsafe extern "C" fn(*mut c_void,i32,*mut LevelRequest)->bool;
unsafe extern "C"{
 fn notex_fold_level_after_removal(previous:i32,removed:i32,last:bool)->i32;
 fn notex_fold_level_parent(before:*const i32,before_len:usize,after:*const i32,after_len:usize,line:isize)->isize;
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_line_level_control(method:i32,ctx:*mut c_void,call:LevelCall,r:*mut LevelRequest)->bool{
 macro_rules! call{($op:expr)=>{if !unsafe{call(ctx,$op,r)}{return false;}}}
 if method==0{
  call!(0);let line=unsafe{(*r).line};let count=unsafe{(*r).count};if line<0||line>=count{return true;}
  let mut prior=0;
  if line>0{
   unsafe{(*r).index=line-1;}call!(2);let previous=unsafe{(*r).value};unsafe{(*r).index=line;}call!(2);
   prior=unsafe{notex_fold_level_after_removal(previous,(*r).value,line==count-2)};
  }
  call!(3);if line>0{unsafe{(*r).index=line-1;(*r).value=prior;}call!(4);}
 }else{
  call!(1);let gap=unsafe{(*r).gap};call!(0);let following=unsafe{(*r).count}.wrapping_sub(gap);
  let mut before=std::ptr::null();let mut after=std::ptr::null();
  if gap!=0{unsafe{(*r).index=0;}call!(5);before=unsafe{(*r).pointer};}
  if following!=0{unsafe{(*r).index=gap;}call!(5);after=unsafe{(*r).pointer};}
  unsafe{(*r).result=notex_fold_level_parent(before,gap as usize,after,following as usize,(*r).line);}
 }true
}
