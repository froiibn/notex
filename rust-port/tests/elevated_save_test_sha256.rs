use std::{
    io::{self, Read, Write},
    ptr::null_mut,
};
use windows_sys::Win32::Security::Cryptography::*;
fn checked(status: i32) -> io::Result<()> {
    if status < 0 {
        Err(io::Error::other(format!("CNG error {status}")))
    } else {
        Ok(())
    }
}
pub struct Hasher {
    provider: BCRYPT_ALG_HANDLE,
    hash: BCRYPT_HASH_HANDLE,
}
impl Hasher {
    pub fn new() -> io::Result<Self> {
        let mut result = Self {
            provider: null_mut(),
            hash: null_mut(),
        };
        checked(unsafe {
            BCryptOpenAlgorithmProvider(
                &mut result.provider,
                BCRYPT_SHA256_ALGORITHM,
                std::ptr::null(),
                0,
            )
        })?;
        checked(unsafe {
            BCryptCreateHash(
                result.provider,
                &mut result.hash,
                null_mut(),
                0,
                std::ptr::null(),
                0,
                0,
            )
        })?;
        Ok(result)
    }
    pub fn finish(self) -> io::Result<String> {
        let mut output = [0u8; 32];
        checked(unsafe {
            BCryptFinishHash(self.hash, output.as_mut_ptr(), output.len() as u32, 0)
        })?;
        Ok(output.iter().map(|byte| format!("{byte:02X}")).collect())
    }
}
impl Write for Hasher {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = bytes.len().min(u32::MAX as usize);
        checked(unsafe { BCryptHashData(self.hash, bytes.as_ptr(), count as u32, 0) })?;
        Ok(count)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Drop for Hasher {
    fn drop(&mut self) {
        unsafe {
            if !self.hash.is_null() {
                BCryptDestroyHash(self.hash);
            }
            if !self.provider.is_null() {
                BCryptCloseAlgorithmProvider(self.provider, 0);
            }
        }
    }
}
pub fn digest(mut reader: impl Read) -> io::Result<String> {
    let mut hash = Hasher::new()?;
    io::copy(&mut reader, &mut hash)?;
    hash.finish()
}
