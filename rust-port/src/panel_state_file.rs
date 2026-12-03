//! Bounded, conflict-detecting sidecar writes using the document save transaction.
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
};
pub(crate) struct StateFile {
    path: Option<PathBuf>,
    expected: Option<Vec<u8>>,
    limit: usize,
    blocked: Option<String>,
}
impl StateFile {
    pub fn load(
        profile: Option<&Path>,
        name: &str,
        limit: usize,
    ) -> io::Result<(Self, Option<Vec<u8>>)> {
        let path = profile.map(|root| root.join(name));
        let expected = path
            .as_deref()
            .map(|path| read(path, limit))
            .transpose()?
            .flatten();
        Ok((
            Self {
                path,
                expected: expected.clone(),
                limit,
                blocked: None,
            },
            expected,
        ))
    }
    pub fn blocked(message: String) -> Self {
        Self {
            path: None,
            expected: None,
            limit: 0,
            blocked: Some(message),
        }
    }
    pub fn save(&mut self, bytes: &[u8]) -> io::Result<()> {
        if let Some(message) = &self.blocked {
            return Err(io::Error::new(io::ErrorKind::InvalidData, message.clone()));
        }
        if bytes.len() > self.limit {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Panel state exceeds its size limit",
            ));
        }
        let Some(path) = &self.path else {
            return Ok(());
        };
        fs::create_dir_all(path.parent().expect("panel sidecar has a parent"))?;
        let approval = crate::document::SaveTarget::capture(path)?;
        if read(path, self.limit)? != self.expected {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Panel state changed in another instance; reopen the application before changing it",
            ));
        }
        crate::document::save_bytes(path, bytes, Some(&approval))?;
        self.expected = Some(bytes.to_vec());
        Ok(())
    }
}
fn read(path: &Path, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let file = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Panel state must be an ordinary local file",
        ));
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Panel state exceeds its size limit",
        ));
    }
    Ok(Some(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    fn directory() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "notex-panel-state-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        path
    }
    #[test]
    fn another_instance_change_is_not_overwritten() -> io::Result<()> {
        let root = directory();
        let path = root.join("state.json");
        let (mut file, _) = StateFile::load(Some(&root), "state.json", 1024)?;
        file.save(b"first")?;
        fs::write(&path, b"external")?;
        let error = file.save(b"next").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&path)?, b"external");
        fs::remove_file(path)?;
        fs::remove_dir(root)?;
        Ok(())
    }
    #[test]
    fn a_file_created_after_missing_load_is_retained() -> io::Result<()> {
        let root = directory();
        let path = root.join("state.json");
        let (mut file, bytes) = StateFile::load(Some(&root), "state.json", 1024)?;
        assert!(bytes.is_none());
        fs::write(&path, b"new other instance")?;
        assert!(file.save(b"ours").is_err());
        assert_eq!(fs::read(&path)?, b"new other instance");
        fs::remove_file(path)?;
        fs::remove_dir(root)?;
        Ok(())
    }
    #[test]
    fn bounded_and_blocked_states_never_write() -> io::Result<()> {
        let root = directory();
        let path = root.join("state.json");
        fs::write(&path, b"oversized")?;
        assert!(StateFile::load(Some(&root), "state.json", 2).is_err());
        let (mut empty, _) = StateFile::load(None, "unused", 2)?;
        assert!(empty.save(b"too long").is_err());
        assert!(
            StateFile::blocked("invalid state retained".into())
                .save(b"x")
                .is_err()
        );
        assert_eq!(fs::read(&path)?, b"oversized");
        fs::remove_file(path)?;
        fs::remove_dir(root)?;
        Ok(())
    }
}
