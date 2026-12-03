//! Sparse run-store adapter short-circuit, index and mutation sequencing policies.
use std::ffi::c_void;
#[repr(C)]
pub struct Seed{index:isize,count:isize,value:i32}
#[unsafe(no_mangle)]
extern "C" fn notex_run_style_seed()->Seed{Seed{index:0,count:2,value:0}}
#[unsafe(no_mangle)]
extern "C" fn notex_run_style_next_index(run:isize)->isize{run.wrapping_add(1)}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_run_storage_next(method:i32,step:*mut usize)->i32{
 let operations:&[i32]=match method{0=>&[2],1=>&[0,1,2],2=>&[3,4],3=>&[5,6,7],4=>&[8,9],_=>&[]};
 let current=unsafe{step.read()};if let Some(&op)=operations.get(current){unsafe{step.write(current+1);}op}else{-1}
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_run_all_same_as(ctx:*const c_void,all:unsafe extern "C" fn(*const c_void)->bool,first:unsafe extern "C" fn(*const c_void)->i32,value:i32)->bool{unsafe{all(ctx)&&first(ctx)==value}}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_run_end_position(ctx:*const c_void,partition:unsafe extern "C" fn(*const c_void,isize)->isize,position:unsafe extern "C" fn(*const c_void,isize)->isize,value:isize)->isize{unsafe{position(ctx,partition(ctx,value).wrapping_add(1))}}
