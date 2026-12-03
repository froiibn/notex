//! Position, scroll and visual-unit arithmetic for typed Editor callbacks.
#[unsafe(no_mangle)]
extern "C" fn notex_editor_dispatch_offset(position: isize, delta: isize) -> isize {
    position.wrapping_add(delta)
}

#[unsafe(no_mangle)]
extern "C" fn notex_editor_dispatch_caret(current: i32, requested: isize, margin: i32) -> i32 {
    current.wrapping_add((requested as i32).wrapping_sub(margin))
}

#[unsafe(no_mangle)]
extern "C" fn notex_editor_dispatch_scroll(current: i32, columns: usize, width: f64) -> i32 {
    // The native contract supplies a representable pixel delta. Keep the
    // original narrowing before multiplication and truncation before addition.
    current.wrapping_add(((columns as i32 as f64) * width) as i32)
}

#[unsafe(no_mangle)]
extern "C" fn notex_editor_dispatch_scale(value: isize) -> f64 {
    value as f64 / 100.0_f32 as f64
}

#[unsafe(no_mangle)]
extern "C" fn notex_editor_dispatch_image_scale(value: f32) -> f32 {
    value / 100.0_f32
}

#[unsafe(no_mangle)]
extern "C" fn notex_editor_dispatch_stroke_units(value: f64) -> f64 {
    value * 100.0
}

#[unsafe(no_mangle)]
extern "C" fn notex_editor_dispatch_negate(value:isize)->isize{value.wrapping_neg()}
