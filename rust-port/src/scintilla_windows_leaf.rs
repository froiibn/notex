//! Supported Windows document code-page policy.
#[unsafe(no_mangle)]
extern "C" fn notex_windows_valid_page(page: i32) -> bool {
    matches!(page, 0 | 65001 | 932 | 936 | 949 | 950 | 1361)
}
