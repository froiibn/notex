use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};
use std::ptr::{null, null_mut};

use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, Event};
use quick_xml::{Reader, Writer, XmlVersion};
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{DEFAULT_GUI_FONT, GetStockObject, MapWindowPoints};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_SHARE_READ,
};
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, GetFocus, GetKeyState, ReleaseCapture, SetCapture, SetFocus, VK_CONTROL, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_F2, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use crate::document::{self, Encoding};
use crate::prompt::{self, Input, InputValue};
use crate::session::FileStamp;
use crate::session_xml::existing_local_file;

pub const FIRST_PANEL: u16 = 44081;
pub const OPEN_FILE_FIRST: u16 = 418;
pub const FIND_IN_PANEL_FIRST: u16 = 43800;
pub const PANEL_COUNT: usize = 3;
const MAX_BYTES: u64 = 16 * 1024 * 1024;
const MAX_NODES: usize = 20_000;
const MAX_DEPTH: usize = 64;

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Group { name: String, children: Vec<Node> },
    File(PathBuf),
}

impl Node {
    fn group(name: String) -> Self {
        Self::Group {
            name,
            children: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct ProjectTree {
    nodes: Vec<Node>,
}

impl ProjectTree {
    fn move_into(&self, source: &[usize], destination: &[usize]) -> io::Result<Option<(Self, Vec<usize>)>> {
        // Workspace/project roots cannot be dragged out. Files are never
        // drop containers, and a folder cannot be moved below itself.
        if source.len() < 2 || destination.is_empty() || destination.starts_with(source)
            || !matches!(self.node(destination), Some(Node::Group { .. }))
        {
            return Ok(None);
        }
        let Some(node) = self.node(source).cloned() else { return Ok(None) };
        let mut model = self.clone();
        let parent = &source[..source.len() - 1];
        let index = source[source.len() - 1];
        let siblings = model.children_mut(parent).ok_or_else(|| invalid_xml("project source disappeared"))?;
        if destination == parent && index + 1 == siblings.len() { return Ok(None) }
        siblings.remove(index);
        let mut target = destination.to_vec();
        if target.starts_with(parent) && target.len() > parent.len() && target[parent.len()] > index {
            target[parent.len()] -= 1;
        }
        let children = model.children_mut(&target).ok_or_else(|| invalid_xml("project drop target disappeared"))?;
        target.push(children.len());
        children.push(node);
        validate_tree(&model.nodes, 1, &mut 0)?;
        Ok(Some((model, target)))
    }

    fn node(&self, path: &[usize]) -> Option<&Node> {
        let (&index, rest) = path.split_first()?;
        let mut node = self.nodes.get(index)?;
        for &index in rest {
            let Node::Group { children, .. } = node else {
                return None;
            };
            node = children.get(index)?;
        }
        Some(node)
    }

    fn children_mut(&mut self, path: &[usize]) -> Option<&mut Vec<Node>> {
        let mut children = &mut self.nodes;
        for &index in path {
            let Node::Group { children: next, .. } = children.get_mut(index)? else {
                return None;
            };
            children = next;
        }
        Some(children)
    }
}

fn read_workspace(path: &Path) -> io::Result<(PathBuf, ProjectTree, Option<FileStamp>)> {
    let path = existing_local_file(&std::path::absolute(path)?).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "Workspace is not an ordinary local file",
        )
    })?;
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(invalid_xml("workspace is not an ordinary local file"));
    }
    let stamp = FileStamp::from_metadata(&metadata);
    let mut bytes = Vec::new();
    (&file).take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid_xml("workspace exceeds 16 MiB"));
    }
    let encoding = if bytes.starts_with(b"\xff\xfe") {
        Encoding::Utf16Le
    } else if bytes.starts_with(b"\xfe\xff") {
        Encoding::Utf16Be
    } else if bytes.starts_with(b"\xef\xbb\xbf") {
        Encoding::Utf8Bom
    } else {
        Encoding::Utf8
    };
    let xml = document::decode(&bytes, encoding)?;
    let directory = path
        .parent()
        .ok_or_else(|| invalid_xml("workspace has no parent"))?;
    let tree = parse_workspace(&xml, directory)?;
    if !document::read_path_matches(&path, &file, stamp, true)? {
        return Err(io::Error::other(
            "Workspace changed while it was being loaded",
        ));
    }
    Ok((path, tree, Some(stamp)))
}

enum Frame {
    Root(Vec<Node>),
    Node(Node),
}

