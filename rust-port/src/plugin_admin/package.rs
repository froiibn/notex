use std::collections::{BTreeMap, HashSet};
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use windows_sys::Win32::Foundation::GENERIC_READ;
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
};
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_SHARE_READ, FILE_SHARE_WRITE,
};
use zip::{ZipArchive, ZipReadOptions};

use super::download::check_cancel;
use super::sidecars;
use super::{
    Entry, MAX_DLL_BYTES, create_directory, delete_file, dll_name, installation, invalid,
    maintenance_lock, new_file, open_directory, open_for_delete, open_plain_path, prepare_file,
    rename_new_file, valid_module_name, validate_machine, verify_parent,
};

const MAX_PACKAGE: u64 = 128 * 1024 * 1024;
const MAX_UNPACKED: u64 = 512 * 1024 * 1024;
const MAX_ENTRIES: usize = 2048;
const HEADER: u64 = 64;
const PENDING: &str = ".notex-packages";
const SUFFIX: &str = ".zip.pending";
const UPDATE_SUFFIX: &str = ".zip.update";
const RECEIPT: &str = ".notex-package.receipt";

pub(super) fn valid_digest(sha: &str) -> bool {
    sha.len() == HEADER as usize && sha.bytes().all(|byte| byte.is_ascii_hexdigit())
}

struct Cancellable<'a, R>(R, &'a AtomicBool);

impl<R: Read> Read for Cancellable<'_, R> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        check_cancel(self.1)?;
        self.0.read(output)
    }
}

