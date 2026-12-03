use std::cell::RefCell;
use std::collections::HashSet;
use std::ffi::OsStr;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut, without_provenance};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use serde::Deserialize;
use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::{
    FindResourceW, GetModuleHandleW, LOAD_LIBRARY_AS_DATAFILE_EXCLUSIVE,
    LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW, LoadResource, LockResource, SizeofResource,
};
use windows_sys::Win32::UI::Controls::EM_SETLIMITTEXT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use super::download::Response;
use super::package;
use super::{
    Entry, choose_file, confirm, dll_version, make_dialog_template, open_plain_path, wide,
};

const OPEN: i32 = 1100;
const SEARCH: i32 = 1101;
const SEARCH_FIELD: i32 = 1102;
const INSTALLED: i32 = 1103;
const LIST: i32 = 1104;
const DETAILS: i32 = 1105;
const STATUS: i32 = 1106;
const OFFICIAL: i32 = 1107;
const INSTALL: i32 = 1108;
const LOCAL_ZIP: i32 = 1109;
const RESTART: i32 = 1110;
const CANCEL_INSTALL: i32 = 1111;
const WORKER_TIMER: usize = 1;
const MAX_SEARCH: usize = 256;
const MAX_CATALOG: usize = 8 * 1024 * 1024;
const MAX_RESOURCE_DLL: u64 = 32 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const RESOURCE_TYPE: usize = 256;
const RESOURCE_ID: usize = 101;
const OFFICIAL_HOST: &str =
    "https://raw.githubusercontent.com/notepad-plus-plus/nppPluginList/master/src/";

#[derive(Deserialize)]
struct CatalogFile {
    version: String,
    #[serde(default)]
    arch: Option<String>,
    #[serde(rename = "npp-plugins")]
    plugins: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Metadata {
    folder_name: String,
    display_name: String,
    version: String,
    author: String,
    description: String,
    homepage: String,
    repository: String,
    id: String,
    npp_compatible_versions: Option<String>,
    old_versions_compatibility: Option<String>,
}

impl Metadata {
    fn valid(&self) -> bool {
        [&self.folder_name, &self.display_name, &self.version]
            .into_iter()
            .all(|value| !value.trim().is_empty() && value.len() <= 512 && !value.contains('\0'))
            && [
                Some(&self.author),
                Some(&self.description),
                Some(&self.homepage),
                Some(&self.repository),
                Some(&self.id),
                self.npp_compatible_versions.as_ref(),
                self.old_versions_compatibility.as_ref(),
            ]
            .into_iter()
            .flatten()
            .all(|value| value.len() <= 16_384 && !value.contains('\0'))
    }
}

struct CatalogEntry {
    metadata: Metadata,
    name: String,
    folder: String,
    description: String,
    installed: bool,
}

impl CatalogEntry {
    fn matches(&self, term: &str, field: usize, installed: usize) -> bool {
        let status_matches = match installed {
            1 => self.installed,
            2 => !self.installed,
            _ => true,
        };
        status_matches
            && (term.is_empty()
                || (field != 2 && (self.name.contains(term) || self.folder.contains(term)))
                || (field != 1 && self.description.contains(term)))
    }

