include!("elevated_save_standalone.rs");

#[cfg(test)] mod path_compat {
    use super::document::{self,Encoding,SaveTarget};
    use std::{fs,io,path::PathBuf,os::windows::{ffi::OsStrExt,fs::OpenOptionsExt}};
    use windows_sys::Win32::Storage::FileSystem::*;
    fn root()->PathBuf{PathBuf::from(std::env::var_os("NOTEX_COMPAT_ROOT").expect("private fixture root"))}
    fn wide(path:&std::path::Path)->Vec<u16>{path.as_os_str().encode_wide().chain(Some(0)).collect()}
    #[test] fn unicode_long_relative_and_junction_paths_roundtrip()->io::Result<()> {
        let root=root();let mut long=root.join("long");
        for _ in 0..7 {long=long.join("한글_emoji_🦀_spaces & % #");}
        fs::create_dir_all(&long)?;
        for path in [root.join("특수 & % # 🦀.txt"),long.join("file.txt"),root.join("junction/doc.txt")] {
            document::save(&path,"한글\0🙂\r\nx\ny\rz",Encoding::Utf16Be)?;
            let approval=SaveTarget::capture(&path)?;
            document::save_approved(&path,"changed\0한글",Encoding::Utf8Bom,Some(&approval))?;
            assert_eq!(document::load(&path)?,("changed\0한글".into(),Encoding::Utf8Bom));
        }
        assert_eq!(fs::read(root.join("target/doc.txt"))?,document::encoded_bytes("changed\0한글",Encoding::Utf8Bom)?);
        Ok(())
    }
    #[test] fn attributes_and_failed_saves_preserve_bytes_and_cleanup()->io::Result<()> {
        for flags in [FILE_ATTRIBUTE_HIDDEN,FILE_ATTRIBUTE_SYSTEM,FILE_ATTRIBUTE_HIDDEN|FILE_ATTRIBUTE_SYSTEM,FILE_ATTRIBUTE_READONLY] {
            let path=root().join(format!("attrs-{flags}.txt"));fs::write(&path,b"before")?;
            assert_ne!(unsafe{SetFileAttributesW(wide(&path).as_ptr(),flags)},0);
            let result=document::save(&path,"after",Encoding::Utf8);
            let attrs=unsafe{GetFileAttributesW(wide(&path).as_ptr())};
            assert_ne!(unsafe{SetFileAttributesW(wide(&path).as_ptr(),FILE_ATTRIBUTE_NORMAL)},0);
            if flags==FILE_ATTRIBUTE_READONLY {assert!(result.is_err());assert_eq!(fs::read(&path)?,b"before");}
            else {result?;assert_eq!(fs::read(&path)?,b"after");assert_eq!(attrs&(FILE_ATTRIBUTE_HIDDEN|FILE_ATTRIBUTE_SYSTEM),flags);}
        }
        let path=root().join("locked.txt");fs::write(&path,b"before")?;
        let guard=fs::OpenOptions::new().read(true).share_mode(0).open(&path)?;
        assert!(document::save(&path,"after",Encoding::Utf8).is_err());drop(guard);
        assert_eq!(fs::read(&path)?,b"before");
        assert!(document::save(&path,"한글",Encoding::CodePage(1252)).is_err());
        assert_eq!(fs::read(&path)?,b"before");
        assert!(fs::read_dir(root())?.all(|e|!e.unwrap().file_name().to_string_lossy().starts_with(".notex-")));
        Ok(())
    }
    #[test] fn alternate_stream_save_is_rejected_without_modifying_either_stream()->io::Result<()> {
        let path=root().join("stream.txt");fs::write(&path,b"default")?;
        let stream=root().join("stream.txt:metadata");fs::write(&stream,b"named")?;
        assert!(document::save(&stream,"replacement",Encoding::Utf8).is_err());
        assert_eq!(fs::read(path)?,b"default");assert_eq!(fs::read(stream)?,b"named");Ok(())
    }
    #[test] fn access_denied_directory_keeps_existing_document()->io::Result<()> {
        let path=root().join("denied/existing.txt");
        let error=document::save(&path,"must not publish",Encoding::Utf8).unwrap_err();
        assert_eq!(error.kind(),io::ErrorKind::PermissionDenied);
        assert_eq!(fs::read(path)?,b"protected bytes");Ok(())
    }
    #[test] fn rename_vacant_case_only_replaced_and_racing_targets()->io::Result<()> {
        use super::file_rename::Source;
        let source=root().join("rename 원본.txt");let destination=root().join("rename 결과.txt");
        fs::write(&source,b"source bytes")?;
        let plan=Source::capture(&source)?.plan(&destination)?;assert!(!plan.requires_confirmation());plan.execute()?;
        assert!(!source.exists());assert_eq!(fs::read(&destination)?,b"source bytes");
        let case=root().join("RENAME 결과.TXT");Source::capture(&destination)?.plan(&case)?.execute()?;
        fs::write(&source,b"different source")?;
        let plan=Source::capture(&source)?.plan(&case)?;assert!(plan.requires_confirmation());
        fs::write(&case,b"external change")?;assert!(plan.execute().is_err());
        assert_eq!(fs::read(&source)?,b"different source");assert_eq!(fs::read(&case)?,b"external change");
        Source::capture(&source)?.plan(&case)?.execute()?;
        assert!(!source.exists());assert_eq!(fs::read(&case)?,b"different source");Ok(())
    }
}
