use std::{
    cell::Cell,
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    ffi::{OsStr, OsString},
    fs::{self, Metadata},
    io,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::MetadataExt,
    },
    path::{Component, Path, PathBuf},
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND, POINT, RECT, RPC_E_CHANGED_MODE},
    Globalization::{CSTR_EQUAL, CSTR_GREATER_THAN, CSTR_LESS_THAN, CompareStringOrdinal},
    Graphics::Gdi::{ClientToScreen, ScreenToClient},
    Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT,
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize},
    UI::{
        Controls::*,
        Shell::{
            BIF_EDITBOX, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW, GPFIDL_DEFAULT,
            SHBrowseForFolderW, SHGetPathFromIDListEx,
        },
        WindowsAndMessaging::*,
    },
};

const MAX_TRACKED_DIRECTORIES: usize = 64;
const MAX_EXPAND_DIRECTORIES: usize = 4096;
const MAX_RESTORED_ROOTS: usize = 64;
#[path = "workspace_path_policy.rs"]
mod path_policy;

fn allow_links() -> bool {
    crate::preferences::extra::with_current(|settings| settings.workspace_symlinks)
}

#[derive(Default)]
struct LegacyWorkspace {
    roots: Vec<(PathBuf, Vec<PathBuf>)>,
    selected: Option<PathBuf>,
    visible: bool,
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct DirectoryStamp {
    created: u64,
    modified: u64,
}

impl DirectoryStamp {
    fn read(path: &Path) -> Option<Self> {
        let local = crate::session_xml::local_absolute(path, None).ok()?;
        let (_, metadata) = path_policy::metadata(&local, allow_links()).ok()?;
        metadata.is_dir().then_some(Self {
            created: metadata.creation_time(),
            modified: metadata.last_write_time(),
        })
    }
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Kind {
    Directory,
    File,
    Link,
}

pub enum ContextTarget {
    Background,
    Root,
    Directory,
    File,
    Link,
}

struct Node {
    path: PathBuf,
    root: HTREEITEM,
    kind: Kind,
    children: Option<Vec<HTREEITEM>>,
}

/// A lazy native folder tree. The parent window owns the control HWND.
pub struct Workspace {
    tree: HWND,
    icons: Cell<HIMAGELIST>,
    roots: Vec<PathBuf>,
    root_items: Vec<HTREEITEM>,
    nodes: BTreeMap<HTREEITEM, Node>,
    directory_stamps: BTreeMap<HTREEITEM, Option<DirectoryStamp>>,
    virtual_items: crate::workspace_virtual::VirtualItems,
    links_enabled: bool,
}

impl Workspace {
    pub fn create(parent: HWND, instance: HINSTANCE) -> io::Result<Self> {
        let classes = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_TREEVIEW_CLASSES,
        };
        if unsafe { InitCommonControlsEx(&classes) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let style = TVS_HASBUTTONS
            | TVS_LINESATROOT
            | TVS_SHOWSELALWAYS
            | TVS_FULLROWSELECT
            | TVS_NOHSCROLL;
        let tree = unsafe {
            CreateWindowExW(
                0,
                WC_TREEVIEWW,
                windows_sys::w!("Folder as Workspace"),
                WS_CHILD | WS_TABSTOP | WS_CLIPSIBLINGS | style,
                0,
                0,
                0,
                0,
                parent,
                null_mut(),
                instance,
                null(),
            )
        };
        if tree.is_null() {
            return Err(io::Error::last_os_error());
        }
        let virtual_items = match crate::workspace_virtual::VirtualItems::create(tree) {
            Ok(items) => items,
            Err(error) => {
                unsafe { DestroyWindow(tree) };
                return Err(error);
            }
        };
        Ok(Self {
            tree,
            icons: Cell::new(0),
            roots: Vec::new(),
            root_items: Vec::new(),
            nodes: BTreeMap::new(),
            directory_stamps: BTreeMap::new(),
            virtual_items,
            links_enabled: allow_links(),
        })
    }

    pub fn hwnd(&self) -> HWND {
        self.tree
    }

    pub fn virtual_context_menu(&self, point: Option<POINT>) -> io::Result<bool> {
        self.virtual_items.context_menu(point)
    }

    pub fn virtual_notification(&self, code: u32, lparam: isize) -> io::Result<bool> {
        self.virtual_items.notification(code, lparam)
    }