    fn details(&self) -> String {
        let metadata = &self.metadata;
        let mut details = metadata.description.clone();
        for (label, value) in [
            ("Folder", metadata.folder_name.as_str()),
            ("Author", &metadata.author),
            ("Homepage", &metadata.homepage),
            ("Repository", &metadata.repository),
            ("Catalog identifier", &metadata.id),
            (
                "Original host compatibility",
                metadata
                    .npp_compatible_versions
                    .as_deref()
                    .unwrap_or_default(),
            ),
            (
                "Older versions compatibility",
                metadata
                    .old_versions_compatibility
                    .as_deref()
                    .unwrap_or_default(),
            ),
        ] {
            if !value.is_empty() {
                if !details.is_empty() {
                    details.push('\n');
                }
                details.push_str(label);
                details.push_str(" — ");
                details.push_str(value);
            }
        }
        details.replace("\r\n", "\n").replace('\n', "\r\n")
    }
}

struct Catalog {
    source: PathBuf,
    version: String,
    entries: Vec<CatalogEntry>,
    skipped: usize,
}

impl Catalog {
    fn download(installed: &HashSet<String>, cancel: &AtomicBool) -> io::Result<Self> {
        let name = if cfg!(target_arch = "x86_64") {
            "pl.x64.json"
        } else {
            "pl.arm64.json"
        };
        let mut bytes = Vec::new();
        Response::get(&format!("{OFFICIAL_HOST}{name}"), false, cancel)?
            .take(MAX_CATALOG as u64 + 1)
            .read_to_end(&mut bytes)?;
        Self::parse(PathBuf::from(name), &bytes, installed)
    }

    fn load(source: PathBuf, installed: &HashSet<String>) -> io::Result<Self> {
        let source = std::path::absolute(source)?;
        let file = open_plain_path(&source, false)?;
        let extension = source.extension().and_then(|extension| extension.to_str());
        let bytes = match extension {
            Some(extension) if extension.eq_ignore_ascii_case("json") => {
                let mut bytes = Vec::new();
                file.take(MAX_CATALOG as u64 + 1).read_to_end(&mut bytes)?;
                bytes
            }
            Some(extension) if extension.eq_ignore_ascii_case("dll") => {
                if file.metadata()?.len() > MAX_RESOURCE_DLL {
                    return Err(invalid("The catalog resource file exceeds its size limit"));
                }
                // Keep the selected file protected from replacement while mapping it.
                let bytes = resource_bytes(&source)?;
                drop(file);
                bytes
            }
            _ => return Err(invalid("Choose a catalog JSON or resource DLL")),
        };
        if bytes.len() > MAX_CATALOG {
            return Err(invalid("The catalog exceeds its size limit"));
        }
        Self::parse(source, &bytes, installed)
    }