fn parse_workspace(xml: &str, directory: &Path) -> io::Result<ProjectTree> {
    let mut reader = Reader::from_str(xml);
    let mut frames = Vec::new();
    let mut output = None;
    let mut count = 0;
    loop {
        match reader.read_event().map_err(invalid_xml)? {
            Event::Start(node) => {
                let frame = read_frame(&node, &frames, directory, &mut count, output.is_some())?;
                frames.push(frame);
            }
            Event::Empty(node) => {
                let frame = read_frame(&node, &frames, directory, &mut count, output.is_some())?;
                finish_frame(frame, &mut frames, &mut output)?;
            }
            Event::End(_) => {
                let frame = frames
                    .pop()
                    .ok_or_else(|| invalid_xml("unexpected closing tag"))?;
                finish_frame(frame, &mut frames, &mut output)?;
            }
            Event::Text(text) if !text.as_ref().trim().is_empty() => {
                return Err(invalid_xml("unexpected text"));
            }
            Event::DocType(_) | Event::CData(_) | Event::GeneralRef(_) => {
                return Err(invalid_xml("unsupported XML content"));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !frames.is_empty() {
        return Err(invalid_xml("unclosed element"));
    }
    output.ok_or_else(|| invalid_xml("missing workspace root"))
}

fn read_frame(
    node: &BytesStart<'_>,
    frames: &[Frame],
    directory: &Path,
    count: &mut usize,
    ended: bool,
) -> io::Result<Frame> {
    let tag = node.name();
    let tag = tag.as_ref();
    if frames.is_empty() && !ended && tag == "NotepadPlus" {
        return Ok(Frame::Root(Vec::new()));
    }
    *count += 1;
    if *count > MAX_NODES || frames.len() > MAX_DEPTH {
        return Err(invalid_xml("workspace tree is too large or too deep"));
    }
    let name = node
        .try_get_attribute("name")
        .map_err(invalid_xml)?
        .ok_or_else(|| invalid_xml("node has no name"))?
        .normalized_value(XmlVersion::Explicit1_0)
        .map_err(invalid_xml)?;
    if name.is_empty() || name.chars().any(char::is_control) {
        return Err(invalid_xml("invalid node name"));
    }
    let node = match (frames.last(), tag) {
        (Some(Frame::Root(_)), "Project") | (Some(Frame::Node(Node::Group { .. })), "Folder") => {
            Node::group(name.into_owned())
        }
        (Some(Frame::Node(Node::Group { .. })), "File") => {
            Node::File(resolve_reference(Path::new(name.as_ref()), directory)?)
        }
        _ => return Err(invalid_xml("unexpected workspace element")),
    };
    Ok(Frame::Node(node))
}

fn resolve_reference(path: &Path, directory: &Path) -> io::Result<PathBuf> {
    // This is lexical resolution only. Missing and network references are
    // retained for interchange and are never accessed while opening the XML.
    if path.is_absolute() {
        std::path::absolute(path)
    } else if path.has_root() || matches!(path.components().next(), Some(Component::Prefix(_))) {
        Err(invalid_xml("ambiguous drive-relative file reference"))
    } else {
        std::path::absolute(directory.join(path))
    }
}

fn finish_frame(
    frame: Frame,
    parents: &mut [Frame],
    output: &mut Option<ProjectTree>,
) -> io::Result<()> {
    match frame {
        Frame::Root(nodes) => *output = Some(ProjectTree { nodes }),
        Frame::Node(node) => match parents.last_mut() {
            Some(
                Frame::Root(nodes)
                | Frame::Node(Node::Group {
                    children: nodes, ..
                }),
            ) => {
                nodes.push(node);
            }
            _ => return Err(invalid_xml("node has no container")),
        },
    }
    Ok(())
}

fn write_workspace(
    path: &Path,
    tree: &ProjectTree,
    approval: &document::SaveTarget,
) -> io::Result<()> {
    let path = std::path::absolute(path)?;
    let directory = path
        .parent()
        .ok_or_else(|| invalid_xml("workspace has no parent"))?;
    let mut xml = Writer::new_with_indent(Vec::new(), b' ', 4);
    xml.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;
    xml.write_event(Event::Start(BytesStart::new("NotepadPlus")))?;
    write_nodes(&mut xml, directory, &tree.nodes, true)?;
    xml.write_event(Event::End(BytesEnd::new("NotepadPlus")))?;
    let xml = xml.into_inner();
    if xml.len() as u64 > MAX_BYTES {
        return Err(invalid_xml("workspace exceeds 16 MiB"));
    }
    let xml = std::str::from_utf8(&xml).map_err(invalid_xml)?;
    document::save_approved(&path, xml, Encoding::Utf8, Some(approval))
}

fn write_nodes(
    xml: &mut Writer<Vec<u8>>,
    directory: &Path,
    nodes: &[Node],
    projects: bool,
) -> io::Result<()> {
    for node in nodes {
        match node {
            Node::Group { name, children } => {
                let tag = if projects { "Project" } else { "Folder" };
                let mut entry = BytesStart::new(tag);
                entry.push_attribute(("name", name.as_str()));
                xml.write_event(Event::Start(entry))?;
                write_nodes(xml, directory, children, false)?;
                xml.write_event(Event::End(BytesEnd::new(tag)))?;
            }
            Node::File(path) => {
                let mut entry = BytesStart::new("File");
                let path = path.strip_prefix(directory).unwrap_or(path);
                let name = path
                    .to_str()
                    .ok_or_else(|| invalid_xml("file path is not Unicode"))?;
                entry.push_attribute(("name", name));
                xml.write_event(Event::Empty(entry))?;
            }
        }
    }
    Ok(())
}

fn invalid_xml(reason: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("Invalid project workspace: {reason}"),
    )
}

#[derive(Default)]
pub struct ProjectPanels {
    panels: [HWND; PANEL_COUNT],
    visible: [bool; PANEL_COUNT],
}

impl ProjectPanels {
    pub fn search_paths(&self, selected: [bool; PANEL_COUNT]) -> io::Result<Vec<PathBuf>> {
        fn collect(nodes: &[Node], paths: &mut Vec<PathBuf>) {
            for node in nodes {
                match node {
                    Node::Group { children, .. } => collect(children, paths),
                    Node::File(path) => paths.push(path.clone()),
                }
            }
        }

        let mut paths = Vec::new();
        let mut any = false;
        for (index, selected) in selected.into_iter().enumerate() {
            if selected
                && self.is_visible(index)
                && let Some(state) = unsafe { panel_state(self.panels[index]).as_ref() }
            {
                let state = state.try_borrow().map_err(io::Error::other)?;
                collect(&state.model.nodes, &mut paths);
                any = true;
            }
        }
        if !any {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Select an open Project Panel",
            ));
        }
        Ok(paths)
    }

    pub fn toggle(&mut self, owner: HWND, panel: usize) -> io::Result<()> {
        self.ensure(owner, panel)?;
        self.visible[panel] = !self.visible[panel];
        Ok(())
    }

    pub fn is_visible(&self, panel: usize) -> bool {
        self.visible.get(panel).copied().unwrap_or(false)
    }

    pub fn ensure_visibility(&mut self, owner: HWND, panel: usize, visible: bool) -> io::Result<()> {
        if visible {
            self.ensure(owner, panel)?;
        }
        let slot = self.visible.get_mut(panel).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "Invalid project panel number")
        })?;
        *slot = visible;
        Ok(())
    }

    /// Built-in tab groups allocate one selected project without changing its model.
    pub fn layout_panel(&self, panel: usize, bounds: RECT, dpi: u32, visible: bool) {
        let Some(&window) = self.panels.get(panel) else { return };
        if window.is_null() { return }
        let visible = visible && self.is_visible(panel);
        if visible {
            let width = (bounds.right - bounds.left).max(0);
            let height = (bounds.bottom - bounds.top).max(0);
            unsafe { MoveWindow(window, bounds.left, bounds.top, width, height, 1) };
            layout_controls(window, width, height, dpi);
        }
        unsafe { ShowWindow(window, if visible { SW_SHOWNA } else { SW_HIDE }) };
    }

    pub fn dialogs(&self) -> [HWND; PANEL_COUNT] {
        self.panels.map(|panel| {
            if unsafe { IsWindowVisible(panel) } != 0 {
                panel
            } else {
                null_mut()
            }
        })
    }

    pub fn selected_file(&self, panel: usize) -> io::Result<Option<PathBuf>> {
        let Some(&window) = self.panels.get(panel) else {
            return Ok(None);
        };
        let Some(state) = (unsafe { panel_state(window).as_ref() }) else {
            return Ok(None);
        };
        let Ok(state) = state.try_borrow() else {
            return Ok(None);
        };
        let Some(Node::File(path)) = state.model.node(&state.selection(window)) else {
            return Ok(None);
        };
        existing_local_file(path).map(Some).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!(
                    "Project entry is missing or is not an ordinary local file: {}",
                    path.display()
                ),
            )
        })
    }

    pub fn confirm_close(&self) -> io::Result<bool> {
        for window in self.panels {
            if let Some(state) = unsafe { panel_state(window).as_ref() }
                && !state
                    .try_borrow_mut()
                    .map_err(io::Error::other)?
                    .confirm(window)?
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn has_unsaved_workspaces(&self) -> bool {
        self.panels.iter().any(|&window| {
            unsafe { panel_state(window).as_ref() }
                .is_some_and(|state| state.try_borrow().map_or(true, |state| state.dirty))
        })
    }

    fn ensure(&mut self, owner: HWND, panel: usize) -> io::Result<HWND> {
        let window = self.panels.get_mut(panel).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "Invalid project panel number")
        })?;
        if window.is_null() {
            *window = create_panel(owner, panel)?;
        }
        Ok(*window)
    }
}

