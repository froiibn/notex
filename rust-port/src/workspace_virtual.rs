//! Logical workspace groups and references beside the physical folder roots.
use crate::{
    panel_state_file::StateFile,
    prompt::{self, Input, InputValue},
    workspace_virtual_codec as codec,
    workspace_virtual_model::{Id, Kind, Node, Target, Tree},
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    io,
    path::PathBuf,
    ptr::null,
    rc::{Rc, Weak},
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Gdi::{ClientToScreen, MapWindowPoints, ScreenToClient},
        UI::{
            Controls::*,
            Input::KeyboardAndMouse::{
                GetCapture, GetFocus, GetKeyState, IsWindowEnabled, ReleaseCapture, SetCapture,
                SetFocus, VK_CONTROL, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_F2, VK_UP,
            },
            Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};
const SUBCLASS: usize = 0x4e565449;
const LIMIT: usize = 8 * 1024 * 1024;
const ADD_GROUP: u32 = 1;
const ADD_FILE: u32 = 2;
const RENAME: u32 = 3;
const CHANGE_PATH: u32 = 4;
const REMOVE: u32 = 5;
const UP: u32 = 6;
const DOWN: u32 = 7;
struct State {
    tree: HWND,
    owner: HWND,
    root: Cell<HTREEITEM>,
    items: RefCell<BTreeMap<HTREEITEM, Id>>,
    model: RefCell<Tree>,
    file: RefCell<StateFile>,
    busy: Cell<bool>,
    drag: Cell<Option<Id>>,
    focus: Cell<HWND>,
}
pub struct VirtualItems(Rc<State>, Vec<(HWND, usize)>);
struct TreeFocus {
    tree: HWND,
    restore: bool,
}
impl TreeFocus {
    fn capture(tree: HWND) -> Self {
        Self {
            tree,
            restore: unsafe { GetFocus() } == tree,
        }
    }
}
impl Drop for TreeFocus {
    fn drop(&mut self) {
        if self.restore
            && unsafe {
                IsWindow(self.tree) != 0
                    && IsWindowVisible(self.tree) != 0
                    && IsWindowEnabled(self.tree) != 0
            }
        {
            unsafe { SetFocus(self.tree) };
        }
    }
}
impl VirtualItems {
    pub fn create(tree: HWND) -> io::Result<Self> {
        let profile = crate::identity::profile_dir();
        let loaded = StateFile::load(profile.as_deref(), "workspace-virtual-items.json", LIMIT)
            .and_then(|(file, bytes)| {
                Ok((
                    file,
                    bytes
                        .as_deref()
                        .map(codec::decode)
                        .transpose()?
                        .unwrap_or_default(),
                ))
            });
        let (file, model) = match loaded {
            Ok(value) => value,
            Err(error) => {
                let message = format!(
                    "Virtual workspace state could not be loaded and was left unchanged: {error}. Repair workspace-virtual-items.json and reopen the application before editing logical entries."
                );
                eprintln!("{message}");
                (StateFile::blocked(message), Tree::default())
            }
        };
        let state = Rc::new(State {
            tree,
            owner: unsafe { GetParent(tree) },
            root: Cell::new(0),
            items: RefCell::new(BTreeMap::new()),
            model: RefCell::new(model.clone()),
            file: RefCell::new(file),
            busy: Cell::new(false),
            drag: Cell::new(None),
            focus: Cell::new(std::ptr::null_mut()),
        });
        state.replace(model, false)?;
        let mut hooks = Vec::new();
        for window in [tree, state.owner] {
            let weak = Box::into_raw(Box::new(Rc::downgrade(&state)));
            if unsafe { SetWindowSubclass(window, Some(tree_proc), SUBCLASS, weak as usize) } == 0 {
                let error = io::Error::last_os_error();
                unsafe { drop(Box::from_raw(weak)) };
                for (window, data) in hooks {
                    unsafe {
                        RemoveWindowSubclass(window, Some(tree_proc), SUBCLASS);
                        drop(Box::from_raw(data as *mut Weak<State>));
                    }
                }
                send(tree, TVM_DELETEITEM, 0, state.root.get());
                return Err(error);
            }
            hooks.push((window, weak as usize));
        }
        Ok(Self(state, hooks))
    }
    pub fn selected_file(&self) -> Option<PathBuf> {
        let id = self.0.selected_id()?;
        let model = self.0.model.borrow();
        match &model.node(id)?.kind {
            Kind::File { path, .. } => Some(path.clone()),
            _ => None,
        }
    }
    pub fn toggle_selected_group(&self) -> bool {
        let item = self.0.selected_item();
        let id = self.0.items.borrow().get(&item).copied();
        let group = id.is_some_and(|id| {
            id == 0
                || self
                    .0
                    .model
                    .borrow()
                    .node(id)
                    .is_some_and(|node| node.children().is_some())
        });
        if group {
            send(self.0.tree, TVM_EXPAND, TVE_TOGGLE as usize, item);
        }
        group
    }
    pub fn owns_selection(&self) -> bool {
        self.0.items.borrow().contains_key(&self.0.selected_item())
    }
    pub fn context_menu(&self, point: Option<POINT>) -> io::Result<bool> {
        let (point, item) = if let Some(point) = point {
            let mut local = point;
            unsafe { ScreenToClient(self.0.tree, &mut local) };
            let mut hit = TVHITTESTINFO {
                pt: local,
                ..Default::default()
            };
            (
                point,
                send(self.0.tree, TVM_HITTEST, 0, &raw mut hit as isize),
            )
        } else {
            let item = self.0.selected_item();
            let mut rect = windows_sys::Win32::Foundation::RECT {
                left: item as i32,
                ..Default::default()
            };
            unsafe { (&raw mut rect).cast::<HTREEITEM>().write_unaligned(item) };
            send(self.0.tree, TVM_GETITEMRECT, 1, &raw mut rect as isize);
            let mut point = POINT {
                x: rect.left,
                y: rect.bottom,
            };
            unsafe { ClientToScreen(self.0.tree, &mut point) };
            (point, item)
        };
        if !self.0.items.borrow().contains_key(&item) {
            return Ok(false);
        }
        send(self.0.tree, TVM_SELECTITEM, TVGN_CARET as usize, item);
        let id = self.0.items.borrow().get(&item).copied().unwrap();
        let kind = self.0.model.borrow().node(id).map(|node| node.kind.clone());
        let group = id == 0 || matches!(kind, Some(Kind::Group { .. }));
        let menu = crate::dark_mode::create_popup_menu();
        if menu.is_null() {
            return Err(io::Error::last_os_error());
        }
        for (command, label, enabled) in [
            (ADD_GROUP, "Add Virtual Group...", group),
            (ADD_FILE, "Add File References...", group),
            (RENAME, "Rename Virtual Entry...", id != 0),
            (
                CHANGE_PATH,
                "Change File Reference...",
                matches!(kind, Some(Kind::File { .. })),
            ),
            (REMOVE, "Remove Virtual Entry", id != 0),
            (UP, "Move Entry Up", id != 0),
            (DOWN, "Move Entry Down", id != 0),
        ] {
            let label = wide(label);
            unsafe {
                AppendMenuW(
                    menu,
                    MF_STRING | if enabled { 0 } else { MF_GRAYED },
                    command as usize,
                    label.as_ptr(),
                )
            };
        }
        crate::ui_text::translate_menu(menu);
        let command = unsafe {
            TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                self.0.owner,
                null(),
            )
        };
        unsafe { DestroyMenu(menu) };
        self.0.command(command as u32)?;
        Ok(true)
    }
    pub fn notification(&self, code: u32, lparam: isize) -> io::Result<bool> {
        if self.0.busy.get() {
            return Ok(false);
        }
        match code {
            TVN_BEGINDRAGW => {
                let info = unsafe { &*(lparam as *const NMTREEVIEWW) };
                let Some(id) = self.0.items.borrow().get(&info.itemNew.hItem).copied() else {
                    return Ok(false);
                };
                if id != 0 {
                    self.0.cancel_drag();
                    self.0.drag.set(Some(id));
                    self.0.focus.set(unsafe { GetFocus() });
                    unsafe {
                        // Capture the owner, as the native tree finishes its
                        // own mouse tracking after TVN_BEGINDRAG returns.
                        SetCapture(self.0.owner);
                        SetFocus(self.0.tree)
                    };
                }
                Ok(true)
            }
            TVN_ITEMEXPANDINGW => {
                let info = unsafe { &*(lparam as *const NMTREEVIEWW) };
                Ok(self.0.items.borrow().contains_key(&info.itemNew.hItem))
            }
            TVN_ITEMEXPANDEDW => {
                let info = unsafe { &*(lparam as *const NMTREEVIEWW) };
                let Some(id) = self.0.items.borrow().get(&info.itemNew.hItem).copied() else {
                    return Ok(false);
                };
                let expanded = info.itemNew.state & TVIS_EXPANDED != 0;
                let old = self.0.model.borrow().clone();
                let mut next = old.clone();
                if id == 0 {
                    next.root_expanded = expanded;
                } else if expanded {
                    next.expanded.insert(id);
                } else {
                    next.expanded.remove(&id);
                }
                if let Err(error) = self.0.save_view(next) {
                    let was = if id == 0 {
                        old.root_expanded
                    } else {
                        old.expanded.contains(&id)
                    };
                    self.0.quiet(|| {
                        send(
                            self.0.tree,
                            TVM_EXPAND,
                            if was { TVE_EXPAND } else { TVE_COLLAPSE } as usize,
                            info.itemNew.hItem,
                        );
                    });
                    return Err(error);
                }
                Ok(true)
            }
            TVN_SELCHANGEDW => {
                let info = unsafe { &*(lparam as *const NMTREEVIEWW) };
                let Some(id) = self.0.items.borrow().get(&info.itemNew.hItem).copied() else {
                    return Ok(false);
                };
                let mut next = self.0.model.borrow().clone();
                next.selected = (id != 0).then_some(id);
                if let Err(error) = self.0.save_view(next) {
                    self.0.quiet(|| {
                        send(
                            self.0.tree,
                            TVM_SELECTITEM,
                            TVGN_CARET as usize,
                            info.itemOld.hItem,
                        );
                    });
                    return Err(error);
                }
                Ok(true)
            }
            TVN_KEYDOWN => {
                if !self.owns_selection() {
                    return Ok(false);
                }
                let key = unsafe { (*(lparam as *const NMTVKEYDOWN)).wVKey };
                if key == VK_ESCAPE {
                    self.0.cancel_drag();
                    return Ok(true);
                }
                if self.0.drag.get().is_some() {
                    return Ok(true);
                }
                let command = match key {
                    VK_F2 => RENAME,
                    VK_DELETE => REMOVE,
                    VK_UP if unsafe { GetKeyState(VK_CONTROL.into()) } < 0 => UP,
                    VK_DOWN if unsafe { GetKeyState(VK_CONTROL.into()) } < 0 => DOWN,
                    _ => return Ok(false),
                };
                self.0.command(command)?;
                Ok(true)
            }
            NM_RETURN if self.owns_selection() => {
                if let Some(id) = self.0.selected_id()
                    && self
                        .0
                        .model
                        .borrow()
                        .node(id)
                        .is_some_and(|node| node.children().is_some())
                    {
                        send(
                            self.0.tree,
                            TVM_EXPAND,
                            TVE_TOGGLE as usize,
                            self.0.selected_item(),
                        );
                        return Ok(true);
                    }
                Ok(false)
            }
            _ => Ok(false),
        }
    }
}
impl Drop for VirtualItems {
    fn drop(&mut self) {
        self.0.cancel_drag();
        for &(window, expected) in &self.1 {
            let mut data = 0;
            if unsafe { GetWindowSubclass(window, Some(tree_proc), SUBCLASS, &mut data) } != 0
                && data == expected
            {
                unsafe {
                    RemoveWindowSubclass(window, Some(tree_proc), SUBCLASS);
                    drop(Box::from_raw(data as *mut Weak<State>));
                }
            }
        }
    }
}
impl State {
    fn quiet<T>(&self, run: impl FnOnce() -> T) -> T {
        let before = self.busy.replace(true);
        let result = run();
        self.busy.set(before);
        result
    }
    fn selected_item(&self) -> HTREEITEM {
        send(self.tree, TVM_GETNEXTITEM, TVGN_CARET as usize, 0)
    }
    fn selected_id(&self) -> Option<Id> {
        self.items
            .borrow()
            .get(&self.selected_item())
            .copied()
            .filter(|&id| id != 0)
    }
    fn save_view(&self, next: Tree) -> io::Result<()> {
        if *self.model.borrow() == next {
            return Ok(());
        }
        next.validate()?;
        self.file.borrow_mut().save(&codec::encode(&next)?)?;
        self.model.replace(next);
        Ok(())
    }
    fn replace(&self, next: Tree, persist: bool) -> io::Result<()> {
        next.validate()?;
        let mut items = BTreeMap::new();
        let root = insert(
            self.tree,
            TVI_ROOT,
            "Virtual Items",
            Some(!next.nodes.is_empty()),
        )?;
        items.insert(root, 0);
        if let Err(error) = insert_nodes(self.tree, root, &next.nodes, &mut items) {
            send(self.tree, TVM_DELETEITEM, 0, root);
            return Err(error);
        }
        if persist
            && let Err(error) = self.file.borrow_mut().save(&codec::encode(&next)?) {
                send(self.tree, TVM_DELETEITEM, 0, root);
                return Err(error);
            }
        let previous = self.root.replace(root);
        let selected = next.selected.and_then(|id| {
            items
                .iter()
                .find(|(_, value)| **value == id)
                .map(|(&item, _)| item)
        });
        self.quiet(|| {
            if previous != 0 {
                send(self.tree, TVM_DELETEITEM, 0, previous);
            }
            self.items.replace(items);
            self.model.replace(next.clone());
            if next.root_expanded {
                send(self.tree, TVM_EXPAND, TVE_EXPAND as usize, root);
            }
            for (&item, &id) in self.items.borrow().iter() {
                if next.expanded.contains(&id) {
                    send(self.tree, TVM_EXPAND, TVE_EXPAND as usize, item);
                }
            }
            if let Some(selected) = selected {
                send(self.tree, TVM_SELECTITEM, TVGN_CARET as usize, selected);
                send(self.tree, TVM_ENSUREVISIBLE, 0, selected);
            }
        });
        Ok(())
    }
    fn edit(&self, edit: impl FnOnce(&mut Tree) -> io::Result<bool>) -> io::Result<()> {
        let mut next = self.model.borrow().clone();
        if edit(&mut next)? {
            self.replace(next, true)?;
        }
        Ok(())
    }
    fn command(&self, command: u32) -> io::Result<()> {
        if command == 0 {
            return Ok(());
        }
        // Main-window activation normally restores editor focus. A workspace
        // modal command must instead return keyboard navigation to its tree.
        // Opening a referenced document follows NM_RETURN outside this scope.
        let _focus = TreeFocus::capture(self.tree);
        let selected = self.selected_id();
        let node = selected.and_then(|id| self.model.borrow().node(id).cloned());
        match command {
            ADD_GROUP => {
                let parent = selected.filter(|_| {
                    matches!(
                        node,
                        Some(Node {
                            kind: Kind::Group { .. },
                            ..
                        })
                    )
                });
                let Some(name) = name(self.owner, "Add Virtual Group", "Group")? else {
                    return Ok(());
                };
                self.edit(|next| {
                    next.add_group(parent, name)?;
                    Ok(true)
                })
            }
            ADD_FILE => {
                let parent = selected.filter(|_| {
                    matches!(
                        node,
                        Some(Node {
                            kind: Kind::Group { .. },
                            ..
                        })
                    )
                });
                let paths = crate::app::file_dialog_with_title(
                    self.owner,
                    false,
                    None,
                    w!("Add Workspace File References"),
                )?;
                let mut files = Vec::new();
                for path in paths {
                    let path = ordinary_file(path)?;
                    let label = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    files.push((label, path));
                }
                self.edit(|next| {
                    if files.is_empty() {
                        return Ok(false);
                    }
                    for (label, path) in files {
                        next.add_file(parent, label, path)?;
                    }
                    Ok(true)
                })
            }
            RENAME => {
                let (Some(id), Some(node)) = (selected, node) else {
                    return Ok(());
                };
                let Some(name) = name(self.owner, "Rename Virtual Entry", node.name())? else {
                    return Ok(());
                };
                self.edit(|next| next.rename(id, name))
            }
            CHANGE_PATH => {
                let Some(id) = selected else { return Ok(()) };
                let paths = crate::app::file_dialog_with_title(
                    self.owner,
                    false,
                    None,
                    w!("Change Workspace File Reference"),
                )?;
                let Some(path) = paths.into_iter().next() else {
                    return Ok(());
                };
                let path = ordinary_file(path)?;
                self.edit(|next| next.change_file(id, path))
            }
            REMOVE => {
                let Some(id) = selected else { return Ok(()) };
                if unsafe {
                    crate::confirmation::message_box(
                        self.owner,
                        w!(
                            "Remove this logical entry and its children? Files and folders on disk are unchanged."
                        ),
                        w!("Remove Virtual Entry"),
                        MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                    )
                } != IDYES
                {
                    return Ok(());
                }
                self.edit(|next| next.remove(id))
            }
            UP | DOWN => {
                let Some(id) = selected else { return Ok(()) };
                self.edit(|next| next.move_sibling(id, if command == UP { -1 } else { 1 }))
            }
            _ => Ok(()),
        }
    }
    fn drop_target(&self, point: POINT) -> Option<(HTREEITEM, Target)> {
        let source = self.drag.get()?;
        let mut hit = TVHITTESTINFO {
            pt: point,
            ..Default::default()
        };
        let item = send(self.tree, TVM_HITTEST, 0, &raw mut hit as isize);
        let id = *self.items.borrow().get(&item)?;
        let model = self.model.borrow();
        let target = if id == 0 {
            Target {
                parent: None,
                before: None,
            }
        } else {
            match &model.node(id)?.kind {
                Kind::Group { .. } => Target {
                    parent: Some(id),
                    before: None,
                },
                Kind::File { .. } => Target {
                    parent: model.parent(id),
                    before: Some(id),
                },
            }
        };
        model.can_move(source, target).then_some((item, target))
    }
    fn cancel_drag(&self) {
        if self.drag.take().is_none() {
            return;
        }
        send(self.tree, TVM_SELECTITEM, TVGN_DROPHILITE as usize, 0);
        if unsafe { GetCapture() } == self.owner {
            unsafe { ReleaseCapture() };
        }
        let focus = self.focus.replace(std::ptr::null_mut());
        if unsafe { GetFocus() } == self.tree && !focus.is_null() && unsafe { IsWindow(focus) } != 0
        {
            unsafe { SetFocus(focus) };
        }
    }
    fn error(&self, error: io::Error) {
        let message = wide(&error.to_string());
        unsafe {
            crate::confirmation::message_box(
                self.owner,
                message.as_ptr(),
                w!("Virtual Workspace"),
                MB_OK | MB_ICONERROR,
            )
        };
    }
}
unsafe extern "system" fn tree_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    let state = unsafe { &*(data as *const Weak<State>) }.upgrade();
    if message == WM_NCDESTROY {
        unsafe {
            RemoveWindowSubclass(window, Some(tree_proc), subclass);
            drop(Box::from_raw(data as *mut Weak<State>));
        }
        return unsafe { DefSubclassProc(window, message, wparam, lparam) };
    }
    if let Some(state) = state
        && state.drag.get().is_some() {
            match message {
                WM_MOUSEMOVE => {
                    let mut point = mouse(lparam);
                    if window != state.tree {
                        unsafe { MapWindowPoints(window, state.tree, &mut point, 1) };
                    }
                    let target = state.drop_target(point).map_or(0, |(item, _)| item);
                    send(state.tree, TVM_SELECTITEM, TVGN_DROPHILITE as usize, target);
                    return 0;
                }
                WM_LBUTTONUP => {
                    let mut point = mouse(lparam);
                    if window != state.tree {
                        unsafe { MapWindowPoints(window, state.tree, &mut point, 1) };
                    }
                    let target = state.drop_target(point).map(|(_, target)| target);
                    let source = state.drag.get();
                    state.cancel_drag();
                    if let (Some(source), Some(target)) = (source, target)
                        && let Err(error) = state.edit(|next| next.move_node(source, target)) {
                            state.error(error);
                        }
                    return 0;
                }
                WM_KEYDOWN if wparam == usize::from(VK_ESCAPE) => {
                    state.cancel_drag();
                    return 0;
                }
                WM_CAPTURECHANGED if unsafe { GetCapture() } != state.owner => {
                    state.cancel_drag();
                    return 0;
                }
                WM_CANCELMODE | WM_RBUTTONUP => {
                    state.cancel_drag();
                    return 0;
                }
                WM_LBUTTONDOWN => return 0,
                _ => {}
            }
        }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}
