//! File identity receipts for multi-file Preferences rollback.
use std::{fs::OpenOptions,io,os::windows::fs::OpenOptionsExt,path::Path};
use crate::document::SaveTarget;
use windows_sys::Win32::{Foundation::GENERIC_READ,Storage::FileSystem::{DELETE,FILE_SHARE_READ,FILE_FLAG_OPEN_REPARSE_POINT}};
pub fn delete(path:&Path,approval:&SaveTarget)->io::Result<()>{
    let file=OpenOptions::new().access_mode(GENERIC_READ|DELETE).share_mode(FILE_SHARE_READ).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)?;
    if !approval.matches_open(&file)?{return Err(io::Error::other("A created preference file was replaced. Its replacement was preserved."));}
    crate::file_rename::delete_by_handle(&file)
}
pub fn create(path:&Path,bytes:&[u8])->io::Result<SaveTarget>{
    let vacant=SaveTarget::capture(path)?;if !vacant.is_vacant(){return Err(io::Error::new(io::ErrorKind::AlreadyExists,"The new preference file already exists."));}
    crate::document::save_bytes_with_receipt(path,bytes,Some(&vacant))
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn rollback_receipt_does_not_delete_same_bytes_foreign_replacement(){
        let root=std::env::temp_dir().join(format!("notex-pref-identity-{}",std::process::id()));let _=std::fs::remove_dir_all(&root);std::fs::create_dir_all(&root).unwrap();let path=root.join("new.json");let receipt=create(&path,b"original").unwrap();std::fs::rename(&path,root.join("owned.json")).unwrap();std::fs::write(&path,b"original").unwrap();assert!(delete(&path,&receipt).is_err());assert_eq!(std::fs::read(&path).unwrap(),b"original");std::fs::remove_file(&path).unwrap();let receipt=create(&path,b"owned").unwrap();delete(&path,&receipt).unwrap();assert!(!path.exists());std::fs::remove_dir_all(root).unwrap();
    }
}
