use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Graphics::Gdi::{COLOR_GRAYTEXT, COLOR_WINDOWTEXT, GetSysColor, HBITMAP};
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy)]
#[repr(i32)]
pub enum Builtin {
    New,
    Open,
    Save,
    SaveAll,
    Close,
    CloseAll,
    Print,
    Cut,
    Copy,
    Paste,
    Undo,
    Redo,
    Find,
    Replace,
    ZoomIn,
    ZoomOut,
    SyncVertical,
    SyncHorizontal,
    Wrap,
    AllCharacters,
    IndentGuide,
    UserLanguage,
    DocumentMap,
    DocumentList,
    FunctionList,
    Workspace,
    Monitoring,
    StartRecord,
    StopRecord,
    PlayRecord,
    RunMultiple,
    SaveRecord,
}

const BUILTIN_COUNT: usize = Builtin::SaveRecord as usize + 1;
const CUSTOM_DISABLED: u32 = 0xfc000f8c;
const FILENAMES: [&str; BUILTIN_COUNT] = [
    "new",
    "open",
    "save",
    "save-all",
    "close",
    "close-all",
    "print",
    "cut",
    "copy",
    "paste",
    "undo",
    "redo",
    "find",
    "replace",
    "zoom-in",
    "zoom-out",
    "sync-vertical",
    "sync-horizontal",
    "word-wrap",
    "all-chars",
    "indent-guide",
    "udl-dlg",
    "doc-map",
    "doc-list",
    "function-list",
    "folder-as-workspace",
    "monitoring",
    "record",
    "stop-record",
    "playback",
    "playback-multiple",
    "save-macro",
];

#[derive(Default)]
pub struct Overrides {
    normal: [Option<PathBuf>; BUILTIN_COUNT],
    disabled: [Option<PathBuf>; BUILTIN_COUNT],
}

impl Overrides {
    pub fn load(profile: &Path) -> io::Result<Self> {
        crate::shortcuts_xml::read_profile(profile, "toolbarButtonsConf.xml", |root| {
            let Some(icons) = root.children("ToolBarIcons").next() else {
                return Ok(Self::default());
            };
            let folder = icons.attribute("icoFolderName")?.unwrap_or_default();
            let folder = if folder.is_empty() {
                "default"
            } else {
                &folder
            };
            let path = Path::new(folder);
            if !matches!(path.components().next(), Some(Component::Normal(name)) if name == path.as_os_str())
            {
                return Ok(Self::default());
            }
            let folder = profile.join("toolbarIcons").join(path);
            let icon = |name: &str, suffix: &str| {
                crate::session_xml::existing_local_file(&folder.join(format!("{name}{suffix}.ico")))
            };
            Ok(Self {
                normal: std::array::from_fn(|index| icon(FILENAMES[index], "")),
                disabled: std::array::from_fn(|index| {
                    if CUSTOM_DISABLED & (1 << index) != 0 {
                        icon(FILENAMES[index], "_disabled")
                    } else {
                        None
                    }
                }),
            })
        })
    }