    pub fn virtual_owns_selection(&self) -> bool {
        self.virtual_items.owns_selection()
    }

    pub fn appearance(&self, palette: crate::workbench::Palette, dpi: u32) {
        use crate::{dpi::scale, svg_icons};

        self.send(TVM_SETBKCOLOR, 0, palette.sidebar as isize);
        self.send(TVM_SETTEXTCOLOR, 0, palette.text as isize);
        self.send(TVM_SETITEMHEIGHT, scale(22, dpi) as usize, 0);
        self.send(TVM_SETINDENT, scale(16, dpi) as usize, 0);

        let size = scale(15, dpi).max(1);
        let color = crate::workbench::rgb(palette.muted);
        let icons = unsafe { ImageList_Create(size, size, ILC_COLOR32, 2, 0) };
        if icons == 0 {
            return;
        }
        for name in ["file", "open"] {
            let icon = svg_icons::icon(name, size, color, 1.6);
            if !icon.is_some_and(|icon| unsafe { ImageList_ReplaceIcon(icons, -1, icon.0) >= 0 }) {
                unsafe { ImageList_Destroy(icons) };
                return;
            }
        }
        self.send(TVM_SETIMAGELIST, TVSIL_NORMAL as usize, icons as isize);
        let previous = self.icons.replace(icons);
        if previous != 0 {
            unsafe { ImageList_Destroy(previous) };
        }
    }

    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    pub fn restore_profile_defaults(&mut self, profile: &Path) -> io::Result<bool> {
        if !self.roots.is_empty() {
            return Ok(false);
        }
        let config = crate::shortcuts_xml::read_profile(profile, "config.xml", |root| {
            let Some(browser) = root.children("FileBrowser").next() else {
                return Ok(LegacyWorkspace::default());
            };
            let local_path =
                |value: &str| crate::session_xml::local_absolute(Path::new(value), None).ok();
            let mut expanded_limit = crate::session::MAX_WORKSPACE_EXPANSIONS;
            let mut roots = Vec::new();
            for entry in browser.children("root").take(MAX_RESTORED_ROOTS) {
                let Some(path) = entry
                    .attribute("foldername")?
                    .as_deref()
                    .and_then(local_path)
                else {
                    continue;
                };
                let mut expanded = Vec::new();
                for node in entry.children("expanded").take(expanded_limit) {
                    if let Some(expansion) = node.attribute("path")?.as_deref().and_then(local_path)
                        && relative_parts(&path, &expansion).is_some_and(|parts| parts.len() <= 32)
                    {
                        expanded.push(expansion);
                        expanded_limit -= 1;
                    }
                }
                expanded.sort_unstable_by_key(|path| path.components().count());
                roots.push((path, expanded));
            }
            // A populated FileBrowser config is the original persisted workspace.
            Ok(LegacyWorkspace {
                roots,
                selected: browser
                    .attribute("latestSelectedItem")?
                    .as_deref()
                    .and_then(local_path),
                visible: true,
            })
        })?;
        for (root, expanded) in config.roots {
            if path_policy::metadata(&root, allow_links())
                .ok()
                .is_some_and(|(_, metadata)| metadata.is_dir())
                && self.add_root(root.clone())?
            {
                for path in expanded {
                    // Files can disappear between parsing and populating the tree.
                    let _ = self.restore_expansion(&root, &path);
                }
            }
        }
        if let Some(path) = config.selected
            && path_policy::metadata(&path, allow_links())
                .ok()
                .is_some()
        {
            let _ = self.reveal(&path);
        }
        Ok(config.visible && !self.roots.is_empty())
    }

    pub fn expanded_folders(&self, limit: usize) -> Vec<Vec<&Path>> {
        let mut expanded = vec![Vec::new(); self.root_items.len()];
        for (_, node) in self
            .nodes
            .iter()
            .filter(|&(&item, node)| node.kind == Kind::Directory && self.is_expanded(item))
            .take(limit)
        {
            if let Some(index) = self.root_items.iter().position(|&root| root == node.root) {
                expanded[index].push(node.path.as_path());
            }
        }
        for root in &mut expanded {
            root.sort_by(|left, right| {
                left.components()
                    .count()
                    .cmp(&right.components().count())
                    .then_with(|| left.cmp(right))
            });
        }
        expanded
    }

