#![allow(dead_code)]
mod editor {
    use windows_sys::Win32::Foundation::{HINSTANCE, HWND};
    pub struct Editor;
    impl Editor {
        pub fn create(_: HWND, _: HINSTANCE) -> std::io::Result<Self> {
            Err(std::io::Error::other(
                "standalone test has no editor window",
            ))
        }
        pub fn hwnd(&self) -> HWND {
            std::ptr::null_mut()
        }
    }
}
mod preferences {
    pub mod extra {
        #[derive(Clone)]
        pub struct Print {
            pub line_numbers: bool,
            pub form_feed: bool,
            pub colour_mode: u8,
            pub margins: [u16; 4],
            pub header: [String; 3],
            pub footer: [String; 3],
            pub header_font: String,
            pub footer_font: String,
            pub header_size: u8,
            pub footer_size: u8,
            pub header_bold: bool,
            pub header_italic: bool,
            pub footer_bold: bool,
            pub footer_italic: bool,
        }
        impl Default for Print {
            fn default() -> Self {
                Self {
                    line_numbers: true,
                    form_feed: false,
                    colour_mode: 3,
                    margins: [0; 4],
                    header: Default::default(),
                    footer: Default::default(),
                    header_font: "Arial".into(),
                    footer_font: "Arial".into(),
                    header_size: 10,
                    footer_size: 10,
                    header_bold: false,
                    header_italic: false,
                    footer_bold: false,
                    footer_italic: false,
                }
            }
        }
        pub struct Settings {
            pub print: Print,
        }
        pub fn with_current<T>(f: impl FnOnce(&Settings) -> T) -> T {
            f(&Settings {
                print: Print::default(),
            })
        }
    }
}
#[path = "../src/printing.rs"]
mod printing;