const TREE: i32 = 701;
const TITLE: i32 = 702;
const WORKSPACE_MENU: u16 = 703;
const EDIT_MENU: u16 = 704;
const HIDE_PANEL: u16 = 705;
const NEW_WORKSPACE: u16 = 710;
const OPEN_WORKSPACE: u16 = 711;
const RELOAD_WORKSPACE: u16 = 712;
const SAVE_WORKSPACE: u16 = 713;
const SAVE_WORKSPACE_AS: u16 = 714;
const SAVE_WORKSPACE_COPY: u16 = 715;
const FIND_IN_WORKSPACE: u16 = 716;
const ADD_PROJECT: u16 = 720;
const ADD_FOLDER: u16 = 721;
const ADD_FILES: u16 = 722;
const RENAME: u16 = 723;
const REMOVE: u16 = 724;
const MOVE_UP: u16 = 725;
const MOVE_DOWN: u16 = 726;
const CHANGE_FILE: u16 = 727;
const OPEN_FILE: u16 = 728;
const ADD_DIRECTORY: u16 = 729;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SaveMode {
    Current,
    As,
    Copy,
}

#[derive(Default)]
struct PanelState {
    index: usize,
    model: ProjectTree,
    items: BTreeMap<HTREEITEM, Vec<usize>>,
    path: Option<PathBuf>,
    stamp: Option<FileStamp>,
    dirty: bool,
    dragging: Option<Vec<usize>>,
}

impl PanelState {
    fn cancel_drag(&mut self, window: HWND) -> Option<Vec<usize>> {
        let source = self.dragging.take()?;
        send(item(window, TREE), TVM_SELECTITEM, TVGN_DROPHILITE as usize, 0);
        if unsafe { GetCapture() } == window { unsafe { ReleaseCapture() }; }
        if unsafe { GetFocus() } == window { unsafe { SetFocus(item(window, TREE)) }; }
        Some(source)
    }

    fn drag_target(&self, window: HWND, lparam: LPARAM) -> HTREEITEM {
        let tree = item(window, TREE);
        let mut hit = TVHITTESTINFO::default();
        hit.pt.x = i32::from(lparam as i16);
        hit.pt.y = i32::from((lparam >> 16) as i16);
        unsafe { MapWindowPoints(window, tree, &mut hit.pt, 1) };
        let target = send(tree, TVM_HITTEST, 0, &raw mut hit as isize);
        match (self.dragging.as_deref(), self.items.get(&target)) {
            (Some(source), Some(destination)) if !destination.is_empty()
                && !destination.starts_with(source)
                && matches!(self.model.node(destination), Some(Node::Group { .. })) => target,
            _ => 0,
        }
    }

    fn finish_drag(&mut self, window: HWND, lparam: LPARAM) -> io::Result<()> {
        let target = self.drag_target(window, lparam);
        let destination = self.items.get(&target).cloned();
        let source = self.cancel_drag(window);
        let (Some(source), Some(destination)) = (source, destination) else { return Ok(()) };
        let Some((model, selected)) = self.model.move_into(&source, &destination)? else { return Ok(()) };
        // Keep expanded groups attached to their identities as sibling indexes
        // shift, including the expanded descendants of the moved folder.
        let previous = self.items.clone();
        for path in self.items.values_mut() {
            if path.starts_with(&source) {
                let suffix = path[source.len()..].to_vec();
                *path = selected.clone();
                path.extend(suffix);
            } else {
                let parent = &source[..source.len() - 1];
                if path.starts_with(parent) && path.len() > parent.len()
                    && path[parent.len()] > source[source.len() - 1]
                { path[parent.len()] -= 1; }
            }
        }
        let result = self.replace(window, model, self.path.clone(), self.stamp, true, &selected);
        if result.is_err() { self.items = previous; }
        result
    }

