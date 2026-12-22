use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows_sys::Win32::Globalization::lstrcmpW;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use crate::session::Pane;

pub const DOCUMENT_LIST: u16 = 44070;
pub const CLOSE_SELECTED: u16 = 43501;
pub const CLOSE_OTHERS: u16 = 43502;
pub const COPY_NAMES: u16 = 43503;
pub const COPY_PATHS: u16 = 43504;
pub const TOGGLE_GROUPS: u16 = 43505;
pub const TOGGLE_EXTENSION: u16 = 43506;
pub const TOGGLE_FOLDER: u16 = 43507;
pub const SAVE_COLUMNS: u16 = 43508;
pub const CLOSE_ROW_MESSAGE: u32 = WM_APP + 34;
const SETTINGS_FILE: &str = "document-list.json";
const SETTINGS_LIMIT: u64 = 4096;

#[derive(Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
struct Options {
    grouped: bool,
    hidden: [bool; 3],
    widths: [i32; 3],
    order: [i32; 3],
}

impl Default for Options {
    fn default() -> Self {
        Self {
            grouped: true,
            hidden: [false; 3],
            widths: [130, 48, 220],
            order: [0, 1, 2],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DocumentKey {
    pub id: usize,
    pub pane: Pane,
}

#[derive(PartialEq, Eq)]
pub struct Row {
    pub key: DocumentKey,
    pub name: String,
    pub extension: String,
    pub folder: String,
    pub tab_color: Option<u8>,
}

pub enum Action {
    Activate(DocumentKey),
    New,
    Sort(usize),
    Context(Option<DocumentKey>),
}

pub struct DocumentList {
    hwnd: HWND,
    rows: Vec<Row>,
    active: Option<DocumentKey>,
    sort: Option<(usize, bool)>,
    hidden_widths: [Option<i32>; 3],
    grouped: bool,
}

impl DocumentList {
    pub fn tab_color(&self, index: usize) -> Option<u8> {
        self.rows.get(index)?.tab_color
    }

    pub fn has_tab_colors(&self) -> bool {
        self.rows.iter().any(|row| row.tab_color.is_some())
    }

    pub fn create(owner: HWND, instance: HINSTANCE) -> io::Result<Self> {
        let controls = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_LISTVIEW_CLASSES,
        };
        if unsafe { InitCommonControlsEx(&controls) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                WC_LISTVIEWW,
                w!("Document List"),
                WS_CHILD | WS_TABSTOP | WS_CLIPSIBLINGS | LVS_REPORT | LVS_SHOWSELALWAYS,
                0,
                0,
                0,
                0,
                owner,
                null_mut(),
                instance,
                null(),
            )
        };
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }
        if unsafe { SetWindowSubclass(hwnd, Some(list_proc), 1, owner as usize) } == 0 {
            unsafe { DestroyWindow(hwnd) };
            return Err(io::Error::other("Could not subclass the Document List"));
        }
        send(
            hwnd,
            LVM_SETEXTENDEDLISTVIEWSTYLE,
            0,
            (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_HEADERDRAGDROP) as isize,
        );
        let options = crate::identity::profile_dir()
            .and_then(|profile| read_options(&profile).ok())
            .unwrap_or_default();
        for (index, name) in ["Name", "Ext.", "Folder"]
            .into_iter()
            .enumerate()
        {
            let mut title = wide(crate::ui_text::tr(name).as_ref());
            let mut column = LVCOLUMNW {
                mask: LVCF_TEXT | LVCF_WIDTH,
                pszText: title.as_mut_ptr(),
                cx: if options.hidden[index] { 0 } else { options.widths[index] },
                ..Default::default()
            };
            if send(hwnd, LVM_INSERTCOLUMNW, index, (&raw mut column) as isize) < 0 {
                return Err(io::Error::other(
                    "Could not create the Document List columns",
                ));
            }
        }
        send(hwnd, LVM_SETCOLUMNORDERARRAY, 3, options.order.as_ptr() as isize);
        for (pane, label) in [
            (Pane::Primary, "Primary View"),
            (Pane::Secondary, "Secondary View"),
        ] {
            let mut name = wide(crate::ui_text::tr(label).as_ref());
            let group = LVGROUP {
                cbSize: size_of::<LVGROUP>() as u32,
                mask: LVGF_GROUPID | LVGF_STATE | LVGF_HEADER,
                pszHeader: name.as_mut_ptr(),
                cchHeader: (name.len() - 1) as i32,
                iGroupId: pane as i32,
                stateMask: LVGS_COLLAPSIBLE,
                state: LVGS_COLLAPSIBLE,
                ..Default::default()
            };
            if send(
                hwnd,
                LVM_INSERTGROUP,
                usize::MAX,
                (&raw const group) as isize,
            ) < 0
            {
                unsafe { DestroyWindow(hwnd) };
                return Err(io::Error::other(
                    "Could not create the Document List groups",
                ));
            }
        }
        if options.grouped {
            send(hwnd, LVM_ENABLEGROUPVIEW, 1, 0);
        }
        Ok(Self {
            hwnd,
            rows: Vec::new(),
            active: None,
            sort: None,
            hidden_widths: std::array::from_fn(|index| options.hidden[index].then_some(options.widths[index])),
            grouped: options.grouped,
        })
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn key_at(&self, index: usize) -> Option<DocumentKey> {
        self.rows.get(index).map(|row| row.key)
    }

    pub fn groups_enabled(&self) -> bool {
        self.grouped
    }

    pub fn toggle_groups(&mut self) -> io::Result<()> {
        let grouped = !self.grouped;
        let set = |grouped| send(self.hwnd, LVM_ENABLEGROUPVIEW, usize::from(grouped), 0) >= 0;
        if !set(grouped) {
            return Err(io::Error::other("Could not change Document List grouping"));
        }
        if let Some(profile) = crate::identity::profile_dir()
            && let Err(error) = write_options(&profile, &Options { grouped, ..self.options() })
        {
            set(self.grouped);
            return Err(error);
        }
        self.grouped = grouped;
        Ok(())
    }

    pub fn set_column_hidden(&mut self, column: usize, hidden: bool) -> bool {
        let Some(saved) = self.hidden_widths.get_mut(column) else {
            return false;
        };
        if hidden == saved.is_some() {
            return true;
        }
        let width = send(self.hwnd, LVM_GETCOLUMNWIDTH, column, 0) as i32;
        let new_width = if hidden { 0 } else { saved.unwrap_or(width) };
        if send(self.hwnd, LVM_SETCOLUMNWIDTH, column, new_width as isize) == 0 {
            return false;
        }
        let previous = *saved;
        *saved = hidden.then_some(width.max(8));
        if self.save_options().is_err() {
            self.hidden_widths[column] = previous;
            send(self.hwnd, LVM_SETCOLUMNWIDTH, column, width as isize);
            return false;
        }
        true
    }

    pub fn column_hidden(&self, column: usize) -> bool {
        self.hidden_widths.get(column).is_some_and(Option::is_some)
    }

    fn options(&self) -> Options {
        let mut order = [0, 1, 2];
        send(self.hwnd, LVM_GETCOLUMNORDERARRAY, 3, order.as_mut_ptr() as isize);
        Options {
            grouped: self.grouped,
            hidden: self.hidden_widths.map(|width| width.is_some()),
            widths: std::array::from_fn(|index| self.hidden_widths[index]
                .unwrap_or_else(|| send(self.hwnd, LVM_GETCOLUMNWIDTH, index, 0) as i32).clamp(8, 16_384)),
            order,
        }
    }

    pub fn save_options(&self) -> io::Result<()> {
        if let Some(profile) = crate::identity::profile_dir() {
            write_options(&profile, &self.options())?;
        }
        Ok(())
    }

    pub fn sort_by(&mut self, column: usize) {
        self.sort = match self.sort {
            Some((current, true)) if column == current => Some((column, false)),
            Some((current, false)) if column == current => None,
            _ => Some((column, true)),
        };
    }

    pub fn selected(&self) -> Vec<DocumentKey> {
        let mut selected = Vec::new();
        let mut previous = usize::MAX;
        while let Ok(index) = usize::try_from(send(
            self.hwnd,
            LVM_GETNEXTITEM,
            previous,
            LVNI_SELECTED as isize,
        )) {
            let Some(row) = self.rows.get(index) else {
                break;
            };
            selected.push(row.key);
            previous = index;
        }
        selected
    }

    pub fn refresh(&mut self, mut rows: Vec<Row>, active: DocumentKey) {
        if let Some((column, ascending)) = self.sort {
            let mut ordered: Vec<_> = rows
                .into_iter()
                .map(|row| {
                    let key = wide(match column {
                        1 => &row.extension,
                        2 => &row.folder,
                        _ => &row.name,
                    });
                    (row, key)
                })
                .collect();
            ordered.sort_by(|(_, left), (_, right)| {
                let order = unsafe { lstrcmpW(left.as_ptr(), right.as_ptr()) }.cmp(&0);
                if ascending { order } else { order.reverse() }
            });
            rows = ordered.into_iter().map(|(row, _)| row).collect();
        }
        let rebuild = self.rows != rows;
        if !rebuild && self.active == Some(active) {
            return;
        }
        let same_document = self.active == Some(active);
        let selection = if same_document {
            self.selected()
        } else {
            vec![active]
        };
        let focused = if same_document {
            usize::try_from(send(
                self.hwnd,
                LVM_GETNEXTITEM,
                usize::MAX,
                LVNI_FOCUSED as isize,
            ))
            .ok()
            .and_then(|index| self.key_at(index))
        } else {
            Some(active)
        };
        let redraw = unsafe { GetWindowLongW(self.hwnd, GWL_STYLE) } as u32 & WS_VISIBLE != 0;
        if redraw {
            send(self.hwnd, WM_SETREDRAW, 0, 0);
        }
        if rebuild {
            send(self.hwnd, LVM_DELETEALLITEMS, 0, 0);
            self.rows = rows;
            for (index, row) in self.rows.iter().enumerate() {
                self.insert(index, row);
            }
        }
        self.active = Some(active);
        let mut item = LVITEMW {
            stateMask: LVIS_SELECTED | LVIS_FOCUSED,
            ..Default::default()
        };
        send(
            self.hwnd,
            LVM_SETITEMSTATE,
            usize::MAX,
            (&raw mut item) as isize,
        );
        for (index, row) in self.rows.iter().enumerate() {
            item.state = 0;
            if selection.contains(&row.key) {
                item.state |= LVIS_SELECTED;
            }
            if focused == Some(row.key) {
                item.state |= LVIS_FOCUSED;
                send(self.hwnd, LVM_SETSELECTIONMARK, 0, index as isize);
            }
            if item.state != 0 {
                send(self.hwnd, LVM_SETITEMSTATE, index, (&raw mut item) as isize);
            }
            if !same_document && row.key == active {
                send(self.hwnd, LVM_ENSUREVISIBLE, index, 0);
            }
        }
        if redraw {
            send(self.hwnd, WM_SETREDRAW, 1, 0);
            unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(self.hwnd, null(), 1) };
        }
    }

