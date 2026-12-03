use windows_sys::Win32::Globalization::{
    GetACP, GetLocaleInfoEx, LOCALE_IDEFAULTANSICODEPAGE, LOCALE_NAME_SYSTEM_DEFAULT,
    LOCALE_RETURN_NUMBER,
};

#[path = "encoding_detector_core.rs"]
mod detector_core;

pub(crate) const DETECTION_BYTES: usize = 128 * 1024 + 4;

unsafe extern "C" {
    fn notex_original_detect_code_page(bytes: *const u8, length: usize) -> i32;
}

pub(super) fn detect_code_page(bytes: &[u8]) -> Option<u16> {
    let sample = &bytes[..bytes.len().min(DETECTION_BYTES)];
    if sample.is_empty() {
        return None;
    }
    // SAFETY: the detector reads only the supplied slice during the call.
    let page = unsafe { notex_original_detect_code_page(sample.as_ptr(), sample.len()) };
    u16::try_from(page).ok().filter(|&page| page != 0)
}

pub(super) fn fallback_code_page() -> Option<u16> {
    // SAFETY: GetACP has no arguments.
    let mut page = unsafe { GetACP() };
    if page == 65001 {
        // SAFETY: LOCALE_RETURN_NUMBER requests one DWORD, counted as two WCHARs.
        if unsafe {
            GetLocaleInfoEx(
                LOCALE_NAME_SYSTEM_DEFAULT,
                LOCALE_IDEFAULTANSICODEPAGE | LOCALE_RETURN_NUMBER,
                (&mut page as *mut u32).cast(),
                2,
            )
        } == 0
        {
            return None;
        }
    }
    u16::try_from(page)
        .ok()
        .filter(|&page| !matches!(page, 0 | 65001))
}
