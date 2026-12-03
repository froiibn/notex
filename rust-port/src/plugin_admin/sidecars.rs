use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::GENERIC_READ;
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_SHARE_READ, FILE_SHARE_WRITE, LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY,
    LockFileEx,
};
use windows_sys::Win32::System::IO::OVERLAPPED;

use super::package::{Tree, path_components};
use super::{
    Entry, FileIdentity, delete_file, file_identity, installed_directory, invalid,
    maintenance_lock, new_file, open_directory, open_for_delete, open_plain_path, optional_delete,
    rename_new_file, verify_identity, verify_parent,
};

pub(super) const PLAN: &str = ".notex-package-update.json";
const COMPLETED: &str = ".notex-package-update.complete";
const STATE: &str = ".notex-package-update.active";
const COMMIT: &str = ".notex-package-update.committed";
const LOCK: &str = ".notex-package-update.lock";
const MAX_MANIFEST: u64 = 1024 * 1024;
const MAX_CHANGES: usize = 2048;

#[derive(Deserialize, Serialize)]
pub(super) struct Approval {
    root: FileIdentity,
    files: Vec<Target>,
    directories: Vec<ApprovedDirectory>,
}

#[derive(Deserialize, Serialize)]
struct Target {
    path: String,
    old: Option<FileIdentity>,
    digest: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct ApprovedDirectory {
    path: String,
    old: Option<FileIdentity>,
}

#[derive(Deserialize, Serialize)]
struct State {
    files: Vec<FileIdentity>,
    directories: Vec<Option<FileIdentity>>,
}

#[derive(Deserialize, Serialize)]
struct Attempt {
    tag: String,
    identity: FileIdentity,
    digest: String,
}

struct Paths<'a> {
    root: &'a Path,
    journal: PathBuf,
    directory: &'a File,
}

pub(super) fn has_pending(path: &Path) -> bool {
    fs::symlink_metadata(path.with_file_name(PLAN)).is_ok()
}

pub(super) fn needs_maintenance(path: &Path) -> bool {
    has_pending(path) || fs::symlink_metadata(path.with_file_name(COMPLETED)).is_ok()
}

pub(super) fn lock(root: &Path, directory: &File) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(root.join(LOCK))?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(invalid("The plugin update lock is not an ordinary file"));
    }
    verify_parent(&file, directory)?;
    let mut offset = OVERLAPPED::default();
    if unsafe {
        LockFileEx(
            file.as_raw_handle(),
            LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
            0,
            1,
            0,
            &mut offset,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(file)
}

pub(super) fn capture(executable: &Path, installed: &Entry, tree: &Tree) -> io::Result<Approval> {
    let directory = installed_directory(executable, &installed.path)?;
    let _lock = maintenance_lock(&directory.handle)?;
    if needs_maintenance(&installed.path)
        || [
            super::REMOVAL_MARKER,
            super::UPDATE_MARKER,
            super::UPDATE_BACKUP,
        ]
        .into_iter()
        .any(|name| fs::symlink_metadata(installed.path.with_file_name(name)).is_ok())
    {
        return Err(invalid("This plugin already has a pending change"));
    }
    let old = open_plain_path(&installed.path, false)?;
    verify_identity(&old, &installed.identity)?;
    verify_parent(&old, &directory.handle)?;
    let root = installed.path.parent().expect("installed plugin directory");
    let mut targets = Vec::with_capacity(tree.files.len());
    let mut directories = Vec::with_capacity(tree.directories.len());
    for staged in &tree.directories {
        let relative = relative_name(&tree.path, staged)?;
        let old = open_relative_directory(root, &relative)?
            .as_ref()
            .map(directory_identity)
            .transpose()?;
        directories.push(ApprovedDirectory {
            path: relative,
            old,
        });
    }
    for staged in &tree.files {
        let relative = relative_name(&tree.path, staged)?;
        let current = open_relative(root, &relative, false)?;
        let identity = current.as_ref().map(file_identity).transpose()?;
        let old_digest = current.map(digest).transpose()?;
        if !installed
            .path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(&relative))
            && let Some(existing) = &old_digest
            && digest(open_plain_path(staged, false)?)? == *existing
        {
            continue;
        }
        targets.push(Target {
            path: relative,
            old: identity,
            digest: old_digest,
        });
    }
    verify_main_target(&mut targets, &installed.path, installed.identity)?;
    Ok(Approval {
        root: directory_identity(&directory.handle)?,
        files: targets,
        directories,
    })
}