    fn parse(source: PathBuf, bytes: &[u8], installed: &HashSet<String>) -> io::Result<Self> {
        if bytes.len() > MAX_CATALOG {
            return Err(invalid("The catalog exceeds its size limit"));
        }
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        let file: CatalogFile = serde_json::from_slice(bytes).map_err(invalid)?;
        let expected = if cfg!(target_arch = "x86_64") {
            "64"
        } else {
            "arm64"
        };
        if let Some(arch) = file.arch.as_deref()
            && !arch.eq_ignore_ascii_case(expected)
        {
            return Err(invalid(
                "The plugin catalog is for a different architecture",
            ));
        }
        if file.version.trim().is_empty() || file.version.len() > 512 || file.version.contains('\0')
        {
            return Err(invalid("Missing or invalid catalog version"));
        }
        if file.plugins.len() > MAX_ENTRIES {
            return Err(invalid("The catalog has too many entries"));
        }
        let total = file.plugins.len();
        let mut entries = Vec::new();
        let mut folders = HashSet::new();
        for item in file.plugins {
            let Ok(metadata) = serde_json::from_value::<Metadata>(item) else {
                continue;
            };
            if !metadata.valid() {
                continue;
            }
            let folder = metadata.folder_name.to_lowercase();
            if !folders.insert(folder.clone()) {
                continue;
            }
            entries.push(CatalogEntry {
                name: metadata.display_name.to_lowercase(),
                description: metadata.description.to_lowercase(),
                installed: installed.contains(&folder),
                folder,
                metadata,
            });
        }
        entries
            .sort_by(|left, right| (&left.name, &left.folder).cmp(&(&right.name, &right.folder)));
        let skipped = total - entries.len();
        Ok(Self {
            source,
            version: file.version,
            entries,
            skipped,
        })
    }
}

struct DataFile(HMODULE);

impl Drop for DataFile {
    fn drop(&mut self) {
        unsafe { FreeLibrary(self.0) };
    }
}

fn resource_bytes(source: &Path) -> io::Result<Vec<u8>> {
    let path = wide(source.as_os_str());
    let module = unsafe {
        LoadLibraryExW(
            path.as_ptr(),
            null_mut(),
            LOAD_LIBRARY_AS_DATAFILE_EXCLUSIVE | LOAD_LIBRARY_AS_IMAGE_RESOURCE,
        )
    };
    if module.is_null() {
        return Err(io::Error::last_os_error());
    }
    let module = DataFile(module);
    let resource = unsafe {
        FindResourceW(
            module.0,
            without_provenance(RESOURCE_ID),
            without_provenance(RESOURCE_TYPE),
        )
    };
    if resource.is_null() {
        return Err(invalid(
            "The DLL does not contain the original catalog resource",
        ));
    }
    let size = unsafe { SizeofResource(module.0, resource) } as usize;
    if size == 0 || size > MAX_CATALOG {
        return Err(invalid(
            "The catalog resource is empty or exceeds its size limit",
        ));
    }
    let data = unsafe { LoadResource(module.0, resource) };
    if data.is_null() {
        return Err(io::Error::last_os_error());
    }
    let address = unsafe { LockResource(data) };
    if address.is_null() {
        return Err(invalid("Could not read the catalog resource"));
    }
    let bytes = unsafe { std::slice::from_raw_parts(address.cast::<u8>(), size) };
    let end = bytes
        .iter()
        .rposition(|&value| value != 0)
        .map_or(0, |position| position + 1);
    Ok(bytes[..end].to_vec())
}

fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

enum Task {
    Catalog(Catalog),
    Queued(String),
}

struct Worker {
    task: JoinHandle<io::Result<Task>>,
    cancel: Arc<AtomicBool>,
}

struct View<'a> {
    executable: &'a Path,
    entries: &'a [Entry],
    installed: HashSet<String>,
    catalog: Option<Catalog>,
    visible: Vec<usize>,
    worker: Option<Worker>,
    queued: HashSet<String>,
    pending_installs: HashSet<String>,
}