    fn insert(&self, index: usize, row: &Row) {
        let mut title = wide(&row.name);
        let mut item = LVITEMW {
            mask: LVIF_TEXT | LVIF_GROUPID,
            iItem: index as i32,
            pszText: title.as_mut_ptr(),
            iGroupId: row.key.pane as i32,
            ..Default::default()
        };
        if send(self.hwnd, LVM_INSERTITEMW, 0, (&raw mut item) as isize) < 0 {
            return;
        }
        for (column, value) in [(1, &row.extension), (2, &row.folder)] {
            let mut text = wide(value);
            item.iSubItem = column;
            item.pszText = text.as_mut_ptr();
            send(self.hwnd, LVM_SETITEMTEXTW, index, (&raw mut item) as isize);
        }
    }

    /// lparam must be a synchronous WM_NOTIFY from this list control.
    pub unsafe fn notification(&self, code: u32, lparam: isize) -> Option<Action> {
        match code {
            NM_CLICK | NM_DBLCLK => {
                let event = unsafe { &*(lparam as *const NMITEMACTIVATE) };
                if code == NM_DBLCLK {
                    return (event.iItem < 0).then_some(Action::New);
                }
                if event.uKeyFlags & (LVKF_CONTROL | LVKF_SHIFT) != 0 {
                    return None;
                }
                self.rows
                    .get(usize::try_from(event.iItem).ok()?)
                    .map(|row| Action::Activate(row.key))
            }
            NM_RETURN => {
                let index = send(self.hwnd, LVM_GETSELECTIONMARK, 0, 0);
                self.rows
                    .get(usize::try_from(index).ok()?)
                    .map(|row| Action::Activate(row.key))
            }
            LVN_COLUMNCLICK => {
                let event = unsafe { &*(lparam as *const NMLISTVIEW) };
                usize::try_from(event.iSubItem).ok().map(Action::Sort)
            }
            NM_RCLICK => {
                let event = unsafe { &*(lparam as *const NMITEMACTIVATE) };
                let key = usize::try_from(event.iItem).ok().and_then(|index| self.key_at(index));
                let selection = self.selected();
                Some(Action::Context(key.filter(|_| selection.len() == 1)))
            }
            _ => None,
        }
    }
}

