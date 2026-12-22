mod export;
mod header;
mod parser;

pub use export::export_headless;

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    io,
    path::PathBuf,
    ptr::{null, null_mut},
    rc::Rc,
};

use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND, RECT},
    Graphics::Gdi::InvalidateRect,
    UI::{
        Controls::*,
        Input::KeyboardAndMouse::{GetFocus, SetFocus},
        WindowsAndMessaging::*,
    },
};
use windows_sys::core::w;

use crate::{dark_mode, editor::Editor};

use header::Header;
use parser::Symbol;

pub const FOCUS_COMMAND: u16 = 44108;

const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_LINEFROMPOSITION: u32 = 2166;

/// A native tree of symbols in the active document. The parent owns the HWND.
pub struct FunctionList {
    tree: HWND,
    header: Header,
    symbols: RefCell<Vec<Symbol>>,
    empty_label: Cell<&'static str>,
    active_document: Cell<Option<usize>>,
    inactive_views: RefCell<BTreeMap<usize, DocumentView>>,
    tree_state: RefCell<TreeState>,
    projected_flat: Cell<Option<bool>>,
    visible_symbols: RefCell<Vec<(usize, HTREEITEM)>>,
    marked_item: Cell<Option<HTREEITEM>>,
    rule_directories: Vec<PathBuf>,
    cached_rule: RefCell<Option<CachedRule>>,
}

pub enum Action {
    Render,
    Reload,
    Options,
}

const QUERY_UNITS: usize = 260;

#[derive(Default)]
struct TreeState {
    selected: [Option<usize>; 2],
    collapsed: BTreeSet<usize>,
}

#[derive(Default)]
struct DocumentView {
    query: Vec<u16>,
    sorted: bool,
    tree: TreeState,
}

struct CachedRule {
    language: isize,
    user_language: Option<String>,
    xml: Option<Rc<str>>,
}

