use std::{
    cell::RefCell,
    collections::HashMap,
    ptr::{null, null_mut},
    sync::OnceLock,
};

use windows_sys::Win32::{
    Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection,
        DIB_RGB_COLORS, DeleteObject, HDC, InvalidateRect,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

use crate::icon_geometry::Icons;

pub struct NativeIcon(pub HICON);

impl Drop for NativeIcon {
    fn drop(&mut self) {
        unsafe { DestroyIcon(self.0) };
    }
}

const CLOSE_BUTTON: usize = 1;
const UP_BUTTON: usize = 2;

pub fn close_button(button: HWND) {
    button_icon(button, CLOSE_BUTTON);
}
pub fn up_button(button: HWND) {
    button_icon(button, UP_BUTTON);
}

fn button_icon(button: HWND, glyph: usize) {
    if unsafe { SetWindowSubclass(button, Some(button_proc), glyph, 0) } != 0 {
        update_button_icon(button, glyph);
    }
}

fn update_button_icon(button: HWND, glyph: usize) {
    let pixels = crate::dpi::scale(14, crate::dpi::window_dpi(button)).max(1);
    let color = crate::dark_mode::component_palette().text;
    let rgb = (color & 255) << 16 | (color & 0xff00) | (color >> 16 & 255);
    let name = if glyph == CLOSE_BUTTON { "close" } else { "up" };
    let Some(image) = icon(name, pixels, rgb, 1.7) else {
        return;
    };
    let previous =
        unsafe { SendMessageW(button, BM_SETIMAGE, IMAGE_ICON as usize, image.0 as isize) }
            as HICON;
    std::mem::forget(image);
    if !previous.is_null() {
        unsafe { DestroyIcon(previous) };
    }
    unsafe { InvalidateRect(button, null(), 1) };
}

unsafe extern "system" fn button_proc(
    button: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    glyph: usize,
    _: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe {
            let previous = SendMessageW(button, BM_SETIMAGE, IMAGE_ICON as usize, 0) as HICON;
            if !previous.is_null() {
                DestroyIcon(previous);
            }
            RemoveWindowSubclass(button, Some(button_proc), glyph);
        }
    } else if matches!(message, WM_DPICHANGED_AFTERPARENT | WM_SYSCOLORCHANGE) {
        update_button_icon(button, glyph);
    }
    unsafe { DefSubclassProc(button, message, wparam, lparam) }
}

pub fn icon(name: &str, size: i32, rgb: u32, stroke: f32) -> Option<NativeIcon> {
    if size <= 0 { return None; }
    // The brand is approved raster artwork, never a theme-colored SVG glyph.
    if name == "brand" {
        let handle = load_brand(size);
        return (!handle.is_null()).then_some(NativeIcon(handle));
    }
    static ICONS: OnceLock<Icons> = OnceLock::new();
    let mut pixels = ICONS
        .get_or_init(Icons::bundled)
        .render(name, size as usize, rgb, stroke);
    // Windows applies the alpha itself. A filled shape meets its own color at the edge, where
    // a color darkened beforehand would show as a rim.
    if name == "disc" {
        for pixel in pixels.iter_mut().filter(|pixel| **pixel >> 24 != 0) {
            *pixel = (*pixel & 0xff00_0000) | (rgb & 0x00ff_ffff);
        }
    }
    let information = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut buffer = null_mut();
    let bitmap = unsafe {
        CreateDIBSection(
            null_mut(),
            &information,
            DIB_RGB_COLORS,
            &mut buffer,
            null_mut(),
            0,
        )
    };
    if bitmap.is_null() {
        return None;
    }
    let mut mask = vec![0xffu8; ((size as usize).div_ceil(16) * 2) * size as usize];
    let stride = mask.len() / size as usize;
    for (index, pixel) in pixels.iter().enumerate() {
        if pixel >> 24 != 0 {
            let (x, y) = (index % size as usize, index / size as usize);
            mask[y * stride + x / 8] &= !(0x80 >> (x % 8));
        }
    }
    let mask = unsafe { CreateBitmap(size, size, 1, 1, mask.as_ptr().cast()) };
    let handle = if mask.is_null() {
        null_mut()
    } else {
        unsafe {
            buffer
                .cast::<u32>()
                .copy_from_nonoverlapping(pixels.as_ptr(), pixels.len());
            CreateIconIndirect(&ICONINFO {
                fIcon: 1,
                hbmMask: mask,
                hbmColor: bitmap,
                ..Default::default()
            })
        }
    };
    unsafe {
        DeleteObject(bitmap);
        if !mask.is_null() {
            DeleteObject(mask);
        }
    }
    (!handle.is_null()).then_some(NativeIcon(handle))
}