fn relative_name(root: &Path, path: &Path) -> io::Result<String> {
    path.strip_prefix(root)
        .map_err(io::Error::other)?
        .to_str()
        .map(|path| path.replace('\\', "/"))
        .ok_or_else(|| invalid("Invalid package path"))
}

fn digest(file: File) -> io::Result<String> {
    let size = file.metadata()?.len();
    if size > super::MAX_DLL_BYTES {
        return Err(invalid(
            "An installed plugin file exceeds the supported size",
        ));
    }
    crate::hash_tools::sha256_reader(file.take(size + 1))
}

fn directory_identity(directory: &File) -> io::Result<FileIdentity> {
    let mut id = file_identity(directory)?;
    id[16..].fill(0);
    Ok(id)
}

fn verify_main_target(files: &mut [Target], main: &Path, original: FileIdentity) -> io::Result<()> {
    let name = main
        .file_name()
        .ok_or_else(|| invalid("Invalid plugin DLL name"))?;
    let main = files
        .iter()
        .position(|target| name.eq_ignore_ascii_case(&target.path))
        .ok_or_else(|| invalid("The package does not contain the installed plugin DLL"))?;
    if files[main].old != Some(original) {
        return Err(invalid(
            "The plugin DLL changed after the update was approved",
        ));
    }
    files[main..].rotate_left(1);
    Ok(())
}

