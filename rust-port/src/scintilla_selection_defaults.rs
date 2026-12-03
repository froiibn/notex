//! Selection initialization and tentative-commit policy.
use std::ffi::c_void;
#[unsafe(no_mangle)]pub extern "C" fn notex_selection_default(slot:u32)->isize{if slot==3{1}else{0}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_selection_commit(context:*mut c_void,native:unsafe extern "C" fn(*mut c_void,u32,bool)){
 unsafe{native(context,0,false);native(context,1,false);}
}
