//! Production setup verifies its Authenticode envelope before reading payloads.
use std::{
    ffi::c_void,
    fs::OpenOptions,
    io,
    mem::size_of,
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    ptr::{null, null_mut},
};
#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}
#[repr(C)]
struct FileInfo {
    size: u32,
    path: *const u16,
    file: *mut c_void,
    subject: *const Guid,
}
#[repr(C)]
struct TrustData {
    size: u32,
    policy: *mut c_void,
    sip: *mut c_void,
    ui: u32,
    revocation: u32,
    choice: u32,
    info: *mut FileInfo,
    action: u32,
    state: *mut c_void,
    url: *const u16,
    flags: u32,
    context: u32,
    signature_settings: *mut c_void,
}
#[link(name = "wintrust")]
unsafe extern "system" {
    fn WinVerifyTrust(window: *mut c_void, action: *const Guid, data: *mut TrustData) -> i32;
}
pub fn verify_current_executable() -> io::Result<()> {
    let path = std::env::current_exe()?;
    verify_file(&path)
}

fn verify_file(path: &std::path::Path) -> io::Result<()> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let file = OpenOptions::new().read(true).share_mode(1).open(&path)?;
    let mut info = FileInfo {
        size: size_of::<FileInfo>() as u32,
        path: wide.as_ptr(),
        file: file.as_raw_handle(),
        subject: null(),
    };
    let action = Guid {
        data1: 0x00aac56b,
        data2: 0xcd44,
        data3: 0x11d0,
        data4: [0x8c, 0xc2, 0, 0xc0, 0x4f, 0xc2, 0x95, 0xee],
    };
    let mut trust = TrustData {
        size: size_of::<TrustData>() as u32,
        policy: null_mut(),
        sip: null_mut(),
        ui: 2,
        revocation: 1,
        choice: 1,
        info: &mut info,
        action: 1,
        state: null_mut(),
        url: null(),
        flags: 0x80 | 0x2000,
        context: 1,
        signature_settings: null_mut(),
    };
    let status = unsafe { WinVerifyTrust(null_mut(), &action, &mut trust) };
    trust.action = 2;
    unsafe { WinVerifyTrust(null_mut(), &action, &mut trust) };
    if status != 0 {
        return Err(io::Error::other(format!(
            "The production setup Authenticode signature is not trusted (0x{:08X}).",
            status as u32
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn validates_real_signed_pe_and_rejects_modified_pe() {
        let signed = std::env::var_os("NOTEX_TEST_SIGNED_PE").expect("signed PE fixture");
        let modified = std::env::var_os("NOTEX_TEST_TAMPERED_PE").expect("modified PE fixture");
        super::verify_file(std::path::Path::new(&signed)).expect("trusted signed PE");
        assert!(super::verify_file(std::path::Path::new(&modified)).is_err());
    }
}