impl FunctionList {
    pub fn create(parent: HWND, instance: HINSTANCE) -> io::Result<Self> {
        let classes = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_TREEVIEW_CLASSES,
        };
        if unsafe { InitCommonControlsEx(&classes) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let create = |class, label, style, extended| {
            let control = unsafe {
                CreateWindowExW(
                    extended,
                    class,
                    label,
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
            if control.is_null() {
                Err(io::Error::last_os_error())
            } else {
                Ok(control)
            }
        };
        let tree = create(
            WC_TREEVIEWW,
            w!("Function List"),
            TVS_HASBUTTONS | TVS_LINESATROOT | TVS_SHOWSELALWAYS | TVS_FULLROWSELECT,
            0,
        )?;
        let header = Header::create(parent, instance, tree)?;
        Ok(Self {
            tree,
            header,
            symbols: RefCell::default(),
            empty_label: Cell::new("No functions found"),
            active_document: Cell::default(),
            inactive_views: RefCell::default(),
            tree_state: RefCell::default(),
            projected_flat: Cell::default(),
            visible_symbols: RefCell::default(),
            marked_item: Cell::default(),
            rule_directories: export::rule_directories(crate::identity::profile_dir().as_deref()),
            cached_rule: RefCell::default(),
        })
    }

    pub fn hwnd(&self) -> HWND {
        self.tree
    }

    pub fn focus(&self) {
        unsafe { SetFocus(self.tree) };
    }

    pub fn mark_current(&self, document: usize, editor: HWND) {
        if self.active_document.get() != Some(document) || self.projected_flat.get() != Some(false)
        {
            return;
        }
        let focus = unsafe { GetFocus() };
        if focus == self.tree || focus == self.header.filter {
            return;
        }
        let caret = send(editor, SCI_GETCURRENTPOS, 0, 0).max(0) as usize;
        let line = send(editor, SCI_LINEFROMPOSITION, caret, 0).max(0) as usize;
        let symbols = self.visible_symbols.borrow();
        let next = symbols.partition_point(|&(position, _)| {
            send(editor, SCI_LINEFROMPOSITION, position, 0) <= line as isize
        });
        let item = next.checked_sub(1).map_or(0, |index| symbols[index].1);
        drop(symbols);
        if self.marked_item.replace(Some(item)) != Some(item) {
            send(self.tree, TVM_SELECTITEM, TVGN_CARET as usize, item);
        }
    }

    pub fn controls(&self) -> [HWND; 5] {
        [
            self.tree,
            self.header.filter,
            self.header.sort,
            self.header.reload,
            self.header.options,
        ]
    }

    pub fn appearance(&self, theme: &dark_mode::Theme) {
        theme.apply_control(self.tree);
        self.header.appearance(theme);
    }

    pub fn layout(&self, bounds: RECT, dpi: u32, visible: bool) {
        let tree_top = self.header.layout(bounds, dpi, visible);
        unsafe { ShowWindow(self.tree, if visible { SW_SHOWNA } else { SW_HIDE }) };
        if !visible {
            return;
        }
        crate::workbench::move_child(
            self.tree,
            bounds.left,
            bounds.top + tree_top,
            bounds.right - bounds.left,
            bounds.bottom - bounds.top - tree_top,
        );
    }

    pub fn action(&self, wparam: usize, lparam: isize) -> Option<Action> {
        let source = lparam as HWND;
        let notification = (wparam >> 16) as u32;
        if source == self.header.filter && notification == EN_CHANGE
            || source == self.header.sort && notification == BN_CLICKED
        {
            Some(Action::Render)
        } else if source == self.header.reload && notification == BN_CLICKED {
            Some(Action::Reload)
        } else if source == self.header.options && notification == BN_CLICKED {
            Some(Action::Options)
        } else {
            None
        }
    }

    pub fn choose_default_order(&self, owner: HWND, sorted: bool) -> io::Result<bool> {
        let mut bounds = RECT::default();
        if unsafe { GetWindowRect(self.header.options, &mut bounds) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let menu = crate::dark_mode::create_popup_menu();
        if menu.is_null() {
            return Err(io::Error::last_os_error());
        }
        let flags = MF_STRING | if sorted { MF_CHECKED } else { MF_UNCHECKED };
        let added =
            unsafe { AppendMenuW(menu, flags, 1, w!("Sort functions (A to Z) by default")) };
        let result = if added == 0 {
            Err(io::Error::last_os_error())
        } else {
            crate::ui_text::translate_menu(menu);
            Ok(unsafe {
                TrackPopupMenuEx(
                    menu,
                    TPM_NONOTIFY | TPM_RETURNCMD,
                    bounds.left,
                    bounds.bottom,
                    owner,
                    null(),
                )
            } == 1)
        };
        unsafe { DestroyMenu(menu) };
        result
    }

    pub fn activate_document(&self, id: usize, default_sorted: bool) {
        let previous = self.active_document.replace(Some(id));
        if previous == Some(id) {
            return;
        }
        let mut inactive = self.inactive_views.borrow_mut();
        if let Some(previous) = previous {
            self.remember_tree();
            inactive.insert(
                previous,
                DocumentView {
                    query: self.query(),
                    sorted: self.sorted(),
                    tree: self.tree_state.take(),
                },
            );
        }
        let DocumentView {
            mut query,
            sorted,
            tree,
        } = inactive.remove(&id).unwrap_or_else(|| DocumentView {
            sorted: default_sorted,
            ..Default::default()
        });
        drop(inactive);
        self.tree_state.replace(tree);
        self.projected_flat.set(None);
        self.visible_symbols.borrow_mut().clear();
        self.marked_item.set(None);
        self.symbols.borrow_mut().clear();
        query.push(0);
        unsafe { SetWindowTextW(self.header.filter, query.as_ptr()) };
        let checked = if sorted { BST_CHECKED } else { BST_UNCHECKED };
        send(self.header.sort, BM_SETCHECK, checked as usize, 0);
    }

    pub fn forget_document(&self, id: usize) {
        self.inactive_views.borrow_mut().remove(&id);
        if self.active_document.get() == Some(id) {
            self.active_document.set(None);
            self.projected_flat.set(None);
        }
    }

    pub fn clear_cached_rule(&self) {
        self.cached_rule.replace(None);
    }

    /// The worker must already be attached to the active document.
    pub fn refresh(&self, worker: &Editor, lang_id: isize) -> io::Result<()> {
        self.refresh_parser(worker, lang_id, None)
    }

    pub fn refresh_user_language(&self, worker: &Editor, name: &str) -> io::Result<()> {
        self.refresh_parser(worker, 0, Some(name))
    }

    fn rule(&self, language: isize, user_language: Option<&str>) -> io::Result<Option<Rc<str>>> {
        if let Some(rule) = self.cached_rule.borrow().as_ref()
            && rule.language == language
            && rule.user_language.as_deref() == user_language
        {
            return Ok(rule.xml.clone());
        }
        let xml = export::load_rule(&self.rule_directories, language, user_language)?
            .map(|xml| Rc::<str>::from(xml.as_ref()));
        self.cached_rule.replace(Some(CachedRule {
            language,
            user_language: user_language.map(str::to_owned),
            xml: xml.clone(),
        }));
        Ok(xml)
    }

    fn refresh_parser(
        &self,
        worker: &Editor,
        language: isize,
        user_language: Option<&str>,
    ) -> io::Result<()> {
        let xml = self.rule(language, user_language);
        match xml.and_then(|xml| xml.map(|xml| parser::symbols(worker, &xml)).transpose()) {
            Ok(Some(symbols)) => self.set_symbols(symbols, "No functions found"),
            Ok(None) => self.set_symbols(Vec::new(), "No function parser for this language"),
            Err(error) => {
                let _ = self.set_symbols(Vec::new(), "Could not parse the document");
                Err(error)
            }
        }
    }

    fn set_symbols(&self, symbols: Vec<Symbol>, empty_label: &'static str) -> io::Result<()> {
        self.symbols.replace(symbols);
        self.empty_label.set(empty_label);
        self.render()
    }

    fn query(&self) -> Vec<u16> {
        let mut buffer = [0; QUERY_UNITS];
        let length =
            unsafe { GetWindowTextW(self.header.filter, buffer.as_mut_ptr(), QUERY_UNITS as i32) };
        buffer[..length as usize].to_vec()
    }

    fn sorted(&self) -> bool {
        send(self.header.sort, BM_GETCHECK, 0, 0) == BST_CHECKED as isize
    }

    pub fn render(&self) -> io::Result<()> {
        self.remember_tree();
        let query = String::from_utf16_lossy(&self.query()).to_lowercase();
        let symbols = self.symbols.borrow();
        let visible: Vec<_> = symbols
            .iter()
            .filter(|symbol| query.is_empty() || symbol.name.to_lowercase().contains(&query))
            .collect();
        let empty_label = if !query.is_empty() && !symbols.is_empty() {
            "No matching functions"
        } else {
            self.empty_label.get()
        };
        let flat = !query.is_empty();
        let result = self.replace_items(&visible, &crate::ui_text::tr(empty_label), flat);
        self.projected_flat.set(result.is_ok().then_some(flat));
        result
    }

    fn remember_tree(&self) {
        let Some(flat) = self.projected_flat.get() else {
            return;
        };
        let mut state = self.tree_state.borrow_mut();
        let selected = send(self.tree, TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
        state.selected[usize::from(flat)] = self.item_position(selected);
        if flat {
            return;
        }
        state.collapsed.clear();
        let mut item = send(self.tree, TVM_GETNEXTITEM, TVGN_ROOT as usize, 0);
        while item != 0 {
            if send(self.tree, TVM_GETNEXTITEM, TVGN_CHILD as usize, item) != 0
                && send(
                    self.tree,
                    TVM_GETITEMSTATE,
                    item as usize,
                    TVIS_EXPANDED as isize,
                ) & TVIS_EXPANDED as isize
                    == 0
                && let Some(position) = self.item_position(item)
            {
                state.collapsed.insert(position);
            }
            item = send(self.tree, TVM_GETNEXTITEM, TVGN_NEXT as usize, item);
        }
    }

    pub fn selected_position(&self) -> Option<usize> {
        let item = send(self.tree, TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
        self.leaf_position(item)
    }

    fn leaf_position(&self, item: HTREEITEM) -> Option<usize> {
        if item == 0 || send(self.tree, TVM_GETNEXTITEM, TVGN_CHILD as usize, item) != 0 {
            return None;
        }
        self.item_position(item)
    }

    fn item_position(&self, item: HTREEITEM) -> Option<usize> {
        if item == 0 {
            return None;
        }
        let mut data = TVITEMW {
            mask: TVIF_PARAM,
            hItem: item,
            ..Default::default()
        };
        if send(self.tree, TVM_GETITEMW, 0, (&raw mut data) as isize) == 0 {
            return None;
        }
        usize::try_from(data.lParam).ok()
    }

    fn replace_items(&self, symbols: &[&Symbol], empty_label: &str, flat: bool) -> io::Result<()> {
        // Only disable redraw for a visible control: WM_SETREDRAW can otherwise
        // change its visibility, which is managed by the parent pane.
        let visible = unsafe { GetWindowLongW(self.tree, GWL_STYLE) as u32 & WS_VISIBLE != 0 };
        if visible {
            send(self.tree, WM_SETREDRAW, 0, 0);
        }
        self.visible_symbols.borrow_mut().clear();
        self.marked_item.set(None);
        send(self.tree, TVM_DELETEITEM, 0, TVI_ROOT);
        let result = self.insert_items(symbols, empty_label, flat, &self.tree_state.borrow());
        if visible {
            send(self.tree, WM_SETREDRAW, 1, 0);
            unsafe { InvalidateRect(self.tree, std::ptr::null(), 1) };
        }
        result
    }

    fn insert_items(
        &self,
        symbols: &[&Symbol],
        empty_label: &str,
        flat: bool,
        state: &TreeState,
    ) -> io::Result<()> {
        let selected = state.selected[usize::from(flat)];
        if symbols.is_empty() {
            self.insert(TVI_ROOT, empty_label, None)?;
            return Ok(());
        }

        let mut groups = BTreeMap::new();
        let mut selected_item = None;
        let mut visible_symbols = Vec::with_capacity(symbols.len());
        for symbol in symbols {
            let parent = if let Some(group) = symbol.group.as_ref().filter(|_| !flat) {
                if let Some(&(item, _)) = groups.get(group.name.as_str()) {
                    item
                } else {
                    let item = self.insert(TVI_ROOT, &group.name, Some(group.position))?;
                    if Some(group.position) == selected {
                        selected_item = Some(item);
                    }
                    groups.insert(group.name.as_str(), (item, group.position));
                    item
                }
            } else {
                TVI_ROOT
            };
            let item = self.insert(parent, &symbol.name, symbol.position)?;
            if let Some(position) = symbol.position {
                visible_symbols.push((position, item));
                if Some(position) == selected {
                    selected_item = Some(item);
                }
            }
        }
        let sorted = self.sorted();
        if sorted {
            send(self.tree, TVM_SORTCHILDREN, 0, TVI_ROOT);
        }
        for &(item, position) in groups.values() {
            if sorted {
                send(self.tree, TVM_SORTCHILDREN, 0, item);
            }
            if !state.collapsed.contains(&position) {
                send(self.tree, TVM_EXPAND, TVE_EXPAND as usize, item);
            }
        }
        if let Some(item) = selected_item {
            send(self.tree, TVM_SELECTITEM, TVGN_CARET as usize, item);
        }
        visible_symbols.sort_by_key(|(position, _)| *position);
        self.visible_symbols.replace(visible_symbols);
        Ok(())
    }

    fn insert(
        &self,
        parent: HTREEITEM,
        label: &str,
        position: Option<usize>,
    ) -> io::Result<HTREEITEM> {
        let mut text: Vec<u16> = label.encode_utf16().chain([0]).collect();
        let item = TVINSERTSTRUCTW {
            hParent: parent,
            hInsertAfter: TVI_LAST,
            Anonymous: TVINSERTSTRUCTW_0 {
                item: TVITEMW {
                    mask: TVIF_TEXT | TVIF_PARAM,
                    pszText: text.as_mut_ptr(),
                    lParam: position.map_or(-1, |position| position as isize),
                    ..Default::default()
                },
            },
        };
        let item = send(self.tree, TVM_INSERTITEMW, 0, (&raw const item) as isize);
        if item == 0 {
            return Err(io::Error::other("Could not insert a function list item"));
        }
        Ok(item)
    }
}

fn send(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(hwnd, message, wparam, lparam) }
}
