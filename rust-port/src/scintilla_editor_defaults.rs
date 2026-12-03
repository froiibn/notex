//! Original editor default values, with native fields retaining their ABI.
#[unsafe(no_mangle)]unsafe extern "C" fn notex_editor_defaults(output:*mut i64){
 const VALUES:[i64;64]=[0,0,0,100,-1,0,1,1,0,3,3,10000000,10000000,0,0,0,1,0,0,-1,-1,0,0,0,0,0,0,-1,9,50,8,0,0,0,0,50,1,2000,1,1,0,0,0,0,0,0,0,0,0,0,-1,0,0,0,0,0,0,0,8388607,1,0,0,0,1];
 unsafe{std::ptr::copy_nonoverlapping(VALUES.as_ptr(),output,VALUES.len())};
}
#[unsafe(no_mangle)]unsafe extern "C" fn notex_editor_clock_defaults(idler:bool,output:*mut i64){
 const TIMER:[i64;3]=[0,0,0];const IDLER:[i64;3]=[0,0,0];
 let values=if idler{&IDLER}else{&TIMER};unsafe{std::ptr::copy_nonoverlapping(values.as_ptr(),output,3)};
}
#[unsafe(no_mangle)]extern "C" fn notex_editor_slop(policy:usize,slop:isize)->u64{
 u64::from(policy as u32)|(u64::from(slop as u32)<<32)
}
#[unsafe(no_mangle)]extern "C" fn notex_editor_key_field(value:usize,modifiers:bool)->i32{
 if modifiers{(value>>16)as i32}else{(value&0xffff)as i32}
}