    pub fn restore_expansion(&mut self, root: &Path, path: &Path) -> io::Result<()> {
        let Some(index) = self
            .roots
            .iter()
            .position(|candidate| same_name(candidate.as_os_str(), root.as_os_str()))
        else {
            return Ok(());
        };
        let Some(parts) = relative_parts(root, path).filter(|parts| parts.len() <= 32) else {
            return Ok(());
        };
        let checked = crate::session_xml::local_absolute(path, None)?;
        if !path_policy::metadata(&checked, allow_links())?.1.is_dir()
        {
            return Ok(());
        }
        self.expand_restored(self.root_items[index], parts)
    }

    fn expand_restored(&mut self, root: HTREEITEM, parts: Vec<OsString>) -> io::Result<()> {
        if let Some(item) = self.find_item_parts(root, parts, false)?
            && self
                .nodes
                .get(&item)
                .is_some_and(|node| node.kind == Kind::Directory)
        {
            self.expand_item(item)?;
            self.send(TVM_EXPAND, TVE_EXPAND as usize, item);
        }
        Ok(())
    }

    pub fn pick_folder(owner: HWND) -> io::Result<Option<PathBuf>> {
        Self::pick_folder_with_title(owner, "Select a folder to add to the NoteX workspace")
    }

    pub fn pick_folder_with_title(owner: HWND, title: &str) -> io::Result<Option<PathBuf>> {
        let initialized = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) };
        let flags = if initialized >= 0 {
            BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | BIF_EDITBOX
        } else if initialized == RPC_E_CHANGED_MODE {
            // The older picker can run when a caller has already initialized MTA COM.
            BIF_RETURNONLYFSDIRS
        } else {
            return Err(io::Error::other(format!(
                "Could not initialize the folder picker (0x{:08X})",
                initialized as u32
            )));
        };
        struct ComApartment(bool);
        impl Drop for ComApartment {
            fn drop(&mut self) {
                if self.0 {
                    unsafe { CoUninitialize() };
                }
            }
        }
        let _apartment = ComApartment(initialized >= 0);
        let mut display_name = [0u16; 260];
        let title: Vec<_> = crate::ui_text::tr(title).encode_utf16().chain([0]).collect();
        let info = BROWSEINFOW {
            hwndOwner: owner,
            pszDisplayName: display_name.as_mut_ptr(),
            lpszTitle: title.as_ptr(),
            ulFlags: flags,
            ..Default::default()
        };
        let item = unsafe { SHBrowseForFolderW(&info) };
        if item.is_null() {
            return Ok(None);
        }
        let mut path = vec![0u16; 32_768];
        let result = unsafe {
            let result =
                SHGetPathFromIDListEx(item, path.as_mut_ptr(), path.len() as u32, GPFIDL_DEFAULT);
            CoTaskMemFree(item.cast());
            result
        };
        if result == 0 {
            return Err(io::Error::other(
                "The selected folder has no filesystem path",
            ));
        }
        let length = path
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(path.len());
        Ok(Some(OsString::from_wide(&path[..length]).into()))
    }

    pub fn add_root(&mut self, path: PathBuf) -> io::Result<bool> {
        let path = std::path::absolute(path)?;
        if let Some(index) = self
            .roots
            .iter()
            .position(|root| same_name(root.as_os_str(), path.as_os_str()))
        {
            self.select(self.root_items[index]);
            return Ok(false);
        }
        require_directory(&path)?;
        // Keep physical roots in their existing order, ahead of logical entries.
        let after = self.root_items.last().copied().unwrap_or(TVI_FIRST);
        let item = self.insert_root(&path, after)?;
        self.roots.push(path);
        self.root_items.push(item);
        self.select(item);
        Ok(true)
    }

    pub fn remove_selected_root(&mut self) -> bool {
        let item = self.selected_item();
        let Some(index) = self.root_items.iter().position(|root| *root == item) else {
            return false;
        };
        if self.send(TVM_DELETEITEM, 0, item) == 0 {
            return false;
        }
        self.roots.remove(index);
        self.root_items.remove(index);
        self.nodes.retain(|_, node| node.root != item);
        self.directory_stamps
            .retain(|item, _| self.nodes.contains_key(item));
        true
    }