pub(super) fn show(owner: HWND, executable: &Path, entries: &[Entry]) -> io::Result<bool> {
    let pending_installs = package::pending_installs(executable)?
        .into_iter()
        .map(|name| name.to_lowercase())
        .collect();
    let view = RefCell::new(View {
        executable,
        entries,
        installed: entries
            .iter()
            .filter_map(|entry| {
                entry
                    .path
                    .parent()?
                    .file_name()?
                    .to_str()
                    .map(str::to_lowercase)
            })
            .collect(),
        catalog: None,
        visible: Vec::new(),
        worker: None,
        queued: HashSet::new(),
        pending_installs,
    });
    let template = dialog_template();
    let result = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            template.as_ptr().cast(),
            owner,
            Some(dialog_proc),
            (&raw const view) as LPARAM,
        )
    };
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(result == IDRETRY as isize)
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, lparam as _) };
        crate::dark_mode::style_dialog(window);
        send(window, SEARCH, EM_SETLIMITTEXT, MAX_SEARCH, 0);
        for (control, labels) in [
            (
                SEARCH_FIELD,
                ["Name and description", "Name", "Description"],
            ),
            (INSTALLED, ["All plugins", "Installed", "Not installed"]),
        ] {
            for label in labels {
                let label = wide(label);
                send(window, control, CB_ADDSTRING, 0, label.as_ptr() as LPARAM);
            }
            send(window, control, CB_SETCURSEL, 0, 0);
        }
        let state = unsafe { &*(lparam as *const RefCell<View<'_>>) };
        state.borrow().update_actions(window);
        return 1;
    }
    if message != WM_COMMAND && message != WM_TIMER && message != WM_CLOSE {
        return 0;
    }
    let state = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const RefCell<View<'_>>;
    let Some(state) = (unsafe { state.as_ref() }) else {
        return 0;
    };
    let Ok(mut view) = state.try_borrow_mut() else {
        return 0;
    };
    if message == WM_TIMER {
        view.poll(window);
        return 1;
    }
    if message == WM_CLOSE || wparam as u16 == IDCANCEL as u16 {
        if let Some(worker) = &view.worker {
            worker.cancel.store(true, Ordering::Relaxed);
            set_text(window, STATUS, "Canceling the operation…");
        } else {
            unsafe { EndDialog(window, IDCANCEL as isize) };
        }
        return 1;
    }
    if unsafe { InSendMessageEx(null_mut()) } != ISMEX_NOSEND {
        return 0;
    }
    let notification = (wparam >> 16) as u32;
    match i32::from(wparam as u16) {
        OPEN if view.worker.is_none() => {
            let result = choose_file(
                window,
                w!("Plugin catalog (*.json;*.dll)\0*.json;*.dll\0"),
                w!("Open local plugin catalog"),
            )
            .and_then(|path| {
                path.map(|path| Catalog::load(path, &view.installed))
                    .transpose()
            });
            match result {
                Ok(Some(catalog)) => {
                    view.catalog = Some(catalog);
                    view.visible.clear();
                    view.render(window);
                }
                Ok(None) => {}
                Err(error) => show_error(window, error),
            }
        }
        OFFICIAL if view.worker.is_none() => {
            let installed = view.installed.clone();
            if let Err(error) = view.start(
                window,
                "Downloading the official catalog…",
                move |cancel| Catalog::download(&installed, cancel).map(Task::Catalog),
            ) {
                show_error(window, error);
            }
        }
        INSTALL | LOCAL_ZIP if view.worker.is_none() => {
            if let Err(error) = view.queue(window, wparam as u16 == LOCAL_ZIP as u16) {
                show_error(window, error);
            }
        }
        CANCEL_INSTALL if view.worker.is_none() => {
            if let Some((plugin, _)) = view.entry(window)
                && (view.queued.contains(&plugin.folder)
                    || view.pending_installs.contains(&plugin.folder))
                && confirm(window, "Cancel this pending plugin installation?")
            {
                let stem = plugin.metadata.folder_name.clone();
                let folder = plugin.folder.clone();
                match package::cancel_install(view.executable, &stem) {
                    Ok(()) => {
                        view.pending_installs.remove(&folder);
                        view.queued.remove(&folder);
                        view.render(window);
                    }
                    Err(error) => show_error(window, error),
                }
            }
        }
        RESTART if view.worker.is_none() && view.can_restart() => {
            if confirm(
                window,
                "Restart notex now to apply the pending plugin changes?",
            ) {
                unsafe { EndDialog(window, IDRETRY as isize) };
            }
        }
        SEARCH if notification == EN_CHANGE => view.render(window),
        SEARCH_FIELD | INSTALLED if notification == CBN_SELCHANGE => view.render(window),
        LIST if notification == LBN_SELCHANGE => view.details(window),
        _ => return 0,
    }
    1
}