fn insert(
    tree: HWND,
    parent: HTREEITEM,
    label: &str,
    children: Option<bool>,
) -> io::Result<HTREEITEM> {
    let mut text = wide(label);
    let data = TVINSERTSTRUCTW {
        hParent: parent,
        hInsertAfter: TVI_LAST,
        Anonymous: TVINSERTSTRUCTW_0 {
            item: TVITEMW {
                mask: TVIF_TEXT | TVIF_CHILDREN | TVIF_IMAGE | TVIF_SELECTEDIMAGE,
                pszText: text.as_mut_ptr(),
                cChildren: i32::from(children.unwrap_or(false)),
                iImage: i32::from(children.is_some()),
                iSelectedImage: i32::from(children.is_some()),
                ..Default::default()
            },
        },
    };
    let item = send(tree, TVM_INSERTITEMW, 0, &raw const data as isize);
    if item == 0 {
        Err(io::Error::other("Could not insert virtual workspace entry"))
    } else {
        Ok(item)
    }
}
fn insert_nodes(
    tree: HWND,
    parent: HTREEITEM,
    nodes: &[Node],
    items: &mut BTreeMap<HTREEITEM, Id>,
) -> io::Result<()> {
    for node in nodes {
        let item = insert(
            tree,
            parent,
            node.name(),
            node.children().map(|children| !children.is_empty()),
        )?;
        items.insert(item, node.id);
        if let Some(children) = node.children() {
            insert_nodes(tree, item, children, items)?;
        }
    }
    Ok(())
}
fn ordinary_file(path: PathBuf) -> io::Result<PathBuf> {
    let path = std::path::absolute(path)?;
    crate::session_xml::existing_local_file(&path).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "Select an ordinary local file for the reference",
        )
    })
}
fn name(owner: HWND, title: &str, initial: &str) -> io::Result<Option<String>> {
    let Some(InputValue::Text(text)) = prompt::prompt_with_limit(
        owner,
        title,
        "Name",
        Input::Text {
            initial,
            numeric: false,
        },
        256,
    )?
    else {
        return Ok(None);
    };
    let value = text.trim().to_owned();
    crate::workspace_virtual_model::valid_name(&value)?;
    Ok(Some(value))
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}
fn mouse(value: isize) -> POINT {
    POINT {
        x: i32::from(value as i16),
        y: i32::from((value >> 16) as i16),
    }
}
fn send(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}
