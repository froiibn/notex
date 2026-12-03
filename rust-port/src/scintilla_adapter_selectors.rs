//! Residual ABI operation selection from byte folding, case conversion and selections.
#[unsafe(no_mangle)]
extern "C" fn notex_case_converter_pointer(conversion:i32,fold:usize,upper:usize,lower:usize)->usize{match conversion{0=>fold,1=>upper,2=>lower,_=>0}}
#[unsafe(no_mangle)]
extern "C" fn notex_case_string_capacity(length:usize,expansion:usize)->usize{length.wrapping_mul(expansion)}
#[unsafe(no_mangle)]
extern "C" fn notex_case_unicode_single_byte(length:usize,capacity:usize)->bool{length==1&&capacity>0}
#[unsafe(no_mangle)]
extern "C" fn notex_selection_drop_allowed(count:usize,remove:usize)->bool{count>1&&remove<count}
