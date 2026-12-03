use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, SendMessageW, SetWindowLongPtrW, WS_EX_LAYOUTRTL,
};

pub const RTL: u16 = 42026;
pub const LTR: u16 = 42027;

pub fn is_rtl(editor: HWND) -> bool {
    (unsafe { GetWindowLongPtrW(editor, GWL_EXSTYLE) } & WS_EX_LAYOUTRTL as isize) != 0
}

pub fn supports_rtl(editor: HWND) -> bool {
    const SCI_GETTECHNOLOGY: u32 = 2631;
    (unsafe { SendMessageW(editor, SCI_GETTECHNOLOGY, 0, 0) }) == 0
}

pub fn apply(editor: HWND, rtl: bool) {
    if editor.is_null() || is_rtl(editor) == rtl || (rtl && !supports_rtl(editor)) {
        return;
    }
    const SCI_ASSIGNCMDKEY: u32 = 2070;
    const SCI_SETWRAPMODE: u32 = 2268;
    const SCI_GETWRAPMODE: u32 = 2269;
    const SCK_LEFT: usize = 302;
    const SCK_RIGHT: usize = 303;
    const SHIFT: usize = 1;
    const CTRL: usize = 2;
    const ALT: usize = 4;
    let (left, right) = if rtl {
        (SCK_RIGHT, SCK_LEFT)
    } else {
        (SCK_LEFT, SCK_RIGHT)
    };
    let mask = WS_EX_LAYOUTRTL as isize;
    unsafe {
        let style = GetWindowLongPtrW(editor, GWL_EXSTYLE);
        SetWindowLongPtrW(
            editor,
            GWL_EXSTYLE,
            if rtl { style | mask } else { style & !mask },
        );
        for (modifiers, left_action, right_action) in [
            (0, 2304, 2306), // SCI_CHARLEFT, SCI_CHARRIGHT.
            (SHIFT, 2305, 2307),
            (SHIFT | ALT, 2428, 2429),
            (CTRL, 2308, 2310),
            (SHIFT | CTRL, 2309, 2311),
        ] {
            SendMessageW(
                editor,
                SCI_ASSIGNCMDKEY,
                left | (modifiers << 16),
                left_action,
            );
            SendMessageW(
                editor,
                SCI_ASSIGNCMDKEY,
                right | (modifiers << 16),
                right_action,
            );
        }
        let wrap = SendMessageW(editor, SCI_GETWRAPMODE, 0, 0) as usize;
        SendMessageW(editor, SCI_SETWRAPMODE, usize::from(wrap == 0), 0);
        SendMessageW(editor, SCI_SETWRAPMODE, wrap, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unicode_search::tests::{send, set_text, with_native_window};

    #[test]
    fn mirrored_arrows_and_wrap_follow_text_direction() {
        with_native_window(|editor| {
            set_text(editor, "abc אבג".as_bytes());
            send(editor, 2160, 2, 2); // SCI_SETSEL.
            send(editor, 2268, 2, 0); // Character wrap.
            apply(editor, true);
            assert!(is_rtl(editor));
            assert_eq!(send(editor, 2269, 0, 0), 2);
            send(editor, 0x100, 0x27, 1); // WM_KEYDOWN VK_RIGHT.
            assert_eq!(send(editor, 2008, 0, 0), 1);
            apply(editor, false);
            assert!(!is_rtl(editor));
            send(editor, 0x100, 0x27, 1);
            assert_eq!(send(editor, 2008, 0, 0), 2);
        });
    }
}
