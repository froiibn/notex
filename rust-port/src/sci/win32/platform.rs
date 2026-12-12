//! The static platform functions of PlatWin.cxx (`Platform::Chrome` and its neighbours).

use std::sync::Arc;

use windows_sys::Win32::Graphics::Gdi::{COLOR_3DFACE, COLOR_3DHIGHLIGHT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;

use super::super::geometry::ColourRGBA;
use super::super::surface::{Font, FontParameters, Platform};
use super::{colour_from_sys, FontWin, PlatformFont};

/// `Font::Allocate`, supplied with the surfaces.
pub type FontFactory = dyn Fn(&FontParameters<'_>) -> Box<dyn FontWin> + Send + Sync;

/// Install it with `surface::set_platform`.
pub struct Win32Platform {
    allocate_font: Box<FontFactory>,
}

impl Win32Platform {
    pub fn new(allocate_font: Box<FontFactory>) -> Self {
        Self { allocate_font }
    }
}

impl Platform for Win32Platform {
    fn chrome(&self) -> ColourRGBA {
        colour_from_sys(COLOR_3DFACE)
    }

    fn chrome_highlight(&self) -> ColourRGBA {
        colour_from_sys(COLOR_3DHIGHLIGHT)
    }

    fn default_font(&self) -> Vec<u8> {
        b"Verdana".to_vec()
    }

    fn default_font_size(&self) -> i32 {
        8
    }

    fn double_click_time(&self) -> u32 {
        unsafe { GetDoubleClickTime() }
    }

    fn allocate_font(&self, fp: &FontParameters<'_>) -> Arc<dyn Font> {
        Arc::new(PlatformFont((self.allocate_font)(fp)))
    }
}