    pub fn choice(&self, choice: Choice) -> Choice {
        if choice == Choice::Standard
            && self
                .normal
                .iter()
                .chain(&self.disabled)
                .any(Option::is_some)
        {
            Choice::Small
        } else {
            choice
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[repr(u8)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Small = 0,
    Large = 1,
    Small2 = 2,
    Large2 = 3,
    #[default]
    Standard = 4,
}

impl Choice {
    pub const CHOICES: [Self; 5] = [
        Self::Small,
        Self::Large,
        Self::Small2,
        Self::Large2,
        Self::Standard,
    ];

    pub fn from_legacy(value: &str) -> Self {
        match value.trim() {
            "small" => Self::Small,
            "large" => Self::Large,
            "small2" => Self::Small2,
            "large2" => Self::Large2,
            _ => Self::Standard,
        }
    }

    pub fn button_size(self) -> i32 {
        match self {
            Self::Large | Self::Large2 => 42,
            _ => 26,
        }
    }

    pub fn icon_size(self, dpi: u32) -> i32 {
        let logical = match self {
            Self::Large | Self::Large2 => 32,
            _ => 16,
        };
        crate::dpi::scale(logical, dpi).max(1)
    }

    fn stroke(self) -> f32 {
        if matches!(self, Self::Small2 | Self::Large2) {
            2.4
        } else {
            1.7
        }
    }
}

pub struct Icon(HICON);

impl Icon {
    fn new(handle: HICON) -> io::Result<Self> {
        if handle.is_null() {
            Err(io::Error::other("Could not load a toolbar icon"))
        } else {
            Ok(Self(handle))
        }
    }

    pub fn copy(handle: HICON) -> Option<Self> {
        Self::new(unsafe { CopyIcon(handle) }).ok()
    }

    pub fn from_bitmap(bitmap: HBITMAP) -> io::Result<Self> {
        Self::from_bitmap_with_size(bitmap, 16)
    }

    fn from_bitmap_with_size(bitmap: HBITMAP, size: i32) -> io::Result<Self> {
        let images = Images::new(size, 1)?;
        if bitmap.is_null() || unsafe { ImageList_AddMasked(images.0, bitmap, 0x00ff_00ff) } < 0 {
            return Err(io::Error::other("Could not copy the toolbar bitmap"));
        }
        Self::new(unsafe { ImageList_GetIcon(images.0, 0, ILD_NORMAL) })
    }

    fn file(path: &Path, pixels: i32) -> Option<Self> {
        let path = crate::session_xml::existing_local_file(path)?;
        let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        Self::new(unsafe {
            LoadImageW(
                std::ptr::null_mut(),
                name.as_ptr(),
                IMAGE_ICON,
                pixels,
                pixels,
                LR_LOADFROMFILE,
            ) as HICON
        })
        .ok()
    }

    fn scaled(&self, pixels: i32) -> io::Result<Self> {
        Self::new(unsafe { CopyImage(self.0, IMAGE_ICON, pixels, pixels, 0) } as HICON)
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        unsafe { DestroyIcon(self.0) };
    }
}

pub struct Images(HIMAGELIST);

impl Images {
    fn new(size: i32, count: usize) -> io::Result<Self> {
        let images =
            unsafe { ImageList_Create(size, size, ILC_COLOR32 | ILC_MASK, count as i32, 4) };
        if images == 0 {
            Err(io::Error::other("Could not create a toolbar image list"))
        } else {
            Ok(Self(images))
        }
    }

    pub fn handle(&self) -> HIMAGELIST {
        self.0
    }

    pub fn remove(&self, index: i32) {
        unsafe { ImageList_Remove(self.0, index) };
    }

    pub fn append_scaled(&self, icon: &Icon, pixels: i32) -> io::Result<i32> {
        self.append(&icon.scaled(pixels)?)
    }

    fn append(&self, icon: &Icon) -> io::Result<i32> {
        self.append_handle(icon.0)
    }

    fn append_handle(&self, icon: HICON) -> io::Result<i32> {
        let index = unsafe { ImageList_ReplaceIcon(self.0, -1, icon) };
        if index < 0 {
            Err(io::Error::other("Could not add a toolbar icon"))
        } else {
            Ok(index)
        }
    }
}

impl Drop for Images {
    fn drop(&mut self) {
        unsafe { ImageList_Destroy(self.0) };
    }
}

pub struct ImageLists {
    pub normal: Images,
    pub disabled: Option<Images>,
}

impl ImageLists {
    pub fn append_plugin(&self, icon: &Icon, pixels: i32) -> io::Result<i32> {
        let index = self.normal.append_scaled(icon, pixels)?;
        if let Some(disabled) = &self.disabled {
            match disabled.append_scaled(icon, pixels) {
                Ok(disabled_index) if disabled_index == index => {}
                Ok(disabled_index) => {
                    disabled.remove(disabled_index);
                    self.normal.remove(index);
                    return Err(io::Error::other(
                        "Could not preserve a disabled plugin toolbar icon position",
                    ));
                }
                Err(error) => {
                    self.normal.remove(index);
                    return Err(error);
                }
            }
        }
        Ok(index)
    }

    pub fn remove(&self, index: i32) {
        self.normal.remove(index);
        if let Some(disabled) = &self.disabled {
            disabled.remove(index);
        }
    }
}

pub fn prepare<'a>(
    choice: Choice,
    dpi: u32,
    dark: bool,
    overrides: &Overrides,
    plugins: impl ExactSizeIterator<Item = (i32, &'a Icon)>,
) -> io::Result<ImageLists> {
    let pixels = choice.icon_size(dpi);
    let count = BUILTIN_COUNT + plugins.len();
    let normal = Images::new(pixels, count)?;
    let disabled = (choice != Choice::Standard)
        .then(|| Images::new(pixels, count))
        .transpose()?;
    let foreground = if dark {
        0xd5d9e0
    } else {
        rgb(unsafe { GetSysColor(COLOR_WINDOWTEXT) })
    };
    let (tone, custom, monochrome) = crate::preferences::extra::with_current(|s| (s.toolbar_colour, s.toolbar_custom_colour, s.toolbar_monochrome));
    let foreground = match tone { 1=>0xff4343,2=>0x56a656,3=>0x4e94e8,4=>0x8b73d9,5=>0x40b8bf,6=>0x8b9840,7=>0xe5c540,8=>rgb(unsafe { GetSysColor(windows_sys::Win32::Graphics::Gdi::COLOR_HIGHLIGHT) }),9=>custom,_=>foreground };
    let muted = if dark {
        0x737985
    } else {
        rgb(unsafe { GetSysColor(COLOR_GRAYTEXT) })
    };
    let append = |images: &Images, name, color, custom: Option<&Path>| -> io::Result<()> {
        if let Some(icon) = custom.and_then(|path| Icon::file(path, pixels)) {
            images.append(&icon)?;
        } else {
            let icon = crate::svg_icons::icon(name, pixels, color, choice.stroke())
                .ok_or_else(|| io::Error::other("Could not render a toolbar SVG icon"))?;
            images.append_handle(icon.0)?;
        }
        Ok(())
    };
    for (index, name) in FILENAMES.into_iter().enumerate() {
        append(
            &normal,
            name,
            if monochrome || matches!(index, 2|3|4|8|9) { foreground } else { match name { "save" | "saveAll" =>0x4c91d9,"cut" | "delete"=>0xcf5151,"undo" | "redo"=>0x65a462,_=>foreground } },
            overrides.normal[index].as_deref(),
        )?;
        if let Some(disabled) = &disabled {
            append(disabled, name, muted, overrides.disabled[index].as_deref())?;
        }
    }
    let lists = ImageLists { normal, disabled };
    for (expected, icon) in plugins {
        if lists.append_plugin(icon, pixels)? != expected {
            return Err(io::Error::other(
                "Could not preserve plugin toolbar icon positions",
            ));
        }
    }
    Ok(lists)
}

fn rgb(color: u32) -> u32 {
    (color & 255) << 16 | (color & 0xff00) | (color >> 16 & 255)
}
