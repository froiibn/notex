//! Folder-as-Workspace link policy. Resolve one reparse point at a time so a
//! remote target is rejected before it is visited, and bound link chains.
use std::os::windows::ffi::OsStrExt;
use std::{
    fs::{self, Metadata},
    io,
    os::windows::fs::MetadataExt,
    path::{Component, Path, PathBuf},
};
use windows_sys::Win32::{
    Globalization::{CSTR_EQUAL, CompareStringOrdinal},
    Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT,
};

const MAX_LINKS: usize = 32;
pub(super) const MAX_DEPTH: usize = 64;

pub(super) fn directories(
    root: &Path,
    path: &Path,
    include_node: bool,
    allow_links: bool,
) -> io::Result<Vec<PathBuf>> {
    let relative = path.strip_prefix(root).map_err(|_| invalid())?;
    let parts = if include_node {
        Some(relative)
    } else {
        relative.parent()
    };
    let mut current = root.to_owned();
    let mut paths = vec![current.clone()];
    if let Some(parts) = parts {
        for part in parts {
            if paths.len() >= MAX_DEPTH {
                return Err(invalid());
            }
            current.push(part);
            paths.push(current.clone());
        }
    }
    let mut resolved: Vec<PathBuf> = Vec::with_capacity(paths.len());
    for path in paths {
        let (canonical, metadata) = metadata(&path, allow_links)?;
        if !metadata.is_dir()
            || resolved
                .iter()
                .any(|ancestor| same_path(ancestor, &canonical))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Workspace directory is cyclic or unavailable",
            ));
        }
        resolved.push(canonical);
    }
    Ok(resolved)
}
fn same_path(left: &Path, right: &Path) -> bool {
    let left: Vec<_> = left.as_os_str().encode_wide().collect();
    let right: Vec<_> = right.as_os_str().encode_wide().collect();
    unsafe {
        CompareStringOrdinal(
            left.as_ptr(),
            left.len() as i32,
            right.as_ptr(),
            right.len() as i32,
            1,
        ) == CSTR_EQUAL
    }
}

pub(super) fn metadata(path: &Path, allow_links: bool) -> io::Result<(PathBuf, Metadata)> {
    let mut path = crate::session_xml::local_absolute(path, None)?;
    if !allow_links {
        return crate::session_xml::local_metadata(&path)?
            .map(|metadata| (path, metadata))
            .ok_or_else(missing);
    }
    for _ in 0..=MAX_LINKS {
        let mut components = path.components();
        let prefix = components.next().ok_or_else(invalid)?;
        let root = components.next().ok_or_else(invalid)?;
        let mut current = PathBuf::from(prefix.as_os_str());
        current.push(root.as_os_str());
        // Check the drive type before examining children, including redirected drives.
        crate::session_xml::local_metadata(&current)?.ok_or_else(missing)?;
        let parts: Vec<_> = components.collect();
        let mut redirected = None;
        for (index, part) in parts.iter().enumerate() {
            current.push(part.as_os_str());
            let info = fs::symlink_metadata(&current)?;
            if info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                let target = fs::read_link(&current)?;
                let parent = current.parent().ok_or_else(invalid)?;
                let mut next = normalize_target(parent, &target)?;
                for remaining in &parts[index + 1..] {
                    next.push(remaining.as_os_str());
                }
                redirected = Some(next);
                break;
            }
        }
        if let Some(next) = redirected {
            path = next;
            continue;
        }
        // Canonical spelling also resolves short-name aliases for cycle checks.
        let resolved = crate::session_xml::local_absolute(&fs::canonicalize(&path)?, None)?;
        let metadata = crate::session_xml::local_metadata(&resolved)?.ok_or_else(missing)?;
        return Ok((resolved, metadata));
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        "Workspace link chain is cyclic or too long",
    ))
}

fn normalize_target(parent: &Path, target: &Path) -> io::Result<PathBuf> {
    let joined = parent.join(target);
    let mut normalized = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::ParentDir => {
                if !matches!(
                    normalized.components().next_back(),
                    Some(Component::Normal(_))
                ) {
                    return Err(invalid());
                }
                normalized.pop();
            }
            Component::CurDir => {}
            other => normalized.push(other.as_os_str()),
        }
    }
    crate::session_xml::local_absolute(&normalized, None)
}
fn missing() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "Workspace path no longer exists")
}
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "Workspace link target is not a local absolute path",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relative_targets_normalize_without_escaping_drive_or_using_network() {
        assert_eq!(
            normalize_target(Path::new("E:/root/child"), Path::new("../target")).unwrap(),
            PathBuf::from("E:/root/target")
        );
        assert!(normalize_target(Path::new("E:/"), Path::new("../target")).is_err());
        assert!(
            normalize_target(Path::new("E:/root"), Path::new(r"\\server\share\target")).is_err()
        );
    }
    #[test]
    fn junctions_require_opt_in_and_ancestor_cycles_are_rejected() -> io::Result<()> {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        let root = std::env::temp_dir().join(format!(
            "notex-workspace-links-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root)?;
        fs::create_dir(root.join("child"))?;
        fs::write(root.join("child/file.txt"), b"linked bytes")?;
        let junction = |link: &Path, target: &Path| -> io::Result<()> {
            let output = Command::new("cmd")
                .creation_flags(0x08000000) // CREATE_NO_WINDOW; filesystem-only fixture.
                .args(["/D", "/C", "mklink", "/J"])
                .arg(link.components().collect::<PathBuf>())
                .arg(target.components().collect::<PathBuf>())
                .output()?;
            if !output.status.success() {
                return Err(io::Error::other(format!(
                    "Could not create isolated workspace junction fixture: {}",
                    String::from_utf8_lossy(&output.stderr)
                )));
            }
            Ok(())
        };
        let alias = root.join("alias");
        let back = root.join("child/back");
        let result = (|| -> io::Result<()> {
            junction(&alias, &root.join("child"))?;
            junction(&back, &root)?;
            assert!(metadata(&alias, false).is_err());
            assert!(metadata(&alias.join("file.txt"), false).is_err());
            let (target, info) = metadata(&alias.join("file.txt"), true)?;
            assert!(info.is_file());
            assert_eq!(fs::read(target)?, b"linked bytes");
            assert!(directories(&root, &alias, true, true).is_ok());
            assert!(directories(&root, &back, true, true).is_err());
            assert!(metadata(&back.join("child/back").join("child/back"), true).is_ok());
            // Resolving finite paths through an alias is safe; expanding back
            // into a resolved ancestor is what must be rejected.
            let too_deep = (0..MAX_DEPTH).fold(root.clone(), |path, _| path.join("child"));
            assert!(directories(&root, &too_deep, true, true).is_err());
            Ok(())
        })();
        // Remove each junction itself before recursively cleaning this fixture.
        if fs::symlink_metadata(&back).is_ok() {
            fs::remove_dir(&back)?;
        }
        if fs::symlink_metadata(&alias).is_ok() {
            fs::remove_dir(&alias)?;
        }
        fs::remove_dir_all(&root)?;
        result
    }
}
