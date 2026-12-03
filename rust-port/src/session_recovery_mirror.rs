use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_READ,
};

use super::{
    LegacySession, denied_path, existing_directory, final_local_name, local_absolute,
    local_metadata, parse, read_bounded, valid_raw_name, write_export,
};
use crate::document::{self, SaveTarget};
use crate::file_rename::{FileState, delete_by_handle};
use crate::session::{MAX_BYTES, Snapshot};

const MARKER: &str = "notex-recovery.marker";
const OWNER: &[u8] = b"notex legacy recovery 1\n";

/// Recover only our marked local mirror. Never adopt an unrelated XML file or
/// follow a replaced manifest while handling corruption in the JSON session.
pub(crate) fn read(profile: &Path) -> io::Result<Option<Snapshot>> {
    let Some(directory)=existing_directory(&profile.join("legacy-recovery"))? else {return Ok(None)};
    if read_bounded(&directory.join(MARKER),OWNER.len() as u64)?!=OWNER {return Err(denied_path());}
    let mut failure=None;
    for name in ["session.xml","session.xml.inCaseOfCorruption.bak"] {
        let path=directory.join(name);
        let result=(|| {
            let (approval,manifest)=read_manifest(&path)?;
            if manifest.is_none(){return Ok(None);}
            let _guard=approval.lock(&path)?;
            super::read_startup(&path).map(Some)
        })();
        match result {
            Ok(Some(snapshot))=>return Ok(Some(snapshot)),
            Ok(None)=>{},
            Err(error) if error.kind()==io::ErrorKind::InvalidData=>{failure=Some(error);},
            Err(error)=>return Err(error),
        }
    }
    failure.map_or(Ok(None),Err)
}

pub(crate) fn write(profile: &Path, snapshot: &Snapshot) -> io::Result<()> {
    let dirty = snapshot
        .tabs
        .iter()
        .any(|entry| entry.recovery.is_some() || entry.raw_recovery.is_some());
    let profile = local_absolute(&std::path::absolute(profile)?, None)?;
    let profile = existing_directory(&profile)?.ok_or_else(denied_path)?;
    let directory = profile.join("legacy-recovery");
    if local_metadata(&directory)?.is_none() {
        if !dirty {
            return Ok(());
        }
        fs::create_dir(&directory)?;
        let mut marker = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(directory.join(MARKER))?;
        marker.write_all(OWNER)?;
        marker.sync_all()?;
    }
    let directory = existing_directory(&directory)?.ok_or_else(denied_path)?;
    if read_bounded(&directory.join(MARKER), OWNER.len() as u64)? != OWNER {
        return Err(denied_path());
    }

    let current = directory.join("session.xml");
    let previous = directory.join("session.xml.inCaseOfCorruption.bak");
    let (current_approval, current_manifest) = read_manifest(&current)?;
    let (previous_approval, previous_manifest) = read_manifest(&previous)?;
    let backup_root = directory.join("backup");
    let backup_root = existing_directory(&backup_root)?;
    let mut obsolete = Vec::new();
    if let Some(root) = &backup_root {
        let current_files = references(current_manifest.as_ref(), root);
        let previous_files = references(previous_manifest.as_ref(), root);
        if !dirty {
            obsolete.extend(current_files.union(&previous_files).cloned());
        } else if current_manifest.is_some() {
            obsolete.extend(previous_files.difference(&current_files).cloned());
        }
    }
    let obsolete: Vec<_> = obsolete
        .into_iter()
        .filter_map(|path| {
            backup_state(&path, FILE_READ_ATTRIBUTES)
                .ok()
                .map(|(_, state)| (path, state))
        })
        .collect();

    write_export(&current, snapshot, Some(&current_approval), true)?;
    if dirty {
        if let Some(manifest) = current_manifest {
            document::save_bytes(&previous, &manifest.bytes, Some(&previous_approval))?;
        }
    } else if current_manifest.is_some() || previous_manifest.is_some() {
        // A clean checkpoint must not leave a discarded edit as the fallback.
        let clean = read_bounded(&current, MAX_BYTES)?;
        document::save_bytes(&previous, &clean, Some(&previous_approval))?;
    }

    for (path, expected) in obsolete {
        if let Ok((file, state)) = backup_state(&path, DELETE | FILE_READ_ATTRIBUTES)
            && state == expected
        {
            let _ = delete_by_handle(&file);
        }
    }
    Ok(())
}

struct Manifest {
    bytes: Vec<u8>,
    source: LegacySession,
}

fn read_manifest(path: &Path) -> io::Result<(SaveTarget, Option<Manifest>)> {
    let metadata = local_metadata(path)?;
    let approval = SaveTarget::capture(path)?;
    if metadata.is_none() && approval.is_vacant() {
        return Ok((approval, None));
    }
    let bytes = read_bounded(path, MAX_BYTES)?;
    let xml = std::str::from_utf8(&bytes).map_err(super::invalid_xml)?;
    let source = parse(xml)?;
    if !source.managed_recovery {
        return Err(denied_path());
    }
    drop(approval.lock(path)?);
    Ok((approval, Some(Manifest { bytes, source })))
}

fn references(manifest: Option<&Manifest>, root: &Path) -> HashSet<PathBuf> {
    let mut paths = HashSet::new();
    if let Some(manifest) = manifest {
        for file in manifest.source.files.iter().flatten() {
            if let Some(raw) = &file.raw {
                paths.insert(root.join(&raw.name));
            } else if let Some(backup) = &file.backup
                && let Ok(path) = local_absolute(Path::new(backup), None)
                && path.parent() == Some(root)
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| {
                        name.strip_suffix(".bak")
                            .is_some_and(|stem| valid_raw_name(&format!("{stem}.raw")))
                    })
            {
                paths.insert(path);
            }
        }
    }
    paths
}

fn backup_state(path: &Path, access: u32) -> io::Result<(fs::File, FileState)> {
    if local_metadata(path)?.is_none() {
        return Err(denied_path());
    }
    let file = OpenOptions::new()
        .access_mode(access)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    if final_local_name(&file)? != path {
        return Err(denied_path());
    }
    let state = FileState::read(&file)?;
    Ok((file, state))
}