pub(super) fn pending_installs(executable: &Path) -> io::Result<Vec<String>> {
    let root = installation(executable)?.join("plugins");
    let _root = match open_directory(&root) {
        Ok(handle) => handle,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let pending = root.join(PENDING);
    let _directory = match open_directory(&pending) {
        Ok(handle) => handle,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut names = Vec::new();
    for entry in fs::read_dir(pending)? {
        let entry = entry?;
        if let Some(name) = pending_stem(&entry.file_name())
            && entry.file_type()?.is_file()
        {
            names.push(name.to_owned());
        }
    }
    Ok(names)
}

pub(super) fn cancel_install(executable: &Path, stem: &str) -> io::Result<()> {
    if !valid_module_name(OsStr::new(stem)) {
        return Err(invalid("Invalid plugin folder name"));
    }
    let root = installation(executable)?.join("plugins");
    let _root = open_directory(&root)?;
    let pending = root.join(PENDING);
    let directory = open_directory(&pending)?;
    let _lock = maintenance_lock(&directory)?;
    let mut archive = open_for_delete(&pending.join(format!("{stem}{SUFFIX}")))?;
    verify_parent(&archive, &directory)?;
    let mut digest = [0; HEADER as usize];
    archive.read_exact(&mut digest)?;
    if let Ok(published) = open_directory(&root.join(stem))
        && let Ok(mut receipt) = open_for_delete(&root.join(stem).join(RECEIPT))
    {
        verify_parent(&receipt, &published)?;
        let mut actual = [0; HEADER as usize];
        receipt.read_exact(&mut actual)?;
        if digest == actual {
            return Err(invalid("This plugin package has already been installed"));
        }
    }
    delete_file(&archive)
}

fn pending_stem(name: &OsStr) -> Option<&str> {
    let stem = name.to_str()?.strip_suffix(SUFFIX)?;
    valid_module_name(OsStr::new(stem)).then_some(stem)
}

pub(super) fn queue(
    executable: &Path,
    stem: &str,
    digest: &str,
    input: impl Read,
    installed: Option<&Entry>,
    cancel: &AtomicBool,
) -> io::Result<()> {
    if !valid_module_name(OsStr::new(stem)) || !valid_digest(digest) {
        return Err(invalid(
            "This catalog entry has no valid package name and SHA-256",
        ));
    }
    let install = installation(executable)?;
    let _install = open_directory(&install)?;
    let root = install.join("plugins");
    let root_handle = create_directory(&root)?;
    let pending = root.join(PENDING);
    let pending_handle = create_directory(&pending)?;
    let suffix = if installed.is_some() {
        UPDATE_SUFFIX
    } else {
        SUFFIX
    };
    let record = pending.join(format!("{stem}{suffix}"));
    let digest = digest.to_ascii_lowercase();
    let mut archive = prepare_file(&pending_handle, &record, |file| {
        file.write_all(digest.as_bytes())?;
        let mut reader = Cancellable(input, cancel).take(MAX_PACKAGE + 1);
        let length = io::copy(&mut reader, file)?;
        if !(1..=MAX_PACKAGE).contains(&length) {
            return Err(invalid("Plugin ZIP is empty or exceeds 128 MiB"));
        }
        Ok(())
    })?;
    let (tree, _) = unpack(&root, &root_handle, &mut archive.file, stem, cancel)?;
    check_cancel(cancel)?;
    match installed {
        None => {
            match fs::symlink_metadata(root.join(stem)) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
                Ok(_) => return Err(invalid("The plugin folder already exists")),
            }
            archive.publish(&record)
        }
        Some(installed) => {
            let _queue_lock = maintenance_lock(&pending_handle)?;
            let approval = sidecars::capture(executable, installed, &tree)?;
            check_cancel(cancel)?;
            sidecars::publish_plan(executable, installed, &approval, &digest, || {
                if let Some(previous) = super::optional_delete(&record)? {
                    verify_parent(&previous, &pending_handle)?;
                    delete_file(&previous)?;
                }
                archive.publish(&record)
            })
        }
    }
}

pub(super) fn apply_update(
    root: &Path,
    root_handle: &File,
    directory: &File,
    installed: &Path,
    stem: &OsStr,
) -> io::Result<()> {
    if !sidecars::needs_maintenance(installed) {
        return Ok(());
    }
    let _file_lock = sidecars::lock(
        installed.parent().expect("installed plugin directory"),
        directory,
    )?;
    let name = stem
        .to_str()
        .ok_or_else(|| invalid("Invalid plugin folder"))?;
    let pending = root.join(PENDING);
    let pending_handle = open_directory(&pending)?;
    let mut archive = super::optional_delete(&pending.join(format!("{name}{UPDATE_SUFFIX}")))?;
    if let Some(archive) = &archive {
        verify_parent(archive, &pending_handle)?;
    }
    if !sidecars::has_pending(installed) {
        return sidecars::cleanup_completed(installed, directory, archive.as_ref());
    }
    let archive = archive
        .as_mut()
        .ok_or_else(|| invalid("The pending plugin update archive is missing"))?;
    let (tree, digest) = unpack(root, root_handle, archive, name, &AtomicBool::new(false))?;
    sidecars::apply(installed, directory, archive, &tree, &digest)
}

pub(super) fn cancel_update(
    executable: &Path,
    installed: &Path,
    directory: &File,
) -> io::Result<()> {
    let _file_lock = sidecars::lock(
        installed.parent().expect("installed plugin directory"),
        directory,
    )?;
    let stem = installed
        .file_stem()
        .and_then(OsStr::to_str)
        .ok_or_else(|| invalid("Invalid plugin name"))?;
    let root = installation(executable)?.join("plugins");
    let pending = root.join(PENDING);
    let pending_handle = open_directory(&pending)?;
    let archive = open_for_delete(&pending.join(format!("{stem}{UPDATE_SUFFIX}")))?;
    verify_parent(&archive, &pending_handle)?;
    sidecars::cancel(installed, directory, &archive)
}

pub(super) fn apply_installs(root: &Path, root_handle: &File) -> Vec<String> {
    let pending = root.join(PENDING);
    let run = || -> io::Result<Vec<String>> {
        let directory = match open_directory(&pending) {
            Ok(directory) => directory,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let _lock = maintenance_lock(&directory)?;
        let mut failures = Vec::new();
        for entry in fs::read_dir(&pending)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(stem) = pending_stem(&name) else {
                continue;
            };
            let result: io::Result<()> = (|| {
                let destination = root.join(stem);
                let mut record = open_for_delete(&entry.path())?;
                verify_parent(&record, &directory)?;
                let cancel = AtomicBool::new(false);
                let (mut tree, digest) = unpack(root, root_handle, &mut record, stem, &cancel)?;
                match open_directory(&destination) {
                    Ok(target) => {
                        let mut receipt = open_for_delete(&destination.join(RECEIPT))?;
                        verify_parent(&receipt, &target)?;
                        let mut installed = [0u8; HEADER as usize];
                        receipt.read_exact(&mut installed)?;
                        if digest != installed || receipt.read(&mut [0])? != 0 {
                            return Err(invalid("The plugin folder already exists"));
                        }
                        delete_file(&record)?;
                        delete_file(&receipt)
                    }
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {
                        let receipt = tree.path.join(RECEIPT);
                        new_file(&tree.handle, &receipt, |output| output.write_all(&digest))?;
                        tree.track_file(&receipt)?;
                        tree.publish(&destination)?;
                        delete_file(&record)?;
                        let directory = open_directory(&destination)?;
                        let receipt = open_for_delete(&destination.join(RECEIPT))?;
                        verify_parent(&receipt, &directory)?;
                        delete_file(&receipt)
                    }
                    Err(error) => Err(error),
                }
            })();
            if let Err(error) = result {
                failures.push(format!("{stem} — {error}"));
            }
        }
        Ok(failures)
    };
    run().unwrap_or_else(|error| vec![format!("Plugin packages — {error}")])
}

pub(super) struct Tree {
    pub(super) path: PathBuf,
    handle: File,
    pub(super) files: Vec<PathBuf>,
    identities: Vec<super::FileIdentity>,
    pub(super) directories: Vec<PathBuf>,
    children: BTreeMap<PathBuf, File>,
    main: Option<PathBuf>,
    published: bool,
}

pub(super) fn random_tag() -> io::Result<String> {
    let mut random = [0u8; 16];
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            random.as_mut_ptr(),
            random.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        return Err(io::Error::other(
            "Could not create a private plugin staging directory",
        ));
    }
    Ok(format!("{:032x}", u128::from_le_bytes(random)))
}

