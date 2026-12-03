//! Final styling-duration, lexer-change and view-state selection policies.
use std::ffi::c_void;
#[repr(C)]
pub struct Request{position:isize,start:isize,end:isize,length:isize,state:*const c_void,found:bool,duration:f64}
#[unsafe(no_mangle)]
extern "C" fn notex_document_lexer_change_length(start:isize,end:isize)->isize{end.wrapping_sub(start)}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_boundary_next(method:i32,step:*mut usize,r:*mut Request)->i32{
 let current=unsafe{step.read()};
 let operation=match method{
  0=>match current{0=>0,1=>1,2=>2,3=>3,4=>{unsafe{(*r).length=(*r).position.wrapping_sub((*r).start);}4},_=>-1},
  1=>if current==0{if unsafe{(*r).state.is_null()}{6}else{5}}else{-1},
  2=>match current{0=>7,1 if unsafe{(*r).found}=> {8},_=>-1},
  _=>-1,
 };
 if operation>=0{unsafe{step.write(current+1);}}operation
}