    fn selection(&self, window: HWND) -> Vec<usize> {
        let current = send(item(window, TREE), TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
        self.items.get(&current).cloned().unwrap_or_default()
    }

    fn replace(
        &mut self,
        window: HWND,
        model: ProjectTree,
        path: Option<PathBuf>,
        stamp: Option<FileStamp>,
        dirty: bool,
        selected: &[usize],
    ) -> io::Result<()> {
        validate_tree(&model.nodes, 1, &mut 0)?;
        let tree = item(window, TREE);
        let expanded: BTreeSet<_> = if dirty {
            self.items
                .iter()
                .filter(|(item, _)| {
                    send(
                        tree,
                        TVM_GETITEMSTATE,
                        **item as usize,
                        TVIS_EXPANDED as isize,
                    ) & TVIS_EXPANDED as isize
                        != 0
                })
                .map(|(_, path)| path.clone())
                .collect()
        } else {
            BTreeSet::new()
        };
        let label = path
            .as_deref()
            .and_then(Path::file_name)
            .unwrap_or(OsStr::new("Workspace"));
        let previous = send(tree, TVM_GETNEXTITEM, TVGN_ROOT as usize, 0);
        let root = insert_item(tree, TVI_ROOT, label)?;
        let mut items = BTreeMap::from([(root, Vec::new())]);
        if let Err(error) = insert_nodes(tree, root, &model.nodes, &mut Vec::new(), &mut items) {
            send(tree, TVM_DELETEITEM, 0, root);
            return Err(error);
        }
        if previous != 0 {
            send(tree, TVM_DELETEITEM, 0, previous);
        }
        let focus = items
            .iter()
            .find(|(_, path)| path.as_slice() == selected)
            .map_or(root, |(&id, _)| id);
        send(tree, TVM_EXPAND, TVE_EXPAND as usize, root);
        for (&item, path) in &items {
            if !path.is_empty() && expanded.contains(path) {
                send(tree, TVM_EXPAND, TVE_EXPAND as usize, item);
            }
        }
        send(tree, TVM_SELECTITEM, TVGN_CARET as usize, focus);
        send(tree, TVM_ENSUREVISIBLE, 0, focus);
        self.model = model;
        self.items = items;
        self.path = path;
        self.stamp = stamp;
        self.dirty = dirty;
        self.update_title(window);
        Ok(())
    }

    fn update_title(&self, window: HWND) {
        let suffix = if self.dirty { " *" } else { "" };
        let title = wide(format!("{}{suffix}", crate::ui_text::tr(&format!("Project Panel {}", self.index + 1))));
        unsafe { SetWindowTextW(item(window, TITLE), title.as_ptr()) };
    }

    fn load(&mut self, window: HWND, path: &Path) -> io::Result<()> {
        let (path, model, stamp) = read_workspace(path)?;
        self.replace(window, model, Some(path.clone()), stamp, false, &[])?;
        remember_path(self.index, Some(&path))
    }

    fn confirm(&mut self, window: HWND) -> io::Result<bool> {
        if !self.dirty {
            return Ok(true);
        }
        let result = unsafe {
            crate::confirmation::message_box(
                GetParent(window),
                w!("Save changes to this project workspace?"),
                w!("NoteX"),
                MB_YESNOCANCEL | MB_ICONQUESTION,
            )
        };
        match result {
            IDYES => self.save(window, SaveMode::Current),
            IDNO => Ok(true),
            _ => Ok(false),
        }
    }

    fn save(&mut self, window: HWND, mode: SaveMode) -> io::Result<bool> {
        let owner = unsafe { GetParent(window) };
        let initial = self
            .path
            .as_deref()
            .unwrap_or_else(|| Path::new("workspace.xml"));
        let picker_approval;
        let captured;
        let (path, approval) =
            if let Some(path) = self.path.as_ref().filter(|_| mode == SaveMode::Current) {
                captured = document::SaveTarget::capture(path)?;
                if !captured.matches_stamp(self.stamp)
                    && unsafe {
                        crate::confirmation::message_box(
                            owner,
                            w!("The workspace file changed on disk. Overwrite it?"),
                            w!("NoteX"),
                            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
                        )
                    } != IDYES
                {
                    return Ok(false);
                }
                (path.clone(), &captured)
            } else {
                let title = if mode == SaveMode::Copy {
                    "Save Project Workspace Copy"
                } else {
                    "Save Project Workspace"
                };
                let extension = workspace_extension();
                let Some((path, approval)) =
                    crate::file_dialog_settings::choose_project_workspace_save(
                        owner,
                        initial,
                        title,
                        extension.as_deref(),
                    )?
                else {
                    return Ok(false);
                };
                if mode == SaveMode::Copy
                    && let Some(current) = &self.path
                    && approval.target().refers_to(current)?
                {
                    return Err(io::Error::other(
                        "Choose a different file for the workspace copy",
                    ));
                }
                picker_approval = approval;
                (std::path::absolute(path)?, picker_approval.target())
            };
        write_workspace(&path, &self.model, approval)?;
        if mode == SaveMode::Copy {
            return Ok(true);
        }
        self.stamp = FileStamp::read(&path)?;
        self.path = Some(path.clone());
        self.dirty = false;
        self.update_title(window);
        let tree = item(window, TREE);
        let root = send(tree, TVM_GETNEXTITEM, TVGN_ROOT as usize, 0);
        if let Some(name) = path.file_name() {
            let mut name = wide(name);
            let item = TVITEMW {
                mask: TVIF_TEXT,
                hItem: root,
                pszText: name.as_mut_ptr(),
                ..Default::default()
            };
            send(tree, TVM_SETITEMW, 0, &raw const item as isize);
        }
        remember_path(self.index, Some(&path))?;
        Ok(true)
    }

    fn command(&mut self, window: HWND, command: u16) -> io::Result<()> {
        let owner = unsafe { GetParent(window) };
        match command {
            NEW_WORKSPACE => {
                if self.confirm(window)? {
                    self.replace(window, ProjectTree::default(), None, None, false, &[])?;
                    remember_path(self.index, None)?;
                }
            }
            OPEN_WORKSPACE => {
                if let Some(path) = crate::file_dialog_settings::choose_project_workspace_open(
                    owner, workspace_extension().as_deref(),
                )?
                    && self.confirm(window)?
                {
                    self.load(window, &path)?;
                }
            }
            RELOAD_WORKSPACE => {
                if let Some(path) = self.path.clone()
                    && (!self.dirty
                        || unsafe {
                            crate::confirmation::message_box(
                                owner,
                                w!("Reload the workspace and discard pending project changes?"),
                                w!("Reload Project Workspace"),
                                MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                            )
                        } == IDYES)
                {
                    self.load(window, &path)?;
                }
            }
            SAVE_WORKSPACE | SAVE_WORKSPACE_AS | SAVE_WORKSPACE_COPY => {
                let mode = match command {
                    SAVE_WORKSPACE_AS => SaveMode::As,
                    SAVE_WORKSPACE_COPY => SaveMode::Copy,
                    _ => SaveMode::Current,
                };
                self.save(window, mode)?;
            }
            OPEN_FILE | HIDE_PANEL | FIND_IN_WORKSPACE => {
                let first = match command {
                    OPEN_FILE => OPEN_FILE_FIRST,
                    FIND_IN_WORKSPACE => FIND_IN_PANEL_FIRST,
                    _ => FIRST_PANEL,
                };
                unsafe { PostMessageW(owner, WM_COMMAND, usize::from(first) + self.index, 0) };
            }
            ADD_PROJECT..=CHANGE_FILE | ADD_DIRECTORY => self.edit(window, command)?,
            _ => {}
        }
        Ok(())
    }

    fn edit(&mut self, window: HWND, command: u16) -> io::Result<()> {
        let owner = unsafe { GetParent(window) };
        let mut selected = self.selection(window);
        let mut model = self.model.clone();
        if command == ADD_PROJECT {
            let Some(name) = prompt_name(owner, "Add Project", "Project")? else {
                return Ok(());
            };
            selected = vec![model.nodes.len()];
            model.nodes.push(Node::group(name));
        } else if matches!(command, ADD_FOLDER | ADD_FILES | ADD_DIRECTORY) {
            if matches!(model.node(&selected), Some(Node::File(_))) {
                selected.pop();
            }
            if selected.is_empty() {
                return Err(io::Error::other("Select a project or folder first"));
            }
            let children = model
                .children_mut(&selected)
                .ok_or_else(|| io::Error::other("Select a project or folder first"))?;
            let first = children.len();
            if command == ADD_FOLDER {
                let Some(name) = prompt_name(owner, "Add Folder", "Folder")? else {
                    return Ok(());
                };
                children.push(Node::group(name));
            } else if command == ADD_DIRECTORY {
                let Some(path) = crate::workspace::Workspace::pick_folder_with_title(
                    owner,
                    "Add Files Recursively to Project",
                )?
                else {
                    return Ok(());
                };
                let path = std::path::absolute(path)?;
                let mut count = 0;
                validate_tree(&self.model.nodes, 1, &mut count)?;
                let added = directory_nodes(&path, selected.len() + 1, &mut count)?;
                if added.is_empty() {
                    return Ok(());
                }
                children.extend(added);
            } else {
                let paths = crate::app::file_dialog_with_title(
                    owner,
                    false,
                    None,
                    w!("Add Files to Project"),
                )?;
                if paths.is_empty() {
                    return Ok(());
                }
                for path in paths {
                    children.push(Node::File(std::path::absolute(path)?));
                }
            }
            selected.push(first);
        } else {
            let Some(index) = selected.pop() else {
                return Ok(());
            };
            let siblings = model
                .children_mut(&selected)
                .ok_or_else(|| io::Error::other("Project entry is unavailable"))?;
            let mut next = Some(index);
            match command {
                RENAME => {
                    let Node::Group { name, .. } = &mut siblings[index] else {
                        return Err(io::Error::other("Use Change File Path for file entries"));
                    };
                    let Some(value) = prompt_name(owner, "Rename Project Entry", name)? else {
                        return Ok(());
                    };
                    if value == *name {
                        return Ok(());
                    }
                    *name = value;
                }
                REMOVE => {
                    let message = match &siblings[index] {
                        Node::Group { children, .. } if children.is_empty() => None,
                        Node::Group { .. } => {
                            Some(w!("Remove this group and its entries from the project?"))
                        }
                        Node::File(_) => Some(w!("Remove this file entry from the project?")),
                    };
                    if let Some(message) = message
                        && unsafe {
                            crate::confirmation::message_box(
                                owner,
                                message,
                                w!("Remove Project Entry"),
                                MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                            )
                        } != IDYES
                    {
                        return Ok(());
                    }
                    siblings.remove(index);
                    next = siblings.len().checked_sub(1).map(|last| index.min(last));
                }
                MOVE_UP if index > 0 => {
                    siblings.swap(index, index - 1);
                    next = Some(index - 1);
                }
                MOVE_DOWN if index + 1 < siblings.len() => {
                    siblings.swap(index, index + 1);
                    next = Some(index + 1);
                }
                CHANGE_FILE => {
                    let Node::File(path) = &mut siblings[index] else {
                        return Err(io::Error::other("Select a file entry first"));
                    };
                    let Some(replacement) = crate::app::file_dialog_with_title(
                        owner,
                        false,
                        None,
                        w!("Change Project File Path"),
                    )?
                    .into_iter()
                    .next() else {
                        return Ok(());
                    };
                    *path = std::path::absolute(replacement)?;
                }
                _ => return Ok(()),
            }
            if let Some(next) = next {
                selected.push(next);
            }
        }
        self.replace(
            window,
            model,
            self.path.clone(),
            self.stamp,
            true,
            &selected,
        )
    }
}

fn directory_nodes(path: &Path, depth: usize, count: &mut usize) -> io::Result<Vec<Node>> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(invalid_xml("expected an ordinary project folder"));
    }
    let mut groups = Vec::new();
    let mut files = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let metadata = entry.metadata()?;
        let attrs = metadata.file_attributes();
        if attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || metadata.is_dir() && attrs & FILE_ATTRIBUTE_HIDDEN != 0
        {
            continue;
        }
        *count += 1;
        if *count > MAX_NODES || depth > MAX_DEPTH {
            return Err(invalid_xml("workspace tree is too large or too deep"));
        }
        if metadata.is_dir() {
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| invalid_xml("folder name is not Unicode"))?;
            let children = directory_nodes(&entry.path(), depth + 1, count)?;
            groups.push(Node::Group { name, children });
        } else if metadata.is_file() {
            files.push(Node::File(entry.path()));
        }
    }
    groups.extend(files);
    Ok(groups)
}

