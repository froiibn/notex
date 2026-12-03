use std::{
    cell::{Cell, RefCell},
    fs::{self, File},
    io,
    path::PathBuf,
};
thread_local! {
    static CALLS:Cell<usize>=const {Cell::new(0)};
    static MUTATE:RefCell<Option<PathBuf>>=const {RefCell::new(None)};
}

// The runner changes only the final receipt metadata read in a target-only
// copy of document.rs. All staging, validation and publication stay genuine.
pub(crate) fn read(file: &File) -> io::Result<crate::file_rename::FileState> {
    CALLS.with(|calls| calls.set(calls.get() + 1));
    if let Some(path) = MUTATE.with(|path| path.borrow().clone()) {
        fs::write(path, b"foreign content mutated after publication")?;
        return crate::file_rename::FileState::read(file);
    }
    Err(io::Error::other(
        "injected post-publication metadata read failure",
    ))
}

#[test]
fn post_publication_metadata_failure_still_returns_a_frozen_receipt() -> io::Result<()> {
    let root: PathBuf = std::env::temp_dir().join(format!(
        "notex-receipt-postcommit-fault-{}",
        std::process::id()
    ));
    fs::create_dir(&root)?;
    let result: io::Result<()> = (|| {
        let path = root.join("settings.json");
        for original in [None, Some(b"previous".as_slice())] {
            if path.exists() {
                fs::remove_file(&path)?;
            }
            if let Some(original) = original {
                fs::write(&path, original)?;
            }
            let approval = crate::document::SaveTarget::capture(&path)?;
            let before = CALLS.with(Cell::get);
            let receipt =
                crate::document::save_bytes_with_receipt(&path, b"published", Some(&approval))?;
            assert_eq!(CALLS.with(Cell::get), before + 1);
            assert_eq!(fs::read(&path)?, b"published");
            assert!(!receipt.is_vacant());
            assert!(receipt.matches_path(&path)?);
            let snapshot = receipt.snapshot()?;
            assert!(!crate::document::SaveTarget::from_snapshot(&snapshot)?.is_vacant());
            // A pre-publication change-time snapshot may reject rollback;
            // its conservative failure must preserve the published object.
            let _verified_or_conservative_error = receipt.lock(&path);
            assert_eq!(fs::read(&path)?, b"published");
            assert_eq!(
                fs::read_dir(&root)?.count(),
                1,
                "staging directory leaked after successful publication"
            );
        }
        Ok(())
    })();
    let cleanup = fs::remove_dir_all(&root);
    result?;
    cleanup
}

#[test]
fn post_publication_foreign_mutation_is_not_adopted_as_owned_content() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!(
        "notex-receipt-postcommit-mutation-{}",
        std::process::id()
    ));
    fs::create_dir(&root)?;
    let result: io::Result<()> = (|| {
        let path = root.join("settings.json");
        for original in [None, Some(b"previous".as_slice())] {
            if path.exists() {
                fs::remove_file(&path)?;
            }
            if let Some(original) = original {
                fs::write(&path, original)?;
            }
            let approval = crate::document::SaveTarget::capture(&path)?;
            MUTATE.with(|slot| *slot.borrow_mut() = Some(path.clone()));
            let saved =
                crate::document::save_bytes_with_receipt(&path, b"published", Some(&approval));
            MUTATE.with(|slot| *slot.borrow_mut() = None);
            let receipt = saved?;
            assert_eq!(
                fs::read(&path)?,
                b"foreign content mutated after publication"
            );
            assert!(
                !receipt.matches_open(&File::open(&path)?)?,
                "Foreign writes must not be captured as owned rollback state."
            );
            assert!(crate::document::save_bytes(&path, b"rollback", Some(&receipt)).is_err());
            assert_eq!(
                fs::read(&path)?,
                b"foreign content mutated after publication"
            );
            assert_eq!(fs::read_dir(&root)?.count(), 1);
        }
        Ok(())
    })();
    let cleanup = fs::remove_dir_all(&root);
    result?;
    cleanup
}
