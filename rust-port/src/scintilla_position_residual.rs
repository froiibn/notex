//! Remaining compact-position arithmetic and native-container size/default policy.
#[unsafe(no_mangle)]
pub extern "C" fn notex_position_residual_restore(mean:f64,index:isize,packed:f32)->f64 {
    f64::from(packed)+(mean*index as f64)
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_position_residual_width(end:f64,start:f64)->f64 {end-start}
#[unsafe(no_mangle)]
pub extern "C" fn notex_position_residual_add(value:usize,extra:usize)->usize {value.wrapping_add(extra)}
#[unsafe(no_mangle)]
pub extern "C" fn notex_position_residual_add_signed(value:isize,extra:isize)->isize {value.wrapping_add(extra)}
#[unsafe(no_mangle)]
pub extern "C" fn notex_position_residual_default(kind:u32)->i32 {if kind==2 {-1}else{0}}
#[unsafe(no_mangle)]
pub extern "C" fn notex_position_residual_zero()->f32 {0.0}