fn validate_tree(nodes: &[Node], depth: usize, count: &mut usize) -> io::Result<()> {
    *count += nodes.len();
    if *count > MAX_NODES || (depth > MAX_DEPTH && !nodes.is_empty()) {
        return Err(invalid_xml("workspace tree is too large or too deep"));
    }
    for node in nodes {
        if let Node::Group { children, .. } = node {
            validate_tree(children, depth + 1, count)?;
        }
    }
    Ok(())
}

fn prompt_name(owner: HWND, caption: &str, initial: &str) -> io::Result<Option<String>> {
    let Some(InputValue::Text(text)) = prompt::prompt(
        owner,
        caption,
        "Name",
        Input::Text {
            initial,
            numeric: false,
        },
    )?
    else {
        return Ok(None);
    };
    let name = text.trim();
    if name.is_empty() || name.chars().any(char::is_control) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Enter a project entry name",
        ));
    }
    Ok(Some(name.to_owned()))
}

fn insert_item(tree: HWND, parent: HTREEITEM, label: &OsStr) -> io::Result<HTREEITEM> {
    let mut label = wide(label);
    let insert = TVINSERTSTRUCTW {
        hParent: parent,
        hInsertAfter: TVI_LAST,
        Anonymous: TVINSERTSTRUCTW_0 {
            item: TVITEMW {
                mask: TVIF_TEXT,
                pszText: label.as_mut_ptr(),
                ..Default::default()
            },
        },
    };
    let result = send(tree, TVM_INSERTITEMW, 0, &raw const insert as isize);
    if result == 0 {
        return Err(io::Error::other("Could not insert a project tree item"));
    }
    Ok(result)
}