impl View<'_> {
    fn selected(&self, window: HWND) -> Option<usize> {
        let index = usize::try_from(send(window, LIST, LB_GETCURSEL, 0, 0)).ok()?;
        self.visible.get(index).copied()
    }

    fn render(&mut self, window: HWND) {
        let Some(catalog) = &self.catalog else { return };
        let selected = self.selected(window);
        let mut buffer = [0u16; MAX_SEARCH + 1];
        let length =
            unsafe { GetDlgItemTextW(window, SEARCH, buffer.as_mut_ptr(), buffer.len() as i32) }
                as usize;
        let term = String::from_utf16_lossy(&buffer[..length])
            .trim()
            .to_lowercase();
        let field = send(window, SEARCH_FIELD, CB_GETCURSEL, 0, 0) as usize;
        let installed = send(window, INSTALLED, CB_GETCURSEL, 0, 0) as usize;
        send(window, LIST, WM_SETREDRAW, 0, 0);
        send(window, LIST, LB_RESETCONTENT, 0, 0);
        self.visible.clear();
        for (index, entry) in catalog.entries.iter().enumerate() {
            if !entry.matches(&term, field, installed) {
                continue;
            }
            let status = if entry.installed {
                "Installed"
            } else {
                "Not installed"
            };
            let row = wide(
                format!(
                    "{}    {}    {status}",
                    entry.metadata.display_name, entry.metadata.version
                )
                .replace(['\r', '\n', '\t'], " "),
            );
            if send(window, LIST, LB_ADDSTRING, 0, row.as_ptr() as LPARAM) >= 0 {
                self.visible.push(index);
            }
        }
        if !self.visible.is_empty() {
            let row = selected
                .and_then(|selected| self.visible.iter().position(|&index| index == selected))
                .unwrap_or(0);
            send(window, LIST, LB_SETCURSEL, row, 0);
        }
        send(window, LIST, WM_SETREDRAW, 1, 0);
        unsafe {
            windows_sys::Win32::Graphics::Gdi::InvalidateRect(GetDlgItem(window, LIST), null(), 1)
        };
        let filename = catalog
            .source
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let mut status = format!(
            "{filename}  •  Catalog {}  •  {} of {} plugins",
            catalog.version,
            self.visible.len(),
            catalog.entries.len(),
        );
        if catalog.skipped != 0 {
            status.push_str(&format!("  •  {} skipped", catalog.skipped));
        }
        set_text(window, STATUS, &status);
        self.details(window);
    }

    fn details(&self, window: HWND) {
        let details = self
            .selected(window)
            .and_then(|index| Some(self.catalog.as_ref()?.entries.get(index)?.details()))
            .unwrap_or_default();
        set_text(window, DETAILS, &details);
        self.update_actions(window);
    }

    fn entry(&self, window: HWND) -> Option<(&CatalogEntry, Option<&Entry>)> {
        let plugin = self.catalog.as_ref()?.entries.get(self.selected(window)?)?;
        let installed = self.entries.iter().find(|entry| {
            entry
                .path
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|name| name.eq_ignore_ascii_case(&plugin.metadata.folder_name))
        });
        Some((plugin, installed))
    }

    fn update_actions(&self, window: HWND) {
        let running = self.worker.is_some();
        let selected = self.entry(window);
        let active = selected.is_some_and(|(plugin, installed)| {
            !self.queued.contains(&plugin.folder)
                && !self.pending_installs.contains(&plugin.folder)
                && package::valid_digest(&plugin.metadata.id)
                && super::valid_module_name(OsStr::new(&plugin.metadata.folder_name))
                && installed.is_none_or(|entry| !entry.pending && !entry.update)
        }) && !running;
        let update = selected.is_some_and(|(_, installed)| installed.is_some());
        set_text(
            window,
            INSTALL,
            if update {
                "Download Update…"
            } else {
                "Download and Install…"
            },
        );
        for (id, enabled) in [
            (OPEN, !running),
            (OFFICIAL, !running),
            (
                INSTALL,
                active
                    && selected.is_some_and(|(plugin, _)| {
                        plugin.metadata.repository.starts_with("https://")
                    }),
            ),
            (LOCAL_ZIP, active),
            (RESTART, !running && self.can_restart()),
            (
                CANCEL_INSTALL,
                !running
                    && selected.is_some_and(|(plugin, installed)| {
                        installed.is_none()
                            && (self.queued.contains(&plugin.folder)
                                || self.pending_installs.contains(&plugin.folder))
                    }),
            ),
        ] {
            unsafe {
                EnableWindow(GetDlgItem(window, id), i32::from(enabled));
            }
        }
        set_text(
            window,
            IDCANCEL,
            if running { "Cancel Task" } else { "Close" },
        );
    }

    fn can_restart(&self) -> bool {
        !self.queued.is_empty()
            || !self.pending_installs.is_empty()
            || self
                .entries
                .iter()
                .any(|entry| entry.pending || entry.update)
    }

    fn queue(&mut self, window: HWND, local: bool) -> io::Result<()> {
        let Some((plugin, installed)) = self.entry(window) else {
            return Ok(());
        };
        let metadata = &plugin.metadata;
        if self.queued.contains(&plugin.folder)
            || self.pending_installs.contains(&plugin.folder)
            || !package::valid_digest(&metadata.id)
            || !super::valid_module_name(OsStr::new(&metadata.folder_name))
            || installed.is_some_and(|entry| entry.pending || entry.update)
        {
            return Ok(());
        }
        if let Some(installed) = installed
            && let Some(version) = dll_version(&installed.path)
            && let Some(available) = version_number(&metadata.version)
            && let Some(current) = version_number(&version)
            && available <= current
        {
            return Err(invalid(
                "The selected plugin version is already installed or older",
            ));
        }
        let path = if local {
            let Some(path) = choose_file(
                window,
                w!("Plugin Packages (*.zip)\0*.zip\0"),
                w!("Choose the catalog plugin package"),
            )?
            else {
                return Ok(());
            };
            Some(path)
        } else {
            None
        };
        let source = path.as_ref().map_or_else(
            || metadata.repository.clone(),
            |path| path.display().to_string(),
        );
        let kind = if installed.is_some() {
            "Update"
        } else {
            "Install"
        };
        let warning = format!(
            "{kind} {} {} from this source?\n\n{source}\n\nThe catalog SHA-256 verifies the downloaded ZIP. Only use a catalog and publisher you trust. Plugin code can access your files after it is enabled and loaded.",
            metadata.display_name, metadata.version,
        );
        if !confirm(window, &warning) {
            return Ok(());
        }
        let repository = metadata.repository.clone();
        let stem = metadata.folder_name.clone();
        let digest = metadata.id.clone();
        let installed = installed.cloned();
        let executable = self.executable.to_owned();
        let folder = plugin.folder.clone();
        self.start(
            window,
            "Verifying and staging the plugin package…",
            move |cancel| {
                if let Some(path) = path {
                    let file = open_plain_path(&path, false)?;
                    package::queue(
                        &executable,
                        &stem,
                        &digest,
                        file,
                        installed.as_ref(),
                        cancel,
                    )?;
                } else {
                    let download = Response::get(&repository, true, cancel)?;
                    package::queue(
                        &executable,
                        &stem,
                        &digest,
                        download,
                        installed.as_ref(),
                        cancel,
                    )?;
                }
                Ok(Task::Queued(folder))
            },
        )
    }

    fn start(
        &mut self,
        window: HWND,
        message: &str,
        run: impl FnOnce(&AtomicBool) -> io::Result<Task> + Send + 'static,
    ) -> io::Result<()> {
        if unsafe { SetTimer(window, WORKER_TIMER, 100, None) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&cancel);
        match thread::Builder::new()
            .name(String::from("notex-plugin-admin"))
            .spawn(move || run(&flag))
        {
            Ok(task) => {
                self.worker = Some(Worker { task, cancel });
                set_text(window, STATUS, message);
                self.update_actions(window);
                Ok(())
            }
            Err(error) => {
                unsafe {
                    KillTimer(window, WORKER_TIMER);
                }
                Err(error)
            }
        }
    }

    fn poll(&mut self, window: HWND) {
        if !self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.task.is_finished())
        {
            return;
        }
        unsafe {
            KillTimer(window, WORKER_TIMER);
        }
        let worker = self.worker.take().expect("finished catalog worker");
        let canceled = worker.cancel.load(Ordering::Relaxed);
        let result = worker.task.join().unwrap_or_else(|_| {
            Err(io::Error::other(
                "Plugin package worker stopped unexpectedly",
            ))
        });
        match result {
            Ok(Task::Catalog(catalog)) => {
                self.catalog = Some(catalog);
                self.visible.clear();
                self.render(window);
            }
            Ok(Task::Queued(folder)) => {
                self.queued.insert(folder);
                self.render(window);
                set_text(
                    window,
                    STATUS,
                    "Plugin change scheduled. Restart to apply it.",
                );
            }
            Err(_) if canceled => set_text(window, STATUS, "Plugin operation canceled."),
            Err(error) => {
                set_text(window, STATUS, "The plugin operation failed.");
                show_error(window, error);
            }
        }
        self.update_actions(window);
    }
}