impl Tree {
    fn create(root: &Path, root_handle: &File) -> io::Result<Self> {
        let path = root.join(format!(".notex-package-{}", random_tag()?));
        fs::create_dir(&path)?;
        let handle = OpenOptions::new()
            .access_mode(GENERIC_READ | DELETE)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
            .open(&path)?;
        let metadata = handle.metadata()?;
        if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(invalid("The plugin staging directory changed"));
        }
        let tree = Self {
            path,
            handle,
            files: Vec::new(),
            identities: Vec::new(),
            directories: Vec::new(),
            children: BTreeMap::new(),
            main: None,
            published: false,
        };
        verify_parent(&tree.handle, root_handle)?;
        Ok(tree)
    }

    fn publish(mut self, destination: &Path) -> io::Result<()> {
        // Windows only renames the tree root after child handles are closed.
        // Keep the verified tree root held and clean through guarded paths on error.
        if !self.children.is_empty() {
            self.children.clear();
            if let Err(error) = rename_new_file(&self.handle, destination) {
                for path in &self.directories {
                    if let Ok(handle) = open_directory(path) {
                        let parent = path
                            .parent()
                            .and_then(|parent| self.children.get(parent))
                            .unwrap_or(&self.handle);
                        if verify_parent(&handle, parent).is_ok() {
                            self.children.insert(path.clone(), handle);
                        }
                    }
                }
                return Err(error);
            }
        } else {
            rename_new_file(&self.handle, destination)?;
        }
        self.published = true;
        Ok(())
    }

    fn track_file(&mut self, path: &Path) -> io::Result<()> {
        let file = open_plain_path(path, false)?;
        let directory = path
            .parent()
            .and_then(|parent| self.children.get(parent))
            .unwrap_or(&self.handle);
        verify_parent(&file, directory)?;
        self.identities.push(super::file_identity(&file)?);
        self.files.push(path.to_owned());
        Ok(())
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        if self.published {
            return;
        }
        for (path, identity) in self.files.iter().zip(&self.identities).rev() {
            let Some(directory) = path.parent().and_then(|parent| {
                if parent == self.path {
                    Some(&self.handle)
                } else {
                    self.children.get(parent)
                }
            }) else {
                continue;
            };
            if let Ok(file) = open_for_delete(path)
                && verify_parent(&file, directory).is_ok()
                && super::verify_identity(&file, identity).is_ok()
            {
                let _ = delete_file(&file);
            }
        }
        for path in self.directories.iter().rev() {
            if let Some(handle) = self.children.remove(path) {
                let identity = super::file_identity(&handle);
                drop(handle);
                let directory = path
                    .parent()
                    .and_then(|parent| self.children.get(parent))
                    .unwrap_or(&self.handle);
                if let Ok(identity) = identity
                    && let Ok(Some(current)) = sidecars::open_directory_delete(path)
                    && verify_parent(&current, directory).is_ok()
                    && super::verify_identity(&current, &identity).is_ok()
                {
                    let _ = delete_file(&current);
                }
            }
        }
        let _ = delete_file(&self.handle);
    }
}

