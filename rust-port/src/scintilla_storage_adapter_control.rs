//! Remaining native storage specialization and callback sequencing policies.
use std::ffi::c_void;
#[unsafe(no_mangle)]
extern "C" fn notex_native_storage_width(large:bool)->usize{if large{std::mem::size_of::<isize>()}else{4}}
#[unsafe(no_mangle)]
extern "C" fn notex_contraction_initial_lines()->isize{1}
#[unsafe(no_mangle)]
extern "C" fn notex_contraction_native_flag(value:i32)->bool{value==1}
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_storage_sequence(ctx:*mut c_void,call:unsafe extern "C-unwind" fn(*mut c_void,i32,isize),line:isize,insert:bool){
    if insert{for op in 0..8{unsafe{call(ctx,op,line);}}}else{for op in 8..12{unsafe{call(ctx,op,line);}}}
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_decoration_native_empty(ctx:*const c_void,runs:unsafe extern "C" fn(*const c_void)->isize,all_same:unsafe extern "C" fn(*const c_void)->bool)->bool{
    unsafe{runs(ctx)==1&&all_same(ctx)}
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_decoration_native_view(ctx:*mut c_void,count:usize,assign:unsafe extern "C" fn(*mut c_void,usize)){
    for index in 0..count{unsafe{assign(ctx,index);}}
}
