//! Sparse change-log mutation and reversion controllers.
use std::ffi::c_void;
#[repr(C)]
pub struct Request{i:[isize;4]}
type Call=unsafe extern "C" fn(*mut c_void,i32,*mut Request)->bool;
#[unsafe(no_mangle)]
extern "C" fn notex_change_pointer_present(pointer:*const c_void)->bool{!pointer.is_null()}
#[unsafe(no_mangle)]
extern "C" fn notex_change_optional_log(pointer:*const c_void,log:*const c_void)->*const c_void{if pointer.is_null(){std::ptr::null()}else{log}}
#[unsafe(no_mangle)]
extern "C" fn notex_change_lengths_equal(a:isize,b:isize)->bool{a==b}
#[unsafe(no_mangle)]
extern "C" fn notex_change_delete_guard(position:isize,length:isize,total:isize)->bool{position>=0&&length>=0&&position.wrapping_add(length)<=total}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_change_log_control(method:i32,ctx:*mut c_void,call:Call,r:*mut Request)->bool{
    macro_rules! call{($op:expr)=>{if !unsafe{call(ctx,$op,r)}{return false;}}}
    match method{
        0=>{call!(2);call!(3);call!(4);unsafe{(*r).i[0]=0;}call!(5);call!(6);},
        1=>{call!(21);call!(5);call!(6);},
        2=>{call!(7);call!(8);if unsafe{(*r).i[2]}!=0{call!(9);call!(10);call!(11);call!(12);}else{call!(10);}call!(21);},
        3|4=>{call!(8);if unsafe{(*r).i[2]}==0{call!(13);}call!(if method==3{14}else{15});},
        5=>{call!(24);call!(16);call!(17);},
        6=>{call!(18);call!(19);},
        7=>{call!(21);call!(22);},
        _=>return false,
    }true
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_change_reversion_control(method:i32,ctx:*mut c_void,call:Call,r:*mut Request)->bool{
    macro_rules! call{($op:expr)=>{if !unsafe{call(ctx,$op,r)}{return false;}}}
    match method{
        0=>{call!(0);if unsafe{(*r).i[0]}==0{call!(1);call!(2);}call!(3);},
        1=>{call!(4);call!(3);},
        2=>{call!(5);call!(6);},
        3=>{call!(7);call!(0);if unsafe{(*r).i[0]}!=0{call!(8);call!(9);}},
        _=>return false,
    }true
}