    pub fn move_selected_root(&mut self, direction: isize) -> io::Result<bool> {
        let selected = self.selected_item();
        let Some(index) = self.root_items.iter().position(|&item| item == selected) else { return Ok(false) };
        let Some(next) = index.checked_add_signed(direction).filter(|&next| next < self.roots.len()) else { return Ok(false) };
        self.root_items.swap(index, next);
        let sort = TVSORTCB {
            hParent: TVI_ROOT,
            lpfnCompare: Some(compare_roots),
            lParam: (&raw const self.root_items) as isize,
        };
        if self.send(TVM_SORTCHILDRENCB, 0, &raw const sort as isize) == 0 {
            self.root_items.swap(index, next);
            return Err(io::Error::other("Could not reorder workspace roots"));
        }
        self.roots.swap(index, next);
        self.select(selected);
        Ok(true)
    }

    pub fn remove_all_roots(&mut self) -> bool {
        let mut changed = false;
        for index in (0..self.root_items.len()).rev() {
            let root = self.root_items[index];
            if self.send(TVM_DELETEITEM, 0, root) != 0 {
                self.root_items.remove(index);
                self.roots.remove(index);
                self.nodes.retain(|_, node| node.root != root);
                self.directory_stamps.retain(|item, _| self.nodes.contains_key(item));
                changed = true;
            }
        }
        changed
    }

    pub fn refresh_changed(&mut self) {
        if self.links_enabled != allow_links() {
            self.links_enabled = allow_links();
            let _ = self.refresh_roots(None);
            return;
        }
        let mut changed = BTreeSet::new();
        self.directory_stamps.retain(|item, previous| {
            let Some(node) = self.nodes.get(item) else {
                return false;
            };
            let current = DirectoryStamp::read(&node.path);
            if current != *previous {
                changed.insert(node.root);
            }
            *previous = current;
            true
        });
        if changed.is_empty() {
            return;
        }
        let valid: BTreeSet<_> = changed
            .iter()
            .copied()
            .filter(|root| {
                self.nodes
                    .get(root)
                    .and_then(|node| DirectoryStamp::read(&node.path))
                    .is_some()
            })
            .collect();
        if valid.len() != changed.len() {
            self.directory_stamps.retain(|item, _| {
                self.nodes.get(item).is_some_and(|node| {
                    *item == node.root
                        || !changed.contains(&node.root)
                        || valid.contains(&node.root)
                })
            });
        }
        if !valid.is_empty() {
            let _ = self.refresh_roots(Some(&valid));
        }
    }

    pub fn refresh(&mut self) -> io::Result<()> {
        self.refresh_roots(None)
    }

    pub fn collapse_all(&self) {
        let mut entries: Vec<_> = self
            .nodes
            .iter()
            .filter(|&(&item, node)| node.kind == Kind::Directory && self.is_expanded(item))
            .collect();
        entries.sort_unstable_by_key(|(_, node)| std::cmp::Reverse(node.path.components().count()));
        for (&item, _) in entries {
            self.send(TVM_EXPAND, TVE_COLLAPSE as usize, item);
        }
    }

