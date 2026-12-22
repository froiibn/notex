// Standalone Windows64 test crate: actual save/identity/encoding implementations.
// Only the unrelated session module is narrowed to its unchanged FileStamp API.
#[allow(dead_code, reason = "Standalone fixture reuses production modules without unrelated host entry points")]
#[path = "../src/document.rs"] mod document;
#[allow(dead_code, reason = "Standalone fixture reuses production modules without unrelated host entry points")]
#[path = "../src/file_rename.rs"] mod file_rename;
#[allow(dead_code, reason = "Standalone fixture reuses production modules without unrelated host entry points")]
#[path = "../src/elevated_save.rs"] mod elevated_save;
// Save/identity tests use native confirmation plumbing; shared component
// rendering is exercised by the application's own Windows control tests.
mod confirmation {
    pub unsafe fn message_box(owner:windows_sys::Win32::Foundation::HWND,text:*const u16,title:*const u16,flags:u32)->i32 {
        unsafe{windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(owner,text,title,flags)}
    }
}
// The interface language is the application's; these tests read the English texts.
mod ui_text {
    pub fn tr_w(text:*const u16)->*const u16 { text }
    pub fn file_filter(pairs:&str)->Vec<u16> { pairs.encode_utf16().chain([0]).collect() }
}
mod session {
    use std::{fs, io, path::Path, os::windows::fs::MetadataExt};
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct FileStamp { last_write: u64, length: u64 }
    impl FileStamp {
        pub fn from_metadata(metadata: &fs::Metadata) -> Self { Self { last_write: metadata.last_write_time(), length: metadata.len() } }
        pub fn last_write(self) -> u64 { self.last_write }
        pub fn length(self) -> u64 { self.length }
        pub fn read(path: &Path) -> io::Result<Option<Self>> { match fs::metadata(path) { Ok(meta) => Ok(Some(Self::from_metadata(&meta))), Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None), Err(error) => Err(error) } }
    }
}
