//! Adaptive document action duration policy. Native CRT lround is retained as
//! the Windows numeric primitive so domain/long-width behavior stays identical.
unsafe extern "C" {
    fn lround(value: f64) -> std::ffi::c_long;
}
#[unsafe(no_mangle)]
extern "C" fn notex_document_duration_sample(
    current: f64,
    minimum: f64,
    maximum: f64,
    count: usize,
    elapsed: f64,
) -> f64 {
    if count < 8 {
        return current;
    }
    let sample = elapsed / count as f64;
    let blended = 0.25 * sample + 0.75 * current;
    // Preserve std::clamp argument/NaN/negative-zero ordering.
    if blended < minimum {
        minimum
    } else if maximum < blended {
        maximum
    } else {
        blended
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_document_duration_actions(current: f64, allowed: f64) -> usize {
    unsafe { lround(allowed / current) as usize }
}