fn unpack(
    root: &Path,
    root_handle: &File,
    record: &mut File,
    stem: &str,
    cancel: &AtomicBool,
) -> io::Result<(Tree, [u8; HEADER as usize])> {
    let size = record.metadata()?.len().saturating_sub(HEADER);
    if !(1..=MAX_PACKAGE).contains(&size) {
        return Err(invalid("Invalid pending plugin package size"));
    }
    record.seek(SeekFrom::Start(0))?;
    let mut digest = [0; HEADER as usize];
    record.read_exact(&mut digest)?;
    let expected = std::str::from_utf8(&digest).map_err(io::Error::other)?;
    if !valid_digest(expected)
        || crate::hash_tools::sha256_reader(Cancellable((&mut *record).take(size), cancel))?
            != expected
    {
        return Err(invalid("Plugin ZIP SHA-256 did not match the catalog"));
    }
    check_cancel(cancel)?;
    let mut zip = ZipSlice {
        file: record,
        length: size,
        position: 0,
        comment: None,
    };
    let (entry_count, central_offset) = check_directory_bounds(&mut zip)?;
    let mut archive = ZipArchive::new(BufReader::new(zip)).map_err(io::Error::other)?;
    if archive.len() != entry_count
        || archive.central_directory_start() != central_offset
        || archive.has_duplicate_names()
    {
        return Err(invalid(
            "Invalid plugin archive file count or duplicate name",
        ));
    }
    let mut tree = Tree::create(root, root_handle)?;
    let mut names = HashSet::new();
    let mut unpacked = 0u64;
    let expected = dll_name(OsStr::new(stem));
    for index in 0..archive.len() {
        check_cancel(cancel)?;
        let mut entry = archive
            .by_index_with_options(
                index,
                ZipReadOptions::new().enforce_header_consistency(true),
            )
            .map_err(io::Error::other)?;
        let is_dir = entry.is_dir();
        let name = entry.name().map_err(io::Error::other)?;
        let components = path_components(&name, is_dir)?;
        if !names.insert(components.join("/").to_lowercase()) {
            return Err(invalid("Plugin ZIP contains duplicate Windows paths"));
        }
        let mode = entry.unix_mode().map(|mode| mode & 0o170000).unwrap_or(0);
        if entry.encrypted()
            || entry.is_symlink()
            || !matches!(mode, 0 | 0o040000 | 0o100000)
            || (is_dir && entry.size() != 0)
            || (mode == 0o040000 && !is_dir)
            || (mode == 0o100000 && is_dir)
        {
            return Err(invalid("Plugin ZIP contains an unsupported entry type"));
        }
        let count = components.len() - usize::from(!is_dir);
        let mut folder = tree.path.clone();
        for component in &components[..count] {
            folder.push(component);
            if !tree.children.contains_key(&folder) {
                fs::create_dir(&folder)?;
                tree.directories.push(folder.clone());
                tree.children
                    .insert(folder.clone(), open_directory(&folder)?);
            }
        }
        if is_dir {
            continue;
        }
        let length = entry.size();
        let main = count == 0
            && components
                .last()
                .is_some_and(|name| OsStr::new(name).eq_ignore_ascii_case(&expected));
        if main && (!(1..=MAX_DLL_BYTES).contains(&length) || tree.main.is_some()) {
            return Err(invalid("Invalid main plugin DLL size or duplicate name"));
        }
        unpacked = unpacked
            .checked_add(length)
            .filter(|total| *total <= MAX_UNPACKED)
            .ok_or_else(|| invalid("Expanded plugin package exceeds 512 MiB"))?;
        let file = folder.join(components.last().expect("checked nonempty archive path"));
        let handle = tree.children.get(&folder).unwrap_or(&tree.handle);
        new_file(handle, &file, |output| {
            let mut reader = Cancellable((&mut entry).take(length + 1), cancel);
            let copied = io::copy(&mut reader, output)?;
            if copied != length {
                return Err(invalid(
                    "The expanded plugin file did not match its declared size",
                ));
            }
            Ok(())
        })?;
        let mut opened = open_plain_path(&file, false)?;
        verify_parent(&opened, handle)?;
        tree.identities.push(super::file_identity(&opened)?);
        tree.files.push(file.clone());
        if main {
            validate_machine(&mut opened)?;
            tree.main = Some(file);
        }
    }
    if tree.main.is_none() {
        return Err(invalid("The plugin ZIP has no expected DLL at its root"));
    }
    Ok((tree, digest))
}

