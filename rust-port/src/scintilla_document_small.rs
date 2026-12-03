//! Primitive document ranges and line-length arithmetic.
use std::ffi::c_void;
#[unsafe(no_mangle)]pub extern "C" fn notex_document_small_range(kind:u32,start:isize,end:isize,other_start:isize,other_end:isize)->isize{
 match kind{0=>isize::from(start==other_start&&end==other_end),1=>isize::from(start!=-1&&end!=-1),2=>isize::from(start==end),3=>if start<=end{start}else{end},4=>if start>end{start}else{end},_=>0}
}
#[unsafe(no_mangle)]pub extern "C" fn notex_document_small_dbcs(lead:u8,trail:u8)->u32{(u32::from(lead)<<8)|u32::from(trail)}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_document_line_length(context:*const c_void,native:unsafe extern "C" fn(*const c_void,isize)->isize,line:isize)->isize{
 // Preserve each supported native compiler's operand evaluation order when
 // the document callback reenters or updates its observable cache.
 #[cfg(target_env="msvc")]
 let(start,next)=unsafe{let start=native(context,line);(start,native(context,line.wrapping_add(1)))};
 #[cfg(not(target_env="msvc"))]
 let(start,next)=unsafe{let next=native(context,line.wrapping_add(1));(native(context,line),next)};
 next.wrapping_sub(start)
}