fn insert_nodes(
    tree: HWND,
    parent: HTREEITEM,
    nodes: &[Node],
    path: &mut Vec<usize>,
    items: &mut BTreeMap<HTREEITEM, Vec<usize>>,
) -> io::Result<()> {
    for (index, node) in nodes.iter().enumerate() {
        let label = match node {
            Node::Group { name, .. } => OsStr::new(name),
            Node::File(path) => path.file_name().unwrap_or(path.as_os_str()),
        };
        let item = insert_item(tree, parent, label)?;
        path.push(index);
        items.insert(item, path.clone());
        if let Node::Group { children, .. } = node {
            insert_nodes(tree, item, children, path, items)?;
        }
        path.pop();
    }
    Ok(())
}

type Remembered = [Option<Vec<u16>>; PANEL_COUNT];
const PROFILE_FILE: &str = "project-panels.json";
const MAX_PROFILE_BYTES: u64 = (PANEL_COUNT * 32_767 * 6 + 64) as u64;

fn remembered(directory: &Path) -> io::Result<Remembered> {
    let file = match File::open(directory.join(PROFILE_FILE)) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return crate::shortcuts_xml::read_profile(directory, "config.xml", |root| {
                let mut paths = Remembered::default();
                if let Some(panels) = root.children("ProjectPanels").next() {
                    for panel in panels.children("ProjectPanel") {
                        if let Some(index) = panel
                            .number::<usize>("id")?
                            .filter(|&index| index < PANEL_COUNT)
                            && let Some(path) = panel.attribute("workSpaceFile")?
                            && !path.is_empty()
                        {
                            let path =
                                crate::session_xml::local_absolute(Path::new(&path), None).ok();
                            paths[index] =
                                path.map(|path| path.as_os_str().encode_wide().collect());
                        }
                    }
                }
                Ok(paths)
            });
        }
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(MAX_PROFILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_PROFILE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Project panel settings are too large",
        ));
    }
    serde_json::from_slice(&bytes).map_err(io::Error::from)
}

fn workspace_extension() -> Option<String> {
    crate::preferences::extra::with_current(|settings| {
        let extension = settings.workspace_extension.trim().trim_start_matches('.');
        (!extension.is_empty() && extension.len() <= 24
            && extension.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')))
            .then(|| extension.to_owned())
    })
}

fn remembered_path(index: usize) -> Option<PathBuf> {
    let directory = crate::identity::profile_dir()?;
    let paths = remembered(&directory).ok()?;
    let units = paths[index].as_deref()?;
    (!units.is_empty() && units.len() <= 32_767 && !units.contains(&0))
        .then(|| PathBuf::from(OsString::from_wide(units)))
}

fn remember_path(index: usize, path: Option<&Path>) -> io::Result<()> {
    let Some(directory) = crate::identity::profile_dir() else {
        return Ok(());
    };
    fs::create_dir_all(&directory)?;
    let _lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(directory.join("project-panels.lock"))?;
    let mut paths = remembered(&directory)?;
    paths[index] = path.map(|path| path.as_os_str().encode_wide().collect());
    document::save(
        &directory.join(PROFILE_FILE),
        &serde_json::to_string(&paths)?,
        Encoding::Utf8,
    )
}

#[repr(C, align(4))]
struct PanelTemplate {
    header: DLGTEMPLATE,
    menu: u16,
    class: u16,
    title: u16,
}

fn create_panel(owner: HWND, index: usize) -> io::Result<HWND> {
    let classes = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_TREEVIEW_CLASSES,
    };
    if unsafe { InitCommonControlsEx(&classes) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let instance = unsafe { GetWindowLongPtrW(owner, GWLP_HINSTANCE) } as HINSTANCE;
    let template = PanelTemplate {
        header: DLGTEMPLATE {
            style: WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN | DS_CONTROL as u32,
            dwExtendedStyle: WS_EX_CONTROLPARENT,
            ..Default::default()
        },
        menu: 0,
        class: 0,
        title: 0,
    };
    let window = unsafe {
        CreateDialogIndirectParamW(instance, &template.header, owner, Some(panel_proc), 0)
    };
    if window.is_null() {
        return Err(io::Error::last_os_error());
    }
    let create = || -> io::Result<Box<RefCell<PanelState>>> {
        create_controls(window, instance)?;
        let mut state = PanelState {
            index,
            ..Default::default()
        };
        if let Some((path, model, stamp)) =
            remembered_path(index).and_then(|path| read_workspace(&path).ok())
        {
            state.replace(window, model, Some(path), stamp, false, &[])?;
        } else {
            state.replace(window, ProjectTree::default(), None, None, false, &[])?;
        }
        Ok(Box::new(RefCell::new(state)))
    };
    match create() {
        Ok(state) => {
            unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(state) as _) };
            Ok(window)
        }
        Err(error) => {
            unsafe { DestroyWindow(window) };
            Err(error)
        }
    }
}