    pub fn expand_all(&mut self) -> io::Result<()> {
        let mut pending: Vec<_> = self
            .root_items
            .iter()
            .rev()
            .map(|&item| (item, 0))
            .collect();
        let mut expanded = 0;
        let mut first_error = None;
        while let Some((item, depth)) = pending.pop() {
            if expanded == MAX_EXPAND_DIRECTORIES || depth == 32 {
                return Err(io::Error::other(
                    "Workspace expansion reached its folder or depth limit",
                ));
            }
            if let Err(error) = self.expand_item(item) {
                first_error.get_or_insert(error);
                continue;
            }
            self.send(TVM_EXPAND, TVE_EXPAND as usize, item);
            expanded += 1;
            if let Some(children) = self
                .nodes
                .get(&item)
                .and_then(|node| node.children.as_ref())
            {
                pending.extend(children.iter().rev().filter_map(|&child| {
                    (self.nodes[&child].kind == Kind::Directory).then_some((child, depth + 1))
                }));
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    fn refresh_roots(&mut self, changed: Option<&BTreeSet<HTREEITEM>>) -> io::Result<()> {
        let included = |item| changed.is_none_or(|changed| changed.contains(&item));
        let selected = self.nodes.get(&self.selected_item()).and_then(|node| {
            if !included(node.root) {
                return None;
            }
            let index = self.root_items.iter().position(|&root| root == node.root)?;
            Some((index, relative_parts(&self.roots[index], &node.path)?))
        });
        let mut expanded: Vec<Vec<_>> = self
            .expanded_folders(usize::MAX)
            .into_iter()
            .zip(&self.roots)
            .map(|(paths, root)| {
                paths
                    .into_iter()
                    .filter_map(|path| relative_parts(root, path))
                    .collect()
            })
            .collect();

        // Add the new roots before removing the old tree, so insertion errors
        // leave the existing workspace usable and keep the persisted roots.
        let mut replacement = Vec::new();
        for index in 0..self.roots.len() {
            let old = self.root_items[index];
            if !included(old) {
                continue;
            }
            let path = self.roots[index].clone();
            match self.insert_root(&path, old) {
                Ok(root) => replacement.push((index, root)),
                Err(error) => {
                    for (_, root) in replacement {
                        self.send(TVM_DELETEITEM, 0, root);
                        self.nodes.remove(&root);
                        self.directory_stamps.remove(&root);
                    }
                    return Err(error);
                }
            }
        }
        for &(index, root) in &replacement {
            let old = std::mem::replace(&mut self.root_items[index], root);
            self.send(TVM_DELETEITEM, 0, old);
        }
        self.nodes
            .retain(|_, node| self.root_items.contains(&node.root));
        self.directory_stamps
            .retain(|item, _| self.nodes.contains_key(item));

        let mut first_error = None;
        for (index, root) in replacement {
            for parts in std::mem::take(&mut expanded[index]) {
                if let Err(error) = self.expand_restored(root, parts) {
                    first_error.get_or_insert(error);
                }
            }
        }
        if let Some((index, parts)) = selected {
            match self.find_item_parts(self.root_items[index], parts, false) {
                Ok(Some(item)) => self.select(item),
                Ok(None) => {}
                Err(error) => {
                    first_error.get_or_insert(error);
                }
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    pub fn reveal(&mut self, path: &Path) -> io::Result<bool> {
        let path = std::path::absolute(path)?;
        let Some(item) = self.find_item(&path)? else {
            return Ok(false);
        };
        self.select(item);
        Ok(true)
    }

    pub fn selected_file(&self) -> io::Result<Option<PathBuf>> {
        if self.virtual_items.owns_selection() {
            return self.virtual_items.selected_file().map(|path| {
                crate::session_xml::existing_local_file(&path).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::NotFound, "The referenced local file is unavailable")
                })
            }).transpose();
        }
        self.selected_ordinary(Kind::File)
    }

    pub fn toggle_selected_directory(&mut self) -> io::Result<bool> {
        if self.virtual_items.toggle_selected_group() {
            return Ok(true);
        }
        let item = self.selected_item();
        if !self
            .nodes
            .get(&item)
            .is_some_and(|node| node.kind == Kind::Directory)
        {
            return Ok(false);
        }
        if !self.is_expanded(item) {
            self.expand_item(item)?;
        }
        Ok(self.send(TVM_EXPAND, TVE_TOGGLE as usize, item) != 0)
    }

    pub fn selected_directory(&self) -> io::Result<Option<PathBuf>> {
        self.selected_ordinary(Kind::Directory)
    }

    pub fn selected_path(&self) -> Option<&Path> {
        self.nodes
            .get(&self.selected_item())
            .map(|node| node.path.as_path())
    }

    fn selected_ordinary(&self, kind: Kind) -> io::Result<Option<PathBuf>> {
        let Some(node) = self
            .nodes
            .get(&self.selected_item())
            .filter(|node| node.kind == kind)
        else {
            return Ok(None);
        };
        self.check_ancestors(node)?;
        let (resolved, metadata) = path_policy::metadata(&node.path, allow_links())?;
        Ok((classify(&metadata) == kind).then_some(resolved))
    }

    pub fn context_target(&self, point: Option<POINT>) -> io::Result<(POINT, ContextTarget)> {
        let (point, item) = if let Some(point) = point {
            let mut hit = TVHITTESTINFO {
                pt: point,
                ..Default::default()
            };
            if unsafe { ScreenToClient(self.tree, &mut hit.pt) } == 0 {
                return Err(io::Error::last_os_error());
            }
            let item = self.send(TVM_HITTEST, 0, (&raw mut hit) as isize);
            if item != 0 {
                self.select(item);
            }
            (point, item)
        } else {
            let item = self.selected_item();
            let mut bounds = RECT::default();
            // TreeView uses the beginning of the rectangle for the item handle.
            unsafe { (&raw mut bounds).cast::<HTREEITEM>().write_unaligned(item) };
            let mut point =
                if item != 0 && self.send(TVM_GETITEMRECT, 1, (&raw mut bounds) as isize) != 0 {
                    POINT {
                        x: bounds.left,
                        y: bounds.bottom,
                    }
                } else {
                    POINT { x: 8, y: 8 }
                };
            if unsafe { ClientToScreen(self.tree, &mut point) } == 0 {
                return Err(io::Error::last_os_error());
            }
            (point, item)
        };
        let target = match self.nodes.get(&item) {
            None => ContextTarget::Background,
            Some(node) if node.root == item => ContextTarget::Root,
            Some(node) => match node.kind {
                Kind::Directory => ContextTarget::Directory,
                Kind::File => ContextTarget::File,
                Kind::Link => ContextTarget::Link,
            },
        };
        Ok((point, target))
    }

    pub fn expand_item(&mut self, item: HTREEITEM) -> io::Result<()> {
        let Some(node) = self
            .nodes
            .get(&item)
            .filter(|node| node.kind == Kind::Directory)
        else {
            return Ok(());
        };
        let ancestors = self.checked_directories(node, true)?;
        if node.children.is_some() {
            return Ok(());
        }
        let stamp = (self.directory_stamps.len() < MAX_TRACKED_DIRECTORIES)
            .then(|| DirectoryStamp::read(&node.path))
            .flatten();
        let root = node.root;
        let mut entries = Vec::new();
        for entry in fs::read_dir(&node.path)? {
            let entry = entry?;
            let metadata = match fs::symlink_metadata(entry.path()) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            };
            let mut kind = classify(&metadata);
            if allow_links() {
                kind = match path_policy::metadata(&entry.path(), true) {
                    Ok((resolved, info)) if info.is_dir() => {
                        if ancestors.len() < path_policy::MAX_DEPTH
                            && !ancestors.iter().any(|ancestor| same_name(ancestor.as_os_str(), resolved.as_os_str()))
                        { Kind::Directory } else { Kind::Link }
                    }
                    Ok((_, info)) if info.is_file() => Kind::File,
                    _ => Kind::Link,
                };
            }
            entries.push((entry.file_name(), entry.path(), kind));
        }
        entries.sort_by(|left, right| {
            left.2
                .cmp(&right.2)
                .then_with(|| compare_names(&left.0, &right.0))
        });

        let mut children = Vec::with_capacity(entries.len());
        for (mut name, path, kind) in entries {
            if kind == Kind::Link {
                name.push(" [link]");
            }
            match self.insert(item, TVI_LAST, &name, kind == Kind::Directory) {
                Ok(child) => {
                    self.nodes.insert(
                        child,
                        Node {
                            path,
                            root,
                            kind,
                            children: None,
                        },
                    );
                    children.push(child);
                }
                Err(error) => {
                    for child in children {
                        self.send(TVM_DELETEITEM, 0, child);
                        self.nodes.remove(&child);
                    }
                    return Err(error);
                }
            }
        }
        if children.is_empty() {
            let data = TVITEMW {
                mask: TVIF_CHILDREN,
                hItem: item,
                cChildren: 0,
                ..Default::default()
            };
            self.send(TVM_SETITEMW, 0, (&raw const data) as isize);
        }
        self.nodes
            .get_mut(&item)
            .expect("loaded workspace directory")
            .children = Some(children);
        if let Some(stamp) = stamp {
            self.directory_stamps.insert(item, Some(stamp));
        }
        Ok(())
    }

    fn insert_root(&mut self, path: &Path, after: HTREEITEM) -> io::Result<HTREEITEM> {
        let label = path.file_name().unwrap_or(path.as_os_str());
        let item = self.insert(TVI_ROOT, after, label, true)?;
        let data = TVITEMW { mask: TVIF_PARAM, hItem: item, lParam: item, ..Default::default() };
        if self.send(TVM_SETITEMW, 0, &raw const data as isize) == 0 {
            self.send(TVM_DELETEITEM, 0, item);
            return Err(io::Error::other("Could not configure workspace root ordering"));
        }
        self.nodes.insert(
            item,
            Node {
                path: path.to_owned(),
                root: item,
                kind: Kind::Directory,
                children: None,
            },
        );
        if self.directory_stamps.len() < MAX_TRACKED_DIRECTORIES
            && let Some(stamp) = DirectoryStamp::read(path)
        {
            self.directory_stamps.insert(item, Some(stamp));
        }
        Ok(item)
    }

    fn find_item(&mut self, path: &Path) -> io::Result<Option<HTREEITEM>> {
        let Some((item, parts)) = self
            .roots
            .iter()
            .zip(&self.root_items)
            .filter_map(|(root, &item)| relative_parts(root, path).map(|parts| (item, parts)))
            .min_by_key(|(_, parts)| parts.len())
        else {
            return Ok(None);
        };
        self.find_item_parts(item, parts, true)
    }

    fn find_item_parts(
        &mut self,
        mut item: HTREEITEM,
        parts: Vec<OsString>,
        reveal_ancestors: bool,
    ) -> io::Result<Option<HTREEITEM>> {
        for part in parts {
            self.expand_item(item)?;
            let Some(child) = self
                .nodes
                .get(&item)
                .and_then(|node| node.children.as_ref())
                .and_then(|children| {
                    children.iter().copied().find(|child| {
                        self.nodes[child]
                            .path
                            .file_name()
                            .is_some_and(|name| same_name(name, &part))
                    })
                })
            else {
                return Ok(None);
            };
            if reveal_ancestors {
                self.send(TVM_EXPAND, TVE_EXPAND as usize, item);
            }
            item = child;
        }
        Ok(Some(item))
    }

    fn check_ancestors(&self, node: &Node) -> io::Result<()> {
        self.checked_directories(node, false).map(|_| ())
    }

    fn checked_directories(&self, node: &Node, include_node: bool) -> io::Result<Vec<PathBuf>> {
        let root = &self.nodes[&node.root].path;
        path_policy::directories(root, &node.path, include_node, allow_links())
    }

    fn selected_item(&self) -> HTREEITEM {
        self.send(TVM_GETNEXTITEM, TVGN_CARET as usize, 0)
    }

    fn is_expanded(&self, item: HTREEITEM) -> bool {
        self.send(TVM_GETITEMSTATE, item as usize, TVIS_EXPANDED as isize) & TVIS_EXPANDED as isize
            != 0
    }

    fn select(&self, item: HTREEITEM) {
        self.send(TVM_SELECTITEM, TVGN_CARET as usize, item);
        self.send(TVM_ENSUREVISIBLE, 0, item);
    }

    fn insert(
        &self,
        parent: HTREEITEM,
        after: HTREEITEM,
        label: &OsStr,
        expandable: bool,
    ) -> io::Result<HTREEITEM> {
        let mut text: Vec<u16> = label.encode_wide().chain([0]).collect();
        let data = TVINSERTSTRUCTW {
            hParent: parent,
            hInsertAfter: after,
            Anonymous: TVINSERTSTRUCTW_0 {
                item: TVITEMW {
                    mask: TVIF_TEXT | TVIF_CHILDREN | TVIF_IMAGE | TVIF_SELECTEDIMAGE,
                    pszText: text.as_mut_ptr(),
                    cChildren: i32::from(expandable),
                    iImage: i32::from(expandable),
                    iSelectedImage: i32::from(expandable),
                    ..Default::default()
                },
            },
        };
        let item = self.send(TVM_INSERTITEMW, 0, (&raw const data) as isize);
        if item == 0 {
            return Err(io::Error::other("Could not insert a workspace item"));
        }
        Ok(item)
    }

    fn send(&self, message: u32, wparam: usize, lparam: isize) -> isize {
        unsafe { SendMessageW(self.tree, message, wparam, lparam) }
    }
}

unsafe extern "system" fn compare_roots(left: isize, right: isize, data: isize) -> i32 {
    // TreeView calls this synchronously. The owning root vector is stable for
    // the duration of TVM_SORTCHILDRENCB and only root items carry these IDs.
    let roots = unsafe { &*(data as *const Vec<HTREEITEM>) };
    let left = roots.iter().position(|&item| item == left).unwrap_or(roots.len());
    let right = roots.iter().position(|&item| item == right).unwrap_or(roots.len());
    match left.cmp(&right) { Ordering::Less => -1, Ordering::Equal => 0, Ordering::Greater => 1 }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let icons = self.icons.get();
        if icons != 0 {
            if unsafe { IsWindow(self.tree) } != 0 {
                self.send(TVM_SETIMAGELIST, TVSIL_NORMAL as usize, 0);
            }
            unsafe { ImageList_Destroy(icons) };
        }
    }
}

fn classify(metadata: &Metadata) -> Kind {
    if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        Kind::Link
    } else if metadata.is_dir() {
        Kind::Directory
    } else {
        Kind::File
    }
}