fn read_options(profile: &Path) -> io::Result<Options> {
    let file = match File::open(profile.join(SETTINGS_FILE)) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return crate::shortcuts_xml::read_profile(profile, "config.xml", |root| {
                let mut options = Options::default();
                if let Some(configs) = root.children("GUIConfigs").next() {
                    for config in configs.children("GUIConfig") {
                        if config.attribute("name")?.as_deref() == Some("MISC") {
                            options.grouped =
                                config.attribute("fileSwitcherNoGroups")?.as_deref() != Some("yes");
                            for (column, hidden, width) in [
                                (1, "fileSwitcherWithoutExtColumn", "fileSwitcherExtWidth"),
                                (2, "fileSwitcherWithoutPathColumn", "fileSwitcherPathWidth"),
                            ] {
                                options.hidden[column] = config.attribute(hidden)?.as_deref() == Some("yes");
                                if let Some(value) = config.attribute(width)?
                                    && let Ok(value) = value.parse::<i32>()
                                    && (8..=16_384).contains(&value)
                                {
                                    options.widths[column] = value;
                                }
                            }
                        }
                    }
                }
                Ok(options)
            });
        }
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(SETTINGS_LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > SETTINGS_LIMIT {
        return Err(io::Error::other(
            "Document List settings exceed their size limit",
        ));
    }
    let options: Options = serde_json::from_slice(&bytes)?;
    let mut order = options.order;
    order.sort_unstable();
    if order != [0, 1, 2] || options.hidden[0] || options.widths.iter().any(|width| !(8..=16_384).contains(width)) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid Document List columns"));
    }
    Ok(options)
}