fn check_directory_bounds(zip: &mut ZipSlice<'_>) -> io::Result<(usize, u64)> {
    // These small, single-disk packages do not need ZIP64. Bound the central
    // directory prior to handing it to the ZIP parser, which allocates entries.
    const END_SIZE: usize = 22;
    let tail_size = zip.length.min((END_SIZE + u16::MAX as usize) as u64) as usize;
    let tail_start = zip.length - tail_size as u64;
    zip.seek(SeekFrom::Start(tail_start))?;
    let mut tail = vec![0; tail_size];
    zip.read_exact(&mut tail)?;
    for index in (0..=tail.len().saturating_sub(END_SIZE)).rev() {
        let record = &tail[index..];
        if record.len() < END_SIZE || !record.starts_with(b"PK\x05\x06") {
            continue;
        }
        let u16_at = |at| u16::from_le_bytes([record[at], record[at + 1]]);
        let u32_at =
            |at| u32::from_le_bytes(record[at..at + 4].try_into().expect("ZIP field")) as u64;
        if usize::from(u16_at(20)) != record.len() - END_SIZE {
            continue;
        }
        let count = usize::from(u16_at(10));
        let size = u32_at(12);
        let offset = u32_at(16);
        if u16_at(4) == 0
            && u16_at(6) == 0
            && u16_at(8) == u16_at(10)
            && (1..=MAX_ENTRIES).contains(&count)
            && size <= 4 * 1024 * 1024
            && offset + size == tail_start + index as u64
        {
            zip.length = tail_start + index as u64 + END_SIZE as u64;
            // Remove the archive comment from the parser's view to prevent it
            // from treating signatures embedded in comments as another archive.
            zip.comment = Some(zip.length - 2);
            zip.seek(SeekFrom::Start(0))?;
            return Ok((count, offset));
        }
        break;
    }
    Err(invalid(
        "Plugin ZIP has an unsupported or oversized central directory",
    ))
}

pub(super) fn path_components(name: &str, is_dir: bool) -> io::Result<Vec<&str>> {
    let name = if is_dir {
        name.strip_suffix('/').unwrap_or(name)
    } else {
        name
    };
    let components: Vec<_> = name.split('/').collect();
    if name.len() > 2048
        || components.len() > 16
        || components.iter().any(|value| !safe_component(value))
    {
        return Err(invalid("Plugin ZIP contains an unsafe Windows path"));
    }
    Ok(components)
}

fn safe_component(value: &str) -> bool {
    // The generic name checker also rejects config/disabled, which are safe inside
    // a plugin folder. Disallow DOS aliases to prevent alternate spellings.
    !value.contains('~')
        && (valid_module_name(OsStr::new(value))
            || value.eq_ignore_ascii_case("config")
            || value.eq_ignore_ascii_case("disabled"))
}

struct ZipSlice<'a> {
    file: &'a mut File,
    length: u64,
    position: u64,
    comment: Option<u64>,
}

impl Read for ZipSlice<'_> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        let count = self
            .length
            .saturating_sub(self.position)
            .min(output.len() as u64) as usize;
        self.file.seek(SeekFrom::Start(HEADER + self.position))?;
        let count = self.file.read(&mut output[..count])?;
        if let Some(comment) = self.comment {
            for offset in comment..comment + 2 {
                if let Some(index) = offset.checked_sub(self.position)
                    && let Some(byte) = output[..count].get_mut(index as usize)
                {
                    *byte = 0;
                }
            }
        }
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for ZipSlice<'_> {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        self.position = match position {
            SeekFrom::Start(offset) => Some(offset),
            SeekFrom::Current(offset) => self.position.checked_add_signed(offset),
            SeekFrom::End(offset) => self.length.checked_add_signed(offset),
        }
        .filter(|offset| *offset <= self.length)
        .ok_or_else(|| invalid("The ZIP refers to data outside the plugin archive"))?;
        Ok(self.position)
    }
}
