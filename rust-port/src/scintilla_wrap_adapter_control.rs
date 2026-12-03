//! Coordinate adaptation and line-count state around the Rust wrap engine.
#[unsafe(no_mangle)]
pub extern "C" fn notex_wrap_adapter_coordinate(position:isize,base:isize,absolute:bool)->isize {
    if absolute {position.wrapping_add(base)} else {position.wrapping_sub(base)}
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_wrap_adapter_discard(discarded:bool,remaining:usize,original:isize)->isize {
    if discarded {remaining as isize}else{original}
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_wrap_adapter_lines(current:i32,finish:bool)->i32 {
    if finish {current.wrapping_add(1)}else{0}
}
