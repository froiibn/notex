//! Residual N–Z lexer entry-point option and document-span policy.
use std::ffi::c_char;
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_lexer_tail_pack(values:*const u32,count:usize)->u32 {
    let mut result=0;for index in 0..count.min(32){result|=unsafe{values.add(index).read()}.wrapping_shl(index as u32);}result
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_tail_truth(value:i32)->bool {value!=0}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_tail_nonzero_length(value:isize)->bool {value!=0}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_tail_has_previous(line:isize)->bool {line>0}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_tail_end(start:usize,length:isize)->usize {start.wrapping_add(length as usize)}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_tail_subtract(end:isize,start:isize)->isize {end.wrapping_sub(start)}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_tail_registry(start:usize,length:isize,size:usize)->usize {
    if start>size||length<0 {usize::MAX}else{(length as usize).min(size-start)}
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_tail_previous(line:isize,kind:u32)->isize {
    if kind==2||line>0 {line.wrapping_sub(1)}else if kind==1 {-1}else{line}
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_lexer_tail_style(style:i32,clear:*const i32,count:usize,fallback:i32)->i32 {
    for index in 0..count{if style==unsafe{clear.add(index).read()}{return fallback;}}style
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_lexer_tail_style_in(style:i32,tests:*const i32,count:usize)->bool {
    for index in 0..count{if style==unsafe{tests.add(index).read()}{return true;}}false
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_tail_position_valid(position:isize,end:isize)->bool {position>=0&&position<=end}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_tail_attribute(state:i32)->bool {state&1!=0}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_tail_at_start(start:usize)->bool {start==0}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_lexer_tail_text_present(text:*const c_char)->bool {!text.is_null()&&unsafe{text.read()}!=0}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_tail_parse_ok(parsed:i32)->bool {parsed==1}
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_tail_pointer(pointer:*const std::ffi::c_void)->bool {!pointer.is_null()}
