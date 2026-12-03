//! Steady-clock tick conversion and reset decision; clock acquisition stays native.
#[repr(C)]
pub struct ElapsedResult {
    seconds: f64,
    reset: bool,
}

#[unsafe(no_mangle)]
extern "C" fn notex_elapsed_period_duration(
    ticks: i64,
    numerator: i64,
    denominator: i64,
    reset: bool,
) -> ElapsedResult {
    // Match chrono::duration_cast's common_type<double, rep, intmax_t>
    // operation order, including the ratio-one specializations.
    let value = ticks as f64;
    let seconds = match (numerator, denominator) {
        (1, 1) => value,
        (1, _) => value / denominator as f64,
        (_, 1) => value * numerator as f64,
        _ => value * numerator as f64 / denominator as f64,
    };
    ElapsedResult { seconds, reset }
}