fn require_directory(path: &Path) -> io::Result<()> {
    let kind = classify(&path_policy::metadata(path, allow_links())?.1);
    if kind != Kind::Directory {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Workspace cannot expand {} as a directory", path.display()),
        ));
    }
    Ok(())
}

pub(crate) fn relative_parts(root: &Path, path: &Path) -> Option<Vec<OsString>> {
    let mut target = path.components();
    for component in root.components() {
        let other = target.next()?;
        if !same_name(component.as_os_str(), other.as_os_str()) {
            return None;
        }
    }
    target
        .map(|component| match component {
            Component::Normal(part) => Some(part.to_owned()),
            _ => None,
        })
        .collect()
}

pub(crate) fn same_name(left: &OsStr, right: &OsStr) -> bool {
    compare_names(left, right) == Ordering::Equal
}

fn compare_names(left: &OsStr, right: &OsStr) -> Ordering {
    let left: Vec<u16> = left.encode_wide().collect();
    let right: Vec<u16> = right.encode_wide().collect();
    match unsafe {
        CompareStringOrdinal(
            left.as_ptr(),
            left.len() as i32,
            right.as_ptr(),
            right.len() as i32,
            1,
        )
    } {
        CSTR_LESS_THAN => Ordering::Less,
        CSTR_EQUAL => Ordering::Equal,
        CSTR_GREATER_THAN => Ordering::Greater,
        _ => left.cmp(&right),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

    #[test]
    fn root_reorder_preserves_tree_handles_and_expansion() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("notex-root-order-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root)?;
        for directory in ["alpha", "beta", "gamma", "alpha/child"] { fs::create_dir(root.join(directory))?; }
        let instance = unsafe { GetModuleHandleW(null()) };
        let owner = unsafe { CreateWindowExW(0, windows_sys::w!("STATIC"), null(), WS_POPUP, 0, 0, 400, 400,
            null_mut(), null_mut(), instance, null()) };
        if owner.is_null() { return Err(io::Error::last_os_error()) }
        let result = (|| -> io::Result<()> {
            let mut workspace = Workspace::create(owner, instance)?;
            for name in ["alpha", "beta", "gamma"] { workspace.add_root(root.join(name))?; }
            let original = workspace.root_items.clone();
            workspace.expand_item(original[0])?;
            workspace.send(TVM_EXPAND, TVE_EXPAND as usize, original[0]);
            assert!(workspace.move_selected_root(-1)?);
            assert_eq!(workspace.roots, [root.join("alpha"), root.join("gamma"), root.join("beta")]);
            assert_eq!(workspace.root_items, [original[0], original[2], original[1]]);
            let first = workspace.send(TVM_GETNEXTITEM, TVGN_ROOT as usize, 0);
            let second = workspace.send(TVM_GETNEXTITEM, TVGN_NEXT as usize, first);
            assert_eq!(first, original[0]);
            assert_eq!(second, original[2]);
            assert_eq!(workspace.selected_item(), original[2]);
            assert!(workspace.is_expanded(original[0]));
            assert!(workspace.move_selected_root(-1)?);
            assert!(!workspace.move_selected_root(-1)?);
            assert!(workspace.move_selected_root(1)?);
            let child = workspace.send(TVM_GETNEXTITEM, TVGN_CHILD as usize, original[0]);
            workspace.select(child);
            assert!(!workspace.move_selected_root(1)?);
            Ok(())
        })();
        unsafe { DestroyWindow(owner) };
        fs::remove_dir_all(root)?;
        result
    }
}
