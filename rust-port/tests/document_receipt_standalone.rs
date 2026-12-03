// Reuse the actual Windows save/identity modules and their narrow session shim.
include!("elevated_save_standalone.rs");

#[cfg(test)]
mod receipt_tests {
    use crate::document::{self, SaveTarget};
    use std::{
        fs::{self, File, OpenOptions},
        io,
        os::windows::fs::OpenOptionsExt,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> io::Result<Self> {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let root = std::env::temp_dir().join(format!(
                "notex-document-receipt-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&root)?;
            Ok(Self(root))
        }
        fn no_staging(&self) -> io::Result<()> {
            assert!(fs::read_dir(&self.0)?.all(|entry| {
                !entry
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".notex-")
            }));
            Ok(())
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn receipt_identifies_published_bytes_and_remains_strict_after_roundtrip() -> io::Result<()> {
        let fixture = Fixture::new()?;
        let path = fixture.0.join("설정.json");
        for initial in [None, Some(b"old".as_slice())] {
            if path.exists() {
                fs::remove_file(&path)?;
            }
            if let Some(initial) = initial {
                fs::write(&path, initial)?;
            }
            let approved = SaveTarget::capture(&path)?;
            let receipt =
                document::save_bytes_with_receipt(&path, b"published\0exact\r\n", Some(&approved))
                    .map_err(|error| {
                        io::Error::other(format!(
                            "save with existing_target={}: {error}",
                            initial.is_some()
                        ))
                    })?;
            assert_eq!(fs::read(&path)?, b"published\0exact\r\n");
            assert!(!receipt.is_vacant());
            assert!(receipt.matches_open(&File::open(&path)?)?);
            let restored = SaveTarget::from_snapshot(&receipt.snapshot()?)?;
            let lock = restored
                .lock(&path)?
                .expect("receipt must identify its live file");
            assert!(restored.matches_open(&lock)?);
            assert!(
                OpenOptions::new().write(true).open(&path).is_err(),
                "receipt lock must deny ordinary writes"
            );
            drop(lock);
            fixture.no_staging()?;
        }
        Ok(())
    }

    #[test]
    fn receipt_rejects_equal_byte_foreign_replacement_without_adopting_it() -> io::Result<()> {
        let fixture = Fixture::new()?;
        let path = fixture.0.join("public.json");
        let moved = fixture.0.join("owned.json");
        let receipt = document::save_bytes_with_receipt(&path, b"same", None)?;
        let published_identity = crate::file_rename::Identity::read(&File::open(&path)?)?;
        fs::rename(&path, &moved)?;
        fs::write(&path, b"same")?;
        assert!(published_identity == crate::file_rename::Identity::read(&File::open(&moved)?)?);
        assert!(!receipt.matches_open(&File::open(&path)?)?);
        assert!(receipt.lock(&path).is_err());
        assert!(document::save_bytes_with_receipt(&path, b"rollback", Some(&receipt)).is_err());
        assert_eq!(fs::read(&path)?, b"same");
        assert_eq!(fs::read(&moved)?, b"same");
        fixture.no_staging()
    }

    #[test]
    fn stale_and_racing_approvals_preserve_external_changes() -> io::Result<()> {
        let fixture = Fixture::new()?;
        let path = fixture.0.join("public.json");
        fs::write(&path, b"before")?;
        let approved = SaveTarget::capture(&path)?;
        fs::write(&path, b"externally changed")?;
        assert!(document::save_bytes_with_receipt(&path, b"save", Some(&approved)).is_err());
        assert_eq!(fs::read(&path)?, b"externally changed");
        fs::remove_file(&path)?;
        let vacant = SaveTarget::capture(&path)?;
        fs::write(&path, b"racing creation")?;
        assert!(document::save_bytes_with_receipt(&path, b"save", Some(&vacant)).is_err());
        assert_eq!(fs::read(&path)?, b"racing creation");
        fixture.no_staging()
    }

    #[test]
    fn active_writer_prevents_approved_replacement_and_releases_staging() -> io::Result<()> {
        let fixture = Fixture::new()?;
        let path = fixture.0.join("public.json");
        fs::write(&path, b"before")?;
        let approved = SaveTarget::capture(&path)?;
        let writer = OpenOptions::new()
            .write(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .open(&path)?;
        let error = document::save_bytes_with_receipt(&path, b"save", Some(&approved))
            .err()
            .expect("active writer must prevent exclusive verification");
        assert_eq!(error.raw_os_error(), Some(32));
        assert_eq!(fs::read(&path)?, b"before");
        drop(writer);
        fixture.no_staging()
    }

    #[test]
    fn metadata_only_staging_handle_survives_replace_file_without_share_conflict() -> io::Result<()>
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{FILE_READ_ATTRIBUTES, ReplaceFileW};
        let fixture = Fixture::new()?;
        let path = fixture.0.join("public.json");
        let staged = fixture.0.join("stage.json");
        fs::write(&path, b"old")?;
        fs::write(&staged, b"new")?;
        let handle = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .open(&staged)?;
        let before = crate::file_rename::Identity::read(&handle)?;
        crate::file_rename::FileState::read(&handle)?;
        let wide = |path: &std::path::Path| {
            path.as_os_str()
                .encode_wide()
                .chain([0])
                .collect::<Vec<_>>()
        };
        assert_ne!(
            unsafe {
                ReplaceFileW(
                    wide(&path).as_ptr(),
                    wide(&staged).as_ptr(),
                    std::ptr::null(),
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            },
            0,
            "{}",
            io::Error::last_os_error()
        );
        assert!(before == crate::file_rename::Identity::read(&handle)?);
        crate::file_rename::FileState::read(&handle)?;
        assert!(before == crate::file_rename::Identity::read(&File::open(&path)?)?);
        assert_eq!(fs::read(&path)?, b"new");
        Ok(())
    }

    #[test]
    fn metadata_only_handle_share_flags_do_not_exclude_data_writers() -> io::Result<()> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{FILE_READ_ATTRIBUTES, ReplaceFileW};
        let fixture = Fixture::new()?;
        let path = fixture.0.join("public.json");
        let staged = fixture.0.join("stage.json");
        fs::write(&path, b"old")?;
        fs::write(&staged, b"new")?;
        let handle = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
            .open(&staged)?;
        let wide = |path: &std::path::Path| {
            path.as_os_str()
                .encode_wide()
                .chain([0])
                .collect::<Vec<_>>()
        };
        assert_ne!(
            unsafe {
                ReplaceFileW(
                    wide(&path).as_ptr(),
                    wide(&staged).as_ptr(),
                    std::ptr::null(),
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            },
            0,
            "{}",
            io::Error::last_os_error()
        );
        crate::file_rename::FileState::read(&handle)?;
        assert_eq!(fs::read(&path)?, b"new");
        assert!(
            OpenOptions::new().write(true).open(&path).is_ok(),
            "Metadata-only handles do not enforce data sharing exclusions."
        );
        Ok(())
    }
}
