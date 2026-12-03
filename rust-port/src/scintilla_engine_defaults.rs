//! Default engine state and native storage specialization policy.
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_engine_default_values(kind:u32,output:*mut i64){
 let values:&[i64]=match kind{0=>&[0,0,0,1],1=>&[0,0,0,-1,-1,-1,35,0,0,1,0,0,0,0,1,-1,0x7ffffff,0],_=>&[0,0xff000000,0xffffffff,0xff0000ff,0,256,1]};
 unsafe{std::ptr::copy_nonoverlapping(values.as_ptr(),output,values.len());}
}
#[unsafe(no_mangle)]pub extern "C" fn notex_engine_line_vector_kind(large:bool)->u32{u32::from(large)}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_engine_style_at(styles:bool,context:*const std::ffi::c_void,position:isize,native:unsafe extern "C" fn(*const std::ffi::c_void,isize)->i8)->i8{if styles{unsafe{native(context,position)}}else{0}}
#[unsafe(no_mangle)]pub extern "C" fn notex_engine_has_line_index(flags:i32)->bool{flags!=0}
#[unsafe(no_mangle)]pub extern "C" fn notex_editor_pointer_close(x1:f64,y1:f64,x2:f64,y2:f64,threshold_x:f64,threshold_y:f64)->bool{
 if (x2-x1).abs()>threshold_x{return false;}
 if (y2-y1).abs()>threshold_y{return false;}
 true
}