fn open_relative(root: &Path, name: &str, delete: bool) -> io::Result<Option<File>> {
    let components = path_components(name, false)?;
    let mut folder = root.to_owned();
    let mut guards = Vec::new();
    for component in &components[..components.len() - 1] {
        folder.push(component);
        match open_directory(&folder) {
            Ok(directory) => guards.push(directory),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        }
    }
    folder.push(components[components.len() - 1]);
    if delete {
        return optional_delete(&folder);
    }
    match open_plain_path(&folder, false) {
        Ok(file) => Ok(Some(file)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn open_relative_directory(root: &Path, name: &str) -> io::Result<Option<File>> {
    let mut folder = root.to_owned();
    let mut guards = Vec::new();
    let components = path_components(name, true)?;
    for component in &components[..components.len() - 1] {
        folder.push(component);
        match open_directory(&folder) {
            Ok(directory) => guards.push(directory),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        }
    }
    folder.push(components[components.len() - 1]);
    match open_directory(&folder) {
        Ok(handle) => Ok(Some(handle)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub(super) fn publish_plan(
    executable: &Path,
    installed: &Entry,
    approval: &Approval,
    archive_digest: &str,
    publish_archive: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let directory = installed_directory(executable, &installed.path)?;
    let _lock = maintenance_lock(&directory.handle)?;
    let _file_lock = lock(
        installed.path.parent().expect("installed plugin directory"),
        &directory.handle,
    )?;
    if needs_maintenance(&installed.path)
        || [
            super::REMOVAL_MARKER,
            super::UPDATE_MARKER,
            super::UPDATE_BACKUP,
        ]
        .into_iter()
        .any(|name| fs::symlink_metadata(installed.path.with_file_name(name)).is_ok())
    {
        return Err(invalid("This plugin already has a pending change"));
    }
    let record = Record {
        approval,
        archive_digest,
    };
    let bytes = serde_json::to_vec(&record).map_err(io::Error::other)?;
    if bytes.len() as u64 > MAX_MANIFEST {
        return Err(invalid("The plugin approval contains too many file paths"));
    }
    let path = installed.path.with_file_name(PLAN);
    let plan = super::prepare_file(&directory.handle, &path, |output| output.write_all(&bytes))?;
    publish_archive()?;
    plan.publish(&path)
}

#[derive(Serialize)]
struct Record<'a> {
    approval: &'a Approval,
    archive_digest: &'a str,
}

#[derive(Deserialize)]
struct Pending {
    approval: Approval,
    archive_digest: String,
}

fn read_json<T: serde::de::DeserializeOwned>(file: &mut File) -> io::Result<T> {
    if file.metadata()?.len() > MAX_MANIFEST {
        return Err(invalid("Plugin maintenance record is too large"));
    }
    file.seek(SeekFrom::Start(0))?;
    serde_json::from_reader(file.take(MAX_MANIFEST + 1)).map_err(io::Error::other)
}

fn state_name(index: usize, old: bool) -> String {
    format!("{}-{index:05}", if old { "original" } else { "staged" })
}

fn new_directory_name(index: usize) -> String {
    format!("folder-{index:05}")
}

fn existing_attempt(
    root: &Path,
    directory: &File,
    digest: &str,
) -> io::Result<Option<(PathBuf, File, File)>> {
    let Some(mut marker) = optional_delete(&root.join(STATE))? else {
        return Ok(None);
    };
    verify_parent(&marker, directory)?;
    let attempt: Attempt = read_json(&mut marker)?;
    if attempt.tag.len() != 32
        || !attempt.tag.bytes().all(|unit| unit.is_ascii_hexdigit())
        || attempt.digest != digest
    {
        return Err(invalid("Invalid plugin update journal identity"));
    }
    let path = root.join(format!(".notex-package-journal-{}", attempt.tag));
    let journal = open_directory(&path)?;
    verify_parent(&journal, directory)?;
    if directory_identity(&journal)? != attempt.identity {
        return Err(invalid("The plugin update journal directory changed"));
    }
    Ok(Some((path, journal, marker)))
}

fn new_attempt(root: &Path, directory: &File, digest: &str) -> io::Result<(PathBuf, File, File)> {
    let tag = super::package::random_tag()?;
    let path = root.join(format!(".notex-package-journal-{tag}"));
    fs::create_dir(&path)?;
    let journal = open_directory(&path)?;
    verify_parent(&journal, directory)?;
    let attempt = Attempt {
        tag,
        identity: directory_identity(&journal)?,
        digest: digest.to_owned(),
    };
    let marker = root.join(STATE);
    new_file(directory, &marker, |output| {
        serde_json::to_writer(output, &attempt).map_err(io::Error::other)
    })?;
    let marker = open_for_delete(&marker)?;
    verify_parent(&marker, directory)?;
    Ok((path, journal, marker))
}

pub(super) fn apply(
    installed: &Path,
    directory: &File,
    archive: &File,
    tree: &Tree,
    archive_digest: &[u8],
) -> io::Result<()> {
    let root = installed.parent().expect("installed plugin directory");
    let mut plan = open_for_delete(&root.join(PLAN))?;
    verify_parent(&plan, directory)?;
    let pending: Pending = read_json(&mut plan)?;
    if pending.archive_digest.as_bytes() != archive_digest
        || pending.approval.root != directory_identity(directory)?
        || pending.approval.files.len() > tree.files.len()
        || pending.approval.files.len() > MAX_CHANGES
    {
        return Err(invalid(
            "The pending plugin update no longer matches its approval",
        ));
    }
    validate_paths(&pending.approval, tree, installed)?;

    if let Some((journal, handle, marker)) =
        existing_attempt(root, directory, &pending.archive_digest)?
    {
        let paths = Paths {
            root,
            journal,
            directory: &handle,
        };
        let active = paths.journal.join("active.json");
        if let Some(mut state) = optional_delete(&active)? {
            verify_parent(&state, &handle)?;
            let approved: State = read_json(&mut state)?;
            check_recovery_state(&pending.approval, &approved)?;
            if let Some(commit) = optional_delete(&paths.journal.join(COMMIT))? {
                verify_parent(&commit, &handle)?;
                check_commit(&commit, archive_digest)?;
                finish_committed(&paths, &pending.approval, &approved, &plan)?;
                drop(state);
                drop(commit);
                drop(marker);
                drop(plan);
                return cleanup_completed(installed, directory, Some(archive));
            }
            roll_back(&paths, &pending.approval, &approved)?;
            clear_staged(&paths, &approved)?;
            delete_file(&state)?;
            drop(state);
        } else if fs::symlink_metadata(paths.journal.join(COMMIT)).is_ok() {
            return Err(invalid(
                "The committed plugin update is missing its journal",
            ));
        }
        let identity = directory_identity(&handle)?;
        delete_file(&marker)?;
        let journal = paths.journal.clone();
        drop(handle);
        remove_empty_journal(&journal, directory, &identity);
        // No unproven contents are removed when preparation was interrupted.
    }

    let main = open_for_delete(installed)?;
    verify_parent(&main, directory)?;
    let expected = pending
        .approval
        .files
        .last()
        .and_then(|item| item.old)
        .ok_or_else(|| invalid("The plugin update has no approved original DLL"))?;
    verify_identity(&main, &expected)?;
    let mut destinations = Vec::with_capacity(pending.approval.files.len());
    let mut directories = Vec::new();
    for target in &pending.approval.directories {
        let current = open_relative_directory(root, &target.path)?;
        match (current, target.old) {
            (None, None) => {}
            (Some(current), Some(old)) if directory_identity(&current)? == old => {
                directories.push(current);
            }
            _ => {
                return Err(invalid(
                    "A plugin folder changed after the update was approved",
                ));
            }
        }
    }
    for target in pending
        .approval
        .files
        .iter()
        .take(pending.approval.files.len() - 1)
    {
        let current = open_relative(root, &target.path, true)?;
        verify_target(&current, target)?;
        destinations.push(current);
    }
    // Files that were byte-identical when staged must still be identical
    // before installing the new main DLL. Keep their read guards through commit.
    let mut unchanged = Vec::new();
    let changed: HashSet<_> = pending
        .approval
        .files
        .iter()
        .map(|target| &target.path)
        .collect();
    for staged in &tree.files {
        let name = relative_name(&tree.path, staged)?;
        if changed.contains(&name) {
            continue;
        }
        let current = open_relative(root, &name, false)?
            .ok_or_else(|| invalid("A supporting plugin file disappeared after approval"))?;
        if digest(current.try_clone()?)? != digest(open_plain_path(staged, false)?)? {
            return Err(invalid("A supporting plugin file changed after approval"));
        }
        unchanged.push(current);
    }
    let current = Some(main);
    verify_target(
        &current,
        pending.approval.files.last().expect("approved main DLL"),
    )?;
    destinations.push(current);

    let (journal, handle, marker) = new_attempt(root, directory, &pending.archive_digest)?;
    let paths = Paths {
        root,
        journal,
        directory: &handle,
    };
    let active = paths.journal.join("active.json");
    let committed = paths.journal.join(COMMIT);
    let mut staged = Vec::with_capacity(pending.approval.files.len());
    for (index, target) in pending.approval.files.iter().enumerate() {
        let from = open_plain_path(&tree.path.join(&target.path), false)?;
        let to = paths.journal.join(state_name(index, false));
        new_file(&handle, &to, |output| {
            let mut input = from;
            io::copy(&mut input, output)?;
            Ok(())
        })?;
        let file = open_for_delete(&to)?;
        verify_parent(&file, &handle)?;
        staged.push(file);
    }
    let mut new_directories = Vec::with_capacity(pending.approval.directories.len());
    for (index, target) in pending.approval.directories.iter().enumerate() {
        let prepared = if target.old.is_none() {
            let name = paths.journal.join(new_directory_name(index));
            fs::create_dir(&name)?;
            let file = open_directory_delete(&name)?
                .ok_or_else(|| invalid("The staged plugin folder disappeared"))?;
            verify_parent(&file, &handle)?;
            Some(file)
        } else {
            None
        };
        new_directories.push(prepared);
    }
    let state = State {
        files: staged
            .iter()
            .map(file_identity)
            .collect::<io::Result<_>>()?,
        directories: new_directories
            .iter()
            .map(|dir| dir.as_ref().map(directory_identity).transpose())
            .collect::<io::Result<_>>()?,
    };
    new_file(&handle, &active, |output| {
        serde_json::to_writer(output, &state).map_err(io::Error::other)
    })?;
    let state_handle = open_for_delete(&active)?;
    let update = (|| {
        for (target, directory) in pending.approval.directories.iter().zip(&new_directories) {
            if let Some(directory) = directory {
                rename_new_file(directory, &root.join(&target.path))?;
            }
        }
        for (index, ((target, old), new)) in pending
            .approval
            .files
            .iter()
            .zip(destinations.iter())
            .zip(staged.iter())
            .enumerate()
        {
            if let Some(old) = old {
                rename_new_file(old, &paths.journal.join(state_name(index, true)))?;
            }
            rename_new_file(new, &root.join(&target.path))?;
        }
        new_file(&handle, &committed, |output| {
            output.write_all(archive_digest)
        })
    })();
    drop(destinations);
    drop(staged);
    drop(directories);
    drop(new_directories);
    drop(unchanged);
    match update {
        Ok(()) => {
            let commit = open_for_delete(&committed)?;
            verify_parent(&commit, &handle)?;
            check_commit(&commit, archive_digest)?;
            finish_committed(&paths, &pending.approval, &state, &plan)?;

            drop(state_handle);
            drop(commit);
            drop(marker);
            drop(plan);
            cleanup_completed(installed, directory, Some(archive))
        }
        Err(error) => match roll_back(&paths, &pending.approval, &state) {
            Ok(()) => {
                clear_staged(&paths, &state)?;
                delete_file(&state_handle)?;
                drop(state_handle);
                delete_file(&marker)?;
                let identity = directory_identity(&handle)?;
                let journal = paths.journal.clone();
                drop(handle);
                remove_empty_journal(&journal, directory, &identity);
                Err(error)
            }
            Err(rollback) => Err(io::Error::other(format!(
                "{error}\nAutomatic restoration failed: {rollback}\nBackup remains at {}",
                paths.journal.display()
            ))),
        },
    }
}

fn check_commit(mut file: &File, digest: &[u8]) -> io::Result<()> {
    let mut actual = [0; 64];
    file.read_exact(&mut actual)?;
    if actual != digest || file.read(&mut [0])? != 0 {
        return Err(invalid("Invalid plugin update commit record"));
    }
    Ok(())
}

pub(super) fn cleanup_completed(
    installed: &Path,
    directory: &File,
    archive: Option<&File>,
) -> io::Result<()> {
    let root = installed.parent().expect("installed plugin directory");
    let Some(mut marker) = optional_delete(&root.join(COMPLETED))? else {
        return Ok(());
    };
    verify_parent(&marker, directory)?;
    let pending: Pending = read_json(&mut marker)?;
    if pending.approval.root != directory_identity(directory)?
        || !super::package::valid_digest(&pending.archive_digest)
    {
        return Err(invalid("Invalid completed plugin update record"));
    }
    if let Some(archive) = archive {
        let mut read = archive;
        read.seek(SeekFrom::Start(0))?;
        let mut digest = [0; 64];
        read.read_exact(&mut digest)?;
        if pending.archive_digest.as_bytes() != digest {
            return Err(invalid("The completed update archive changed"));
        }
        delete_file(archive)?;
    }
    // All original backups were checked and removed before publishing COMPLETED.
    // These private files may already be absent after an interrupted cleanup.
    if let Some((journal, handle, state)) =
        existing_attempt(root, directory, &pending.archive_digest)?
    {
        if let Some(commit) = optional_delete(&journal.join(COMMIT))? {
            verify_parent(&commit, &handle)?;
            check_commit(&commit, pending.archive_digest.as_bytes())?;
            delete_file(&commit)?;
        }
        if let Some(active) = optional_delete(&journal.join("active.json"))? {
            verify_parent(&active, &handle)?;
            delete_file(&active)?;
        }
        delete_file(&state)?;
        // Remove only the already verified journal and only if empty.
        let identity = directory_identity(&handle)?;
        drop(handle);
        remove_empty_journal(&journal, directory, &identity);
    }
    delete_file(&marker)
}

fn remove_empty_journal(path: &Path, parent: &File, expected: &FileIdentity) {
    if let Ok(Some(journal)) = open_directory_delete(path)
        && verify_parent(&journal, parent).is_ok()
        && directory_identity(&journal).is_ok_and(|actual| actual == *expected)
    {
        let _ = delete_file(&journal);
    }
}

pub(super) fn cancel(installed: &Path, directory: &File, archive: &File) -> io::Result<()> {
    let root = installed.parent().expect("installed plugin directory");
    let plan = open_for_delete(&root.join(PLAN))?;
    verify_parent(&plan, directory)?;
    if fs::symlink_metadata(root.join(STATE)).is_ok() {
        return Err(invalid(
            "Restart to recover the interrupted plugin update before canceling",
        ));
    }
    delete_file(&plan)?;
    delete_file(archive)
}

pub(super) fn open_directory_delete(path: &Path) -> io::Result<Option<File>> {
    match OpenOptions::new()
        .access_mode(GENERIC_READ | DELETE)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
    {
        Ok(file) => {
            let data = file.metadata()?;
            if !data.is_dir() || data.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(invalid(
                    "The installed plugin folder is not an ordinary directory",
                ));
            }
            Ok(Some(file))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn validate_paths(approval: &Approval, tree: &Tree, installed: &Path) -> io::Result<()> {
    if approval.files.is_empty()
        || approval.directories.len() != tree.directories.len()
        || !installed.file_name().is_some_and(|name| {
            approval
                .files
                .last()
                .is_some_and(|target| name.eq_ignore_ascii_case(&target.path))
        })
    {
        return Err(invalid("Invalid approved plugin paths"));
    }
    let mut paths = tree
        .files
        .iter()
        .map(|path| relative_name(&tree.path, path))
        .collect::<io::Result<HashSet<_>>>()?;
    for target in &approval.files {
        path_components(&target.path, false)?;
        if !paths.remove(&target.path)
            || target.old.is_some()
                != target
                    .digest
                    .as_deref()
                    .is_some_and(super::package::valid_digest)
        {
            return Err(invalid("Invalid approved plugin file"));
        }
    }
    for (target, path) in approval.directories.iter().zip(&tree.directories) {
        path_components(&target.path, true)?;
        if relative_name(&tree.path, path)? != target.path {
            return Err(invalid("Invalid approved plugin directory"));
        }
    }
    Ok(())
}

fn check_recovery_state(approval: &Approval, state: &State) -> io::Result<()> {
    if state.files.len() != approval.files.len()
        || state.directories.len() != approval.directories.len()
        || state
            .directories
            .iter()
            .zip(&approval.directories)
            .any(|(new, target)| new.is_some() == target.old.is_some())
    {
        return Err(invalid("Invalid plugin update recovery journal"));
    }
    Ok(())
}

fn guarded_directories(
    paths: &Paths<'_>,
    approval: &Approval,
    state: &State,
) -> io::Result<Vec<Option<File>>> {
    let mut held = Vec::new();
    for (target, staged) in approval.directories.iter().zip(&state.directories) {
        match open_relative_directory(paths.root, &target.path)? {
            Some(handle) => {
                let identity = directory_identity(&handle)?;
                if !(target.old == Some(identity) || *staged == Some(identity)) {
                    return Err(invalid("A plugin directory changed during update recovery"));
                }
                held.push(Some(handle));
            }
            None if target.old.is_none() => held.push(None),
            None => return Err(invalid("An original plugin directory disappeared")),
        }
    }
    Ok(held)
}

fn verify_target(file: &Option<File>, target: &Target) -> io::Result<()> {
    let actual = file.as_ref().map(file_identity).transpose()?;
    if actual != target.old {
        return Err(invalid(
            "A plugin file changed after the update was approved",
        ));
    }
    if let (Some(file), Some(expected)) = (file, &target.digest)
        && &digest(file.try_clone()?)? != expected
    {
        return Err(invalid(
            "A plugin file's contents changed after the update was approved",
        ));
    }
    Ok(())
}

fn backed_up(paths: &Paths<'_>, index: usize, target: &Target) -> io::Result<Option<File>> {
    let backup = optional_delete(&paths.journal.join(state_name(index, true)))?;
    if let Some(backup) = &backup {
        verify_parent(backup, paths.directory)?;
        if Some(file_identity(backup)?) != target.old {
            return Err(invalid(
                "The original plugin backup no longer has its recorded identity",
            ));
        }
        if let Some(expected) = &target.digest
            && &digest(backup.try_clone()?)? != expected
        {
            return Err(invalid("An original plugin backup's contents changed"));
        }
    }
    Ok(backup)
}

fn roll_back(paths: &Paths<'_>, approval: &Approval, state: &State) -> io::Result<()> {
    let mut directories = guarded_directories(paths, approval, state)?;
    for (index, (target, staged)) in approval.files.iter().zip(&state.files).enumerate().rev() {
        let current = open_relative(paths.root, &target.path, true)?;
        let backup = backed_up(paths, index, target)?;
        let current_identity = current.as_ref().map(file_identity).transpose()?;
        if current_identity == Some(*staged) {
            let name = paths.journal.join(state_name(index, false));
            rename_new_file(current.as_ref().expect("recorded staged file"), &name)?;
        } else if current_identity.is_some() && (current_identity != target.old || backup.is_some())
        {
            return Err(invalid("A plugin file changed during update rollback"));
        }
        if let Some(backup) = backup {
            rename_new_file(&backup, &paths.root.join(&target.path))?;
        } else if target.old.is_some() && current_identity != target.old {
            return Err(invalid("An original plugin file could not be found"));
        }
    }
    for (index, (target, new)) in approval
        .directories
        .iter()
        .zip(&state.directories)
        .enumerate()
        .rev()
    {
        let Some(new) = new else { continue };
        let guarded = directories[index].take();
        let existed = guarded.is_some();
        drop(guarded);
        let path = paths.root.join(&target.path);
        if let Some(file) = open_directory_delete(&path)? {
            if directory_identity(&file)? != *new || fs::read_dir(&path)?.next().is_some() {
                return Err(invalid(
                    "A new plugin directory was changed during update rollback",
                ));
            }
            rename_new_file(&file, &paths.journal.join(new_directory_name(index)))?;
        } else if existed {
            return Err(invalid(
                "A new plugin directory disappeared during rollback",
            ));
        }
    }
    Ok(())
}

fn finish_committed(
    paths: &Paths<'_>,
    approval: &Approval,
    state: &State,
    plan: &File,
) -> io::Result<()> {
    let _directories = guarded_directories(paths, approval, state)?;
    let mut installed = Vec::with_capacity(state.files.len());
    for (target, staged) in approval.files.iter().zip(&state.files) {
        let file = open_relative(paths.root, &target.path, false)?;
        if file.as_ref().map(file_identity).transpose()? != Some(*staged) {
            return Err(invalid(
                "An installed plugin file changed before cleanup completed",
            ));
        }
        installed.push(file);
    }
    let backups = approval
        .files
        .iter()
        .enumerate()
        .map(|(index, target)| backed_up(paths, index, target))
        .collect::<io::Result<Vec<_>>>()?;
    for backup in backups.iter().flatten() {
        delete_file(backup)?;
    }
    rename_new_file(plan, &paths.root.join(COMPLETED))
}

fn clear_staged(paths: &Paths<'_>, state: &State) -> io::Result<()> {
    for (index, expected) in state.files.iter().enumerate() {
        if let Some(file) = optional_delete(&paths.journal.join(state_name(index, false)))? {
            verify_parent(&file, paths.directory)?;
            verify_identity(&file, expected)?;
            delete_file(&file)?;
        }
    }
    for (index, expected) in state.directories.iter().enumerate() {
        if let Some(expected) = expected
            && let Some(directory) =
                open_directory_delete(&paths.journal.join(new_directory_name(index)))?
        {
            verify_parent(&directory, paths.directory)?;
            if directory_identity(&directory)? != *expected {
                return Err(invalid("The staged plugin directory changed"));
            }
            delete_file(&directory)?;
        }
    }
    Ok(())
}
