//! DirectWrite inline representation COM response policies.
use core::ffi::c_void;
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut isize)->bool;
const E_POINTER:i32=0x80004003u32 as i32;
#[repr(C)]pub struct Metrics{width:f32,height:f32,baseline:f32,sideways:i32}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_d2d_blob_query(context:*mut c_void,call:Call)->i32{
 let step=|op|{let mut value=0;let ok=unsafe{call(context,op,&mut value)};(ok,value)};
 if step(0).1==0{return E_POINTER;}step(1);if step(2).1!=0{step(3);}
if step(4).1!=0{step(3);}
if step(5).1==0{0x80004002u32 as i32}else{0}
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_d2d_blob_metrics(width:f64,out:*mut Metrics)->i32{if out.is_null(){return E_POINTER;}
unsafe{out.write(Metrics{width:width as f32,height:2.0,baseline:1.0,sideways:0})};0}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_d2d_blob_overhang(out:*mut f32)->i32{if out.is_null(){return E_POINTER;}for index in 0..4{unsafe{out.add(index).write(0.0)};}0}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_d2d_blob_break(before:*mut i32,after:*mut i32)->i32{if before.is_null()||after.is_null(){return E_POINTER;}
unsafe{before.write(0);after.write(0)};0}
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_d2d_blob_fixed(kind:u32)->u32{if kind==0{0}else{1}}
