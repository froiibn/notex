//! Win32 surface support header runtime decisions; typed allocators/codecs remain native.
use core::ffi::c_void;
#[unsafe(no_mangle)]pub extern "C" fn notex_windows_surface_header_predicate(kind:u32,a:usize,b:usize)->bool{match kind{0=>a>b,1=>a!=b,_=>a!=0&&b!=0}}
type Decode=unsafe extern "C" fn(*mut c_void,u32,*mut i32)->bool;
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_text_wide(context:*mut c_void,code_page:i32,out:*mut i32,decode:Decode)->bool{let mut length=0;if !unsafe{decode(context,if code_page==65001{0}else{1},&mut length)}{return false;}
unsafe{out.write(length)};true}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_windows_size_rect(left:i32,top:i32,right:i32,bottom:i32,out:*mut i32){unsafe{out.write(right.wrapping_sub(left));out.add(1).write(bottom.wrapping_sub(top));}}
