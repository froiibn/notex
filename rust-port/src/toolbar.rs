use std::cell::{Cell, RefCell};
use std::io;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, HBITMAP};
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::toolbar_icons::{self, Choice, Icon, ImageLists, Overrides};
use crate::toolbar_visibility::Visibility;

pub struct Toolbar {
    hwnd: HWND,
    dark: Cell<bool>,
    dpi: Cell<u32>,
    choice: Cell<Choice>,
    visibility: Visibility,
    icon_overrides: Overrides,
    images: RefCell<Option<ImageLists>>,
    plugin_images: Vec<PluginImage>,
}

struct PluginImage {
    index: i32,
    light: Icon,
    dark: Option<Icon>,
    standard: Option<Icon>,
}

impl PluginImage {
    fn icon(&self, choice: Choice, dark: bool) -> &Icon {
        if choice == Choice::Standard {
            self.standard.as_ref().unwrap_or(&self.light)
        } else if dark {
            self.dark.as_ref().unwrap_or(&self.light)
        } else {
            &self.light
        }
    }
}

impl Toolbar {
    pub fn create(owner: HWND, instance: HINSTANCE, dpi: u32, choice: Choice) -> io::Result<Self> {
        let classes = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES | ICC_COOL_CLASSES,
        };
        if unsafe { InitCommonControlsEx(&classes) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let profile = crate::identity::profile_dir();
        let icon_overrides = profile
            .as_deref()
            .and_then(|profile| Overrides::load(profile).ok())
            .unwrap_or_default();
        let choice = icon_overrides.choice(choice);
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                TOOLBARCLASSNAMEW,
                null(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_CLIPSIBLINGS
                    | TBSTYLE_FLAT
                    | TBSTYLE_TOOLTIPS
                    | CCS_NOPARENTALIGN as u32
                    | CCS_NORESIZE as u32,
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
        let toolbar = Self {
            hwnd,
            dark: Cell::new(false),
            dpi: Cell::new(dpi),
            choice: Cell::new(choice),
            visibility: profile
                .as_deref()
                .and_then(|profile| Visibility::load(profile).ok())
                .unwrap_or_default(),
            icon_overrides,
            images: RefCell::new(None),
            plugin_images: Vec::new(),
        };
        toolbar.send(TB_BUTTONSTRUCTSIZE, std::mem::size_of::<TBBUTTON>(), 0);
        toolbar.send(TB_SETMAXTEXTROWS, 0, 0);
        toolbar.send(
            TB_SETEXTENDEDSTYLE,
            0,
            (TBSTYLE_EX_DOUBLEBUFFER | TBSTYLE_EX_HIDECLIPPEDBUTTONS | TBSTYLE_EX_DRAWDDARROWS)
                as isize,
        );
        toolbar.resize_buttons();
        Ok(toolbar)
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn scale(&self, dpi: u32) {
        let choice = self.choice.get();
        if dpi == self.dpi.get() {
            return;
        }
        if self.images.borrow().is_none() {
            self.dpi.set(dpi);
            self.resize_buttons();
        } else if let Ok(images) = self.prepare(choice, dpi, self.dark.get()) {
            self.dpi.set(dpi);
            self.install_choice(choice, images);
        }
    }

    pub fn choice(&self) -> Choice {
        self.choice.get()
    }

    pub fn available_choice(&self, choice: Choice) -> Choice {
        self.icon_overrides.choice(choice)
    }

    pub fn prepare_choice(&self, choice: Choice) -> io::Result<ImageLists> {
        self.prepare(choice, self.dpi.get(), self.dark.get())
    }

    pub fn install_choice(&self, choice: Choice, images: ImageLists) {
        self.set_image_lists(&images);
        self.images.replace(Some(images));
        self.choice.set(choice);
        self.resize_buttons();
        unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(self.hwnd, null(), 1) };
    }

    pub(crate) fn refresh_preference_images(&self) -> io::Result<()> {
        let materialized = self.images.borrow().is_some();
        if materialized {
            let choice = self.choice();
            let images = self.prepare_choice(choice)?;
            self.install_choice(choice, images);
        }
        Ok(())
    }

    pub fn prepare_plugin_icons(&self) -> io::Result<()> {
        // Toolbar Commands uses the button labels. Native images are needed by
        // the legacy toolbar interface once a plugin is about to load.
        if self.images.borrow().is_none() {
            let choice = self.choice.get();
            let images = self.prepare_choice(choice)?;
            self.install_choice(choice, images);
        }
        Ok(())
    }

    fn prepare(&self, choice: Choice, dpi: u32, dark: bool) -> io::Result<ImageLists> {
        toolbar_icons::prepare(
            choice,
            dpi,
            dark,
            &self.icon_overrides,
            self.plugin_images
                .iter()
                .map(|image| (image.index, image.icon(choice, dark))),
        )
    }

    fn set_image_lists(&self, images: &ImageLists) {
        self.send(TB_SETIMAGELIST, 0, images.normal.handle());
        self.send(
            TB_SETDISABLEDIMAGELIST,
            0,
            images.disabled.as_ref().map_or(0, |list| list.handle()),
        );
    }

    fn resize_buttons(&self) {
        let size = crate::dpi::scale(self.choice.get().button_size(), self.dpi.get());
        self.send(TB_SETBUTTONSIZE, 0, (size | (size << 16)) as isize);
    }

    pub fn append(&self, command: u16, icon: i32, label: &str, split: bool) -> io::Result<()> {
        self.append_button(
            command,
            icon,
            label,
            self.visibility.standard_hidden(self.count()),
            split,
        )
    }

    fn append_button(
        &self,
        command: u16,
        icon: i32,
        label: &str,
        hidden: bool,
        split: bool,
    ) -> io::Result<()> {
        let text: Vec<_> = label.encode_utf16().chain([0, 0]).collect();
        let string = self.send(TB_ADDSTRINGW, 0, text.as_ptr() as isize);
        if string < 0 {
            return Err(io::Error::other("Could not add a toolbar label"));
        }
        let button = TBBUTTON {
            iBitmap: icon,
            idCommand: i32::from(command),
            fsState: button_state(hidden),
            fsStyle: if split { BTNS_DROPDOWN } else { BTNS_BUTTON } as u8,
            iString: string,
            ..Default::default()
        };
        self.add(&button)
    }

    pub fn button_anchor(&self, command: u16) -> Option<POINT> {
        let mut rect = RECT::default();
        if self.send(
            TB_GETRECT,
            usize::from(command),
            std::ptr::from_mut(&mut rect) as isize,
        ) == 0
        {
            return None;
        }
        let mut point = POINT {
            x: rect.left,
            y: rect.bottom,
        };
        (unsafe { ClientToScreen(self.hwnd, &mut point) } != 0).then_some(point)
    }

    pub fn separator(&self) -> io::Result<()> {
        self.add_separator(self.visibility.standard_hidden(self.count()))
    }

    fn add_separator(&self, hidden: bool) -> io::Result<()> {
        self.add(&TBBUTTON {
            fsState: button_state(hidden),
            fsStyle: BTNS_SEP as u8,
            iString: -1,
            ..Default::default()
        })
    }

    fn count(&self) -> usize {
        self.send(TB_BUTTONCOUNT, 0, 0).max(0) as usize
    }

    pub fn enable(&self, command: u16, enabled: bool) {
        self.send(TB_ENABLEBUTTON, usize::from(command), isize::from(enabled));
    }

    pub fn check(&self, command: u16, checked: bool) {
        self.send(TB_CHECKBUTTON, usize::from(command), isize::from(checked));
    }

    pub fn add_plugin_button(
        &mut self,
        command: u16,
        bitmap: HBITMAP,
        icon: HICON,
        dark_icon: HICON,
        label: &str,
    ) -> io::Result<()> {
        if self.send(TB_COMMANDTOINDEX, usize::from(command), 0) >= 0 {
            return Ok(());
        }
        let mut standard = Icon::from_bitmap(bitmap).ok();
        let light = Icon::copy(icon)
            .or_else(|| standard.take())
            .ok_or_else(|| io::Error::other("Could not copy the plugin toolbar icon"))?;
        let mut image = PluginImage {
            index: -1,
            light,
            dark: Icon::copy(dark_icon),
            standard,
        };
        let choice = self.choice.get();
        let pixels = choice.icon_size(self.dpi.get());
        self.prepare_plugin_icons()?;
        let images = self.images.borrow();
        let images = images.as_ref().expect("prepared toolbar images");
        image.index = images.append_plugin(image.icon(choice, self.dark.get()), pixels)?;
        let plugin = self.plugin_images.len();
        let separator = if plugin == 0 {
            let index = self.count();
            if let Err(error) = self.add_separator(self.visibility.plugin_hidden(0)) {
                images.remove(image.index);
                return Err(error);
            }
            Some(index)
        } else {
            None
        };
        let hidden = self.visibility.plugin_hidden(plugin + 1);
        if let Err(error) = self.append_button(command, image.index, label, hidden, false) {
            if let Some(index) = separator {
                self.send(TB_DELETEBUTTON, index, 0);
            }
            images.remove(image.index);
            return Err(error);
        }
        self.plugin_images.push(image);
        Ok(())
    }

    pub fn apply_appearance(&self, choice: Choice, dark: bool) -> bool {
        let choice = self.available_choice(choice);
        if (choice, dark) == (self.choice.get(), self.dark.get()) {
            return false;
        }
        let size_changed = choice.button_size() != self.choice.get().button_size();
        if self.images.borrow().is_none() {
            self.dark.set(dark);
            self.choice.set(choice);
            self.resize_buttons();
            return size_changed;
        }
        let Ok(images) = self.prepare(choice, self.dpi.get(), dark) else {
            return false;
        };
        self.dark.set(dark);
        self.install_choice(choice, images);
        size_changed
    }

    fn add(&self, button: &TBBUTTON) -> io::Result<()> {
        if self.send(TB_ADDBUTTONSW, 1, std::ptr::from_ref(button) as isize) == 0 {
            return Err(io::Error::other("Could not add a toolbar button"));
        }
        Ok(())
    }

    fn send(&self, message: u32, wparam: usize, lparam: isize) -> isize {
        unsafe { SendMessageW(self.hwnd, message, wparam, lparam) }
    }
}

impl Drop for Toolbar {
    fn drop(&mut self) {
        if unsafe { IsWindow(self.hwnd) } != 0 {
            self.send(TB_SETDISABLEDIMAGELIST, 0, 0);
            self.send(TB_SETIMAGELIST, 0, 0);
        }
    }
}

fn button_state(hidden: bool) -> u8 {
    (TBSTATE_ENABLED | if hidden { TBSTATE_HIDDEN } else { 0 }) as u8
}