fn create_controls(window: HWND, instance: HINSTANCE) -> io::Result<()> {
    let tree_style =
        TVS_HASBUTTONS | TVS_LINESATROOT | TVS_SHOWSELALWAYS | TVS_FULLROWSELECT | WS_TABSTOP;
    let controls = [
        (TITLE, w!("STATIC"), w!("Project Panel"), 0, 0),
        (
            i32::from(WORKSPACE_MENU),
            w!("BUTTON"),
            w!("&Workspace"),
            WS_TABSTOP,
            0,
        ),
        (
            i32::from(EDIT_MENU),
            w!("BUTTON"),
            w!("&Edit"),
            WS_TABSTOP,
            0,
        ),
        (
            i32::from(HIDE_PANEL),
            w!("BUTTON"),
            w!("Close"),
            WS_TABSTOP,
            0,
        ),
        (TREE, WC_TREEVIEWW, w!("Project tree"), tree_style, 0),
    ];
    let font = unsafe { GetStockObject(DEFAULT_GUI_FONT) };
    for (id, class, label, style, extended) in controls {
        let control = unsafe {
            CreateWindowExW(
                extended,
                class,
                label,
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                0,
                0,
                window,
                id as usize as HMENU,
                instance,
                null(),
            )
        };
        if control.is_null() {
            return Err(io::Error::last_os_error());
        }
        send(control, WM_SETFONT, font as usize, 0);
    }
    Ok(())
}

fn layout_controls(window: HWND, width: i32, height: i32, dpi: u32) {
    let scale = |px| px * dpi.clamp(48, 768) as i32 / 96;
    let title_height = scale(17);
    let row = scale(23);
    let margin = scale(3);
    let available = (width - 4 * margin).max(0);
    let workspace = (available / 2).min(scale(86));
    let action = ((available - workspace) / 2).min(scale(55));
    for (id, x, y, width, height) in [
        (
            TITLE,
            margin,
            margin,
            (width - 2 * margin).max(0),
            title_height,
        ),
        (
            i32::from(WORKSPACE_MENU),
            margin,
            title_height,
            workspace,
            row,
        ),
        (
            i32::from(EDIT_MENU),
            2 * margin + workspace,
            title_height,
            action,
            row,
        ),
        (
            i32::from(HIDE_PANEL),
            3 * margin + workspace + action,
            title_height,
            action,
            row,
        ),
        (
            TREE,
            0,
            title_height + row + margin,
            width,
            (height - title_height - row - margin).max(0),
        ),
    ] {
        unsafe { MoveWindow(item(window, id), x, y, width, height, 1) };
    }
}

const WORKSPACE_ACTIONS: &[(u16, *const u16)] = &[
    (NEW_WORKSPACE, w!("&New Workspace")),
    (OPEN_WORKSPACE, w!("&Open Workspace...")),
    (RELOAD_WORKSPACE, w!("&Reload Workspace")),
    (SAVE_WORKSPACE, w!("&Save Workspace")),
    (SAVE_WORKSPACE_AS, w!("Save Workspace &As...")),
    (SAVE_WORKSPACE_COPY, w!("Save Workspace &Copy As...")),
    (FIND_IN_WORKSPACE, w!("Find in This &Project Panel...")),
    (ADD_PROJECT, w!("Add &Project...")),
];
const EDIT_ACTIONS: &[(u16, *const u16)] = &[
    (OPEN_FILE, w!("&Open Selected File")),
    (ADD_PROJECT, w!("Add &Project...")),
    (ADD_FOLDER, w!("Add &Folder...")),
    (ADD_FILES, w!("Add F&iles...")),
    (ADD_DIRECTORY, w!("Add Files &Recursively...")),
    (RENAME, w!("&Rename Group...")),
    (CHANGE_FILE, w!("Change File &Path...")),
    (REMOVE, w!("Re&move Entry")),
    (MOVE_UP, w!("Move &Up")),
    (MOVE_DOWN, w!("Move &Down")),
];

fn popup(window: HWND, point: POINT, actions: &[(u16, *const u16)]) -> io::Result<u16> {
    let menu = crate::dark_mode::create_popup_menu();
    if menu.is_null() {
        return Err(io::Error::last_os_error());
    }
    for &(id, name) in actions {
        if unsafe { AppendMenuW(menu, MF_STRING, usize::from(id), name) } == 0 {
            let error = io::Error::last_os_error();
            unsafe { DestroyMenu(menu) };
            return Err(error);
        }
    }
    crate::ui_text::translate_menu(menu);
    let result = unsafe {
        TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            0,
            window,
            null(),
        )
    };
    unsafe { DestroyMenu(menu) };
    Ok(result as u16)
}