fn version_number(value: &str) -> Option<[u32; 4]> {
    let mut numbers = [0; 4];
    for (index, number) in value.split('.').enumerate() {
        *numbers.get_mut(index)? = number.parse().ok()?;
    }
    Some(numbers)
}

fn send(window: HWND, id: i32, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { SendMessageW(GetDlgItem(window, id), message, wparam, lparam) }
}

fn set_text(window: HWND, id: i32, text: &str) {
    let text = wide(text);
    unsafe { SetDlgItemTextW(window, id, text.as_ptr()) };
}

pub(super) fn show_error(owner: HWND, error: io::Error) {
    let message = wide(format!("Could not read the plugin catalog.\n\n{error}"));
    unsafe {
        crate::confirmation::message_box(
            owner,
            message.as_ptr(),
            w!("Plugin Catalog"),
            MB_OK | MB_ICONERROR,
        )
    };
}

fn dialog_template() -> Vec<u32> {
    let visible = WS_CHILD | WS_VISIBLE;
    let input = visible | WS_TABSTOP;
    make_dialog_template(
        "Plugin Catalog",
        [387, 257],
        &[
            (input, [8, 8, 78, 14], OPEN as u16, 0x80, "&Open Catalog…"),
            (visible, [94, 10, 33, 12], u16::MAX, 0x82, "&Search"),
            (
                input | WS_BORDER | ES_AUTOHSCROLL as u32,
                [130, 8, 249, 14],
                SEARCH as u16,
                0x81,
                "",
            ),
            (
                input | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
                [130, 27, 125, 80],
                SEARCH_FIELD as u16,
                0x85,
                "",
            ),
            (
                input | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
                [261, 27, 118, 80],
                INSTALLED as u16,
                0x85,
                "",
            ),
            (
                input | WS_BORDER | WS_VSCROLL | LBS_NOTIFY as u32,
                [8, 48, 371, 96],
                LIST as u16,
                0x83,
                "",
            ),
            (
                input
                    | WS_BORDER
                    | WS_VSCROLL
                    | (ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY) as u32,
                [8, 148, 371, 53],
                DETAILS as u16,
                0x81,
                "",
            ),
            (
                visible,
                [8, 204, 371, 11],
                STATUS as u16,
                0x82,
                "Choose a local JSON or DLL catalog to begin.",
            ),
            (
                input,
                [8, 219, 100, 14],
                OFFICIAL as u16,
                0x80,
                "Open Official Catalog",
            ),
            (
                input | WS_DISABLED,
                [115, 219, 112, 14],
                INSTALL as u16,
                0x80,
                "Download and Install…",
            ),
            (
                input | WS_DISABLED,
                [235, 219, 88, 14],
                LOCAL_ZIP as u16,
                0x80,
                "Use Local ZIP…",
            ),
            (
                input | WS_DISABLED,
                [8, 237, 100, 14],
                CANCEL_INSTALL as u16,
                0x80,
                "Cancel Pending Install",
            ),
            (
                input | WS_DISABLED,
                [235, 237, 88, 14],
                RESTART as u16,
                0x80,
                "Restart Now…",
            ),
            (
                input | BS_DEFPUSHBUTTON as u32,
                [325, 237, 54, 14],
                IDCANCEL as u16,
                0x80,
                "Close",
            ),
        ],
    )
}