fn load_brand(size: i32) -> HICON {
    unsafe { LoadImageW(GetModuleHandleW(null()), std::ptr::without_provenance(101),
        IMAGE_ICON, size, size, 0) as HICON }
}

thread_local! {
    static BRAND_ICONS: RefCell<HashMap<i32, NativeIcon>> = RefCell::default();
}

pub fn brand_handle(size: i32) -> HICON {
    // LR_SHARED caches by resource name, ignoring the requested size. Keep
    // owned, size-specific handles alive for the entire GUI thread instead.
    BRAND_ICONS.with_borrow_mut(|cache| {
        if let Some(icon) = cache.get(&size) { return icon.0; }
        let handle = load_brand(size);
        if !handle.is_null() { cache.insert(size, NativeIcon(handle)); }
        handle
    })
}

pub fn set_window_brand(window: HWND) {
    let dpi = crate::dpi::window_dpi(window);
    set_brand_at_dpi(window, dpi);
}

/// Shared app dialogs do not inherit the owner's window icons. Keep child
/// pages, captionless popups and foreign/system/plugin dialog artwork intact.
pub fn set_dialog_brand(window: HWND, dpi: Option<u32>) {
    if window.is_null() { return; }
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32;
    if style & WS_CHILD != 0 || style & WS_CAPTION != WS_CAPTION || style & WS_SYSMENU == 0
        || unsafe { GetWindowLongPtrW(window, GWLP_HINSTANCE) }
            != unsafe { GetModuleHandleW(null()) } as isize
    {
        return;
    }
    set_brand_at_dpi(window, dpi.unwrap_or_else(|| crate::dpi::window_dpi(window)));
}

fn set_brand_at_dpi(window: HWND, dpi: u32) {
    let dpi = dpi.clamp(48, 960);
    for (kind, size) in [(ICON_BIG, 32), (ICON_SMALL, 16)] {
        let handle = brand_handle(crate::dpi::scale(size, dpi));
        if !handle.is_null() {
            // The brand cache owns this handle until the GUI thread exits.
            unsafe { SendMessageW(window, WM_SETICON, kind as usize, handle as isize); }
        }
    }
}

type Key = (&'static str, i32, u32);
thread_local! {
    static PAINT_ICONS: RefCell<HashMap<Key, NativeIcon>> = RefCell::default();
}

pub fn draw(dc: HDC, name: &'static str, bounds: RECT, size: i32, color: COLORREF) {
    let size = size
        .min(bounds.right - bounds.left)
        .min(bounds.bottom - bounds.top);
    if size <= 0 {
        return;
    }
    let rgb = (color & 255) << 16 | (color & 0xff00) | (color >> 16 & 255);
    PAINT_ICONS.with_borrow_mut(|cache| {
        if cache.len() >= 128 {
            cache.clear();
        }
        let key = (name, size, rgb);
        let image = match cache.entry(key) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let Some(image) = icon(name, size, rgb, 1.7) else {
                    return;
                };
                entry.insert(image)
            }
        };
        let x = (bounds.left + bounds.right - size) / 2;
        let y = (bounds.top + bounds.bottom - size) / 2;
        unsafe { DrawIconEx(dc, x, y, image.0, size, size, 0, null_mut(), DI_NORMAL) };
    });
}