fn write_options(profile: &Path, options: &Options) -> io::Result<()> {
    fs::create_dir_all(profile)?;
    let _lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(profile.join("document-list.lock"))?;
    crate::document::save(
        &profile.join(SETTINGS_FILE),
        &serde_json::to_string(options)?,
        crate::document::Encoding::Utf8,
    )
}

unsafe extern "system" fn list_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    owner: usize,
) -> isize {
    if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(hwnd, Some(list_proc), subclass) };
    } else if message == WM_NOTIFY && lparam != 0 {
        let header = unsafe { &*(lparam as *const NMHDR) };
        if matches!(header.code, HDN_ENDTRACKW | HDN_ENDTRACKA | HDN_ENDDRAG) {
            // The header's default procedure commits the new size/order after
            // this notification. Persist it on the next owner message.
            unsafe { PostMessageW(owner as HWND, WM_COMMAND, SAVE_COLUMNS.into(), 0) };
        }
    } else if message == WM_MBUTTONUP {
        let mut hit = LVHITTESTINFO::default();
        hit.pt.x = i32::from(lparam as i16);
        hit.pt.y = i32::from((lparam >> 16) as i16);
        let index = send(hwnd, LVM_HITTEST, 0, (&raw mut hit) as isize);
        if let Ok(index) = usize::try_from(index) {
            return send(owner as HWND, CLOSE_ROW_MESSAGE, index, hwnd as isize);
        }
    }
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

fn send(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(hwnd, message, wparam, lparam) }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_preferences_import_legacy_and_round_trip_with_groups() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("notex-document-columns-{}-{:?}", std::process::id(), std::thread::current().id()));
        fs::create_dir_all(&root)?;
        let result = (|| -> io::Result<()> {
            fs::write(root.join("config.xml"), concat!(
                "<NotepadPlus><GUIConfigs><GUIConfig name='MISC' fileSwitcherNoGroups='yes' ",
                "fileSwitcherWithoutExtColumn='yes' fileSwitcherExtWidth='73' ",
                "fileSwitcherWithoutPathColumn='no' fileSwitcherPathWidth='191'/></GUIConfigs></NotepadPlus>"))?;
            let mut options = read_options(&root)?;
            assert!(!options.grouped);
            assert_eq!(options.hidden, [false, true, false]);
            assert_eq!(options.widths, [130, 73, 191]);
            options.order = [2, 0, 1];
            write_options(&root, &options)?;
            assert_eq!(read_options(&root)?, options);
            fs::write(root.join(SETTINGS_FILE), r#"{"grouped":true}"#)?;
            assert_eq!(read_options(&root)?, Options::default());
            for invalid in [r#"{"order":[0,0,1]}"#, r#"{"widths":[130,-1,220]}"#, r#"{"hidden":[true,false,false]}"#] {
                fs::write(root.join(SETTINGS_FILE), invalid)?;
                assert!(read_options(&root).is_err());
            }
            Ok(())
        })();
        fs::remove_dir_all(root)?;
        result
    }
}