unsafe extern "system" fn panel_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *mut RefCell<PanelState>;
    if pointer.is_null() {
        return 0;
    }
    if message == WM_NCDESTROY {
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            drop(Box::from_raw(pointer));
        }
        return 0;
    }
    let Ok(mut state) = (unsafe { &*pointer }).try_borrow_mut() else {
        return 0;
    };
    let result = match message {
        WM_MOUSEMOVE if state.dragging.is_some() => {
            let target = state.drag_target(window, lparam);
            send(item(window, TREE), TVM_SELECTITEM, TVGN_DROPHILITE as usize, target);
            Ok(())
        }
        WM_LBUTTONUP if state.dragging.is_some() => state.finish_drag(window, lparam),
        WM_CANCELMODE | WM_CAPTURECHANGED | WM_RBUTTONUP if state.dragging.is_some() => {
            state.cancel_drag(window);
            Ok(())
        }
        WM_KEYDOWN if wparam == usize::from(VK_ESCAPE) && state.dragging.is_some() => {
            state.cancel_drag(window);
            Ok(())
        }
        WM_CLOSE => {
            state.cancel_drag(window);
            state.command(window, HIDE_PANEL)
        }
        WM_COMMAND => {
            let command = wparam as u16;
            if command == IDCANCEL as u16 && state.dragging.is_some() {
                state.cancel_drag(window);
                return 1;
            }
            if matches!(command, WORKSPACE_MENU | EDIT_MENU) {
                let mut bounds = RECT::default();
                unsafe { GetWindowRect(item(window, i32::from(command)), &mut bounds) };
                let actions = if command == WORKSPACE_MENU {
                    WORKSPACE_ACTIONS
                } else {
                    EDIT_ACTIONS
                };
                popup(
                    window,
                    POINT {
                        x: bounds.left,
                        y: bounds.bottom,
                    },
                    actions,
                )
                .and_then(|command| state.command(window, command))
            } else {
                state.command(window, command)
            }
        }
        WM_CONTEXTMENU => {
            let mut point = POINT {
                x: i32::from(lparam as u16 as i16),
                y: i32::from((lparam >> 16) as u16 as i16),
            };
            if lparam == -1 {
                unsafe { GetCursorPos(&mut point) };
            } else {
                let tree = item(window, TREE);
                let mut hit = TVHITTESTINFO {
                    pt: point,
                    ..Default::default()
                };
                unsafe { windows_sys::Win32::Graphics::Gdi::ScreenToClient(tree, &mut hit.pt) };
                let target = send(tree, TVM_HITTEST, 0, &raw mut hit as isize);
                if target != 0 {
                    send(tree, TVM_SELECTITEM, TVGN_CARET as usize, target);
                }
            }
            popup(window, point, EDIT_ACTIONS).and_then(|command| state.command(window, command))
        }
        WM_NOTIFY if lparam != 0 => {
            let notification = unsafe { &*(lparam as *const NMHDR) };
            let tree = item(window, TREE);
            if notification.hwndFrom != tree {
                return 0;
            }
            let selected = state.model.node(&state.selection(window));
            match notification.code {
                TVN_BEGINDRAGW => {
                    let event = unsafe { &*(lparam as *const NMTREEVIEWW) };
                    if let Some(source) = state.items.get(&event.itemNew.hItem).filter(|path| path.len() >= 2).cloned() {
                        unsafe { SetCapture(window) };
                        if unsafe { GetCapture() } == window {
                            state.dragging = Some(source);
                            unsafe { SetFocus(window) };
                        }
                    }
                    Ok(())
                }
                NM_DBLCLK | NM_RETURN if matches!(selected, Some(Node::File(_))) => {
                    state.command(window, OPEN_FILE)
                }
                NM_RETURN => {
                    let item = send(tree, TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
                    send(tree, TVM_EXPAND, TVE_TOGGLE as usize, item);
                    Ok(())
                }
                TVN_KEYDOWN => {
                    let key = unsafe { &*(lparam as *const NMTVKEYDOWN) }.wVKey;
                    if key == VK_ESCAPE && state.dragging.is_some() {
                        state.cancel_drag(window);
                        return 1;
                    }
                    let command = match key {
                        VK_DELETE => REMOVE,
                        VK_F2 if matches!(selected, Some(Node::Group { .. })) => RENAME,
                        VK_UP if unsafe { GetKeyState(VK_CONTROL.into()) } < 0 => MOVE_UP,
                        VK_DOWN if unsafe { GetKeyState(VK_CONTROL.into()) } < 0 => MOVE_DOWN,
                        _ => return 0,
                    };
                    state.command(window, command)
                }
                _ => return 0,
            }
        }
        _ => return 0,
    };
    if let Err(error) = result {
        crate::app::show_error(
            unsafe { GetParent(window) },
            "Project workspace operation failed",
            &error,
        );
    }
    1
}

fn panel_state(window: HWND) -> *const RefCell<PanelState> {
    if window.is_null() {
        return null();
    }
    // The owning window and all callers run on the same GUI thread.
    unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) as *const RefCell<PanelState> }
}

fn item(window: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(window, id) }
}

fn wide(value: impl AsRef<OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain([0]).collect()
}

fn send(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(name: &str, children: Vec<Node>) -> Node {
        Node::Group { name: name.into(), children }
    }

    #[test]
    fn drag_moves_nested_groups_and_rejects_cycles_roots_and_files() -> io::Result<()> {
        let file = Node::File(PathBuf::from(r"C:\fixture\source.rs"));
        let tree = ProjectTree { nodes: vec![group("project", vec![
            group("source", vec![file.clone()]),
            group("target", vec![group("nested", vec![])]),
        ])] };
        let original = tree.clone();
        for (source, target) in [
            (vec![], vec![0]), (vec![0], vec![0, 1]),
            (vec![0, 0], vec![0, 0, 0]), (vec![0, 0], vec![0, 0]),
            (vec![0, 1], vec![0, 0, 0]), (vec![0, 0], vec![]),
            (vec![0, 99], vec![0, 1]),
        ] {
            assert!(tree.move_into(&source, &target)?.is_none());
        }
        let (moved, selected) = tree.move_into(&[0, 0], &[0, 1, 0])?.expect("valid subtree move");
        assert_eq!(selected, [0, 0, 0, 0]);
        assert_eq!(moved.node(&[0, 0, 0, 0, 0]), Some(&file));
        assert_eq!(tree, original);
        let (reordered, selected) = tree.move_into(&[0, 0], &[0])?.expect("append inside same parent");
        assert_eq!(selected, [0, 1]);
        assert_eq!(reordered.node(&[0, 1, 0]), Some(&file));
        assert!(tree.move_into(&[0, 1], &[0])?.is_none());
        Ok(())
    }

    #[test]
    fn drag_checks_depth_before_committing() -> io::Result<()> {
        let mut nested = group("leaf", vec![]);
        for _ in 1..MAX_DEPTH - 1 { nested = group("nested", vec![nested]); }
        let tree = ProjectTree { nodes: vec![group("project", vec![
            group("moved", vec![Node::File(PathBuf::from(r"C:\file.rs"))]), nested,
        ])] };
        let mut destination = vec![0, 1];
        destination.extend(std::iter::repeat_n(0, MAX_DEPTH - 2));
        assert!(tree.move_into(&[0, 0], &destination).is_err());
        assert_eq!(tree.node(&[0, 0, 0]), Some(&Node::File(PathBuf::from(r"C:\file.rs"))));
        Ok(())
    }
}
