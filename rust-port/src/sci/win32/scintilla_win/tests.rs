//! Unit tests of the editor window: what is decided differently from the original, and an
//! application that destroys windows or sends messages while the editor calls it. The rest
//! is compared with the original in `tests/sci_scintilla_win_oracle_reference.rs`.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr;
use std::rc::Rc;
use std::sync::Arc;

use windows_sys::core::w;
use windows_sys::Win32::Foundation::{GlobalFree, HWND, LPARAM, LRESULT, POINTL, S_OK, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{InvalidateRect, UpdateWindow};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Ole::{CF_UNICODETEXT, DROPEFFECT_COPY};
use windows_sys::Win32::UI::Input::Ime::{
    ImmDisableIME, ATTR_TARGET_CONVERTED, GCS_COMPSTR, GCS_RESULTSTR, IMR_DOCUMENTFEED, IMR_RECONVERTSTRING, RECONVERTSTRING,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, IsWindow, RegisterClassW, SendMessageW, WM_CHAR, WM_GETTEXT, WM_IME_COMPOSITION, WM_IME_REQUEST,
    WM_NOTIFY, WM_PAINT, WNDCLASSW, WS_CHILD, WS_POPUP, WS_VISIBLE,
};

use super::test_support::{end_session, global_memory, session, start_session, wide_bytes, Composition, DragStep, Session, TestServices};
use super::{direct_function, direct_status_function, register_classes, release_resources, send_direct, ScintillaWin, SCINTILLA_CLASS_NAME};
use crate::sci::editor::{Message, NotificationData};
use crate::sci::scintilla_types::Notification;
use crate::sci::surface::set_platform;
use crate::sci::win32::platform::Win32Platform;
use crate::sci::win32::test_support::on_private_desktop;

type Reaction = Box<dyn Fn(HWND)>;

thread_local! {
    /// What the application does once at a notification.
    static REACTION: RefCell<Option<(Notification, Reaction)>> = RefCell::default();
}

unsafe extern "system" fn application(hwnd: HWND, message: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    if message == WM_NOTIFY {
        // SAFETY: what the editor sends.
        let scn = unsafe { &*ptr::with_exposed_provenance::<NotificationData>(l_param as usize) };
        let reaction = REACTION.with_borrow_mut(|reaction| reaction.take_if(|(code, _)| *code == scn.nmhdr.code));
        if let Some((_, react)) = reaction {
            react(scn.nmhdr.hwnd_from);
        }
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, message, w_param, l_param) }
}

fn instance() -> *mut c_void {
    unsafe { GetModuleHandleW(ptr::null()) }
}

/// An editor with its application, in a session of its own.
pub struct Bench {
    parent: HWND,
    pub hwnd: HWND,
    pub session: Rc<Session>,
}

impl Bench {
    fn new() -> Self {
        let session = start_session();
        REACTION.take();
        set_platform(Arc::new(Win32Platform::new(Box::new(super::test_support::allocate_font))));
        release_resources(false); // What a test with a window of the application registered
        assert!(register_classes(instance(), TestServices::shared()));
        let create = |class, style, parent| unsafe {
            let hwnd = CreateWindowExW(0, class, w!(""), style, 10, 20, 320, 200, parent, ptr::null_mut(), instance(), ptr::null());
            assert!(!hwnd.is_null(), "create a window: {}", std::io::Error::last_os_error());
            hwnd
        };
        let class = WNDCLASSW { lpfnWndProc: Some(application), hInstance: instance(), lpszClassName: w!("NoteXScintillaWinUnitParent"), ..Default::default() };
        // Fails when the class exists, which is just as well.
        unsafe { RegisterClassW(&class) };
        let parent = create(w!("NoteXScintillaWinUnitParent"), WS_POPUP | WS_VISIBLE, ptr::null_mut());
        let hwnd = create(SCINTILLA_CLASS_NAME, WS_CHILD | WS_VISIBLE, parent);
        let bench = Self { parent, hwnd, session };
        bench.send(Message::SetCodePage, 65001, 0);
        bench
    }

    pub fn message(&self, message: u32, w_param: usize, l_param: isize) -> isize {
        unsafe { SendMessageW(self.hwnd, message, w_param, l_param) }
    }

    pub fn send(&self, message: Message, w_param: usize, l_param: isize) -> isize {
        self.message(message.0 as u32, w_param, l_param)
    }

    pub fn set_text(&self, text: &str) {
        let text = format!("{text}\0");
        self.send(Message::SetText, 0, text.as_ptr().expose_provenance() as isize);
    }

    pub fn text(&self) -> String {
        let mut buffer = vec![0u8; self.send(Message::GetLength, 0, 0) as usize + 1];
        self.send(Message::GetText, buffer.len(), buffer.as_mut_ptr().expose_provenance() as isize);
        buffer.pop();
        String::from_utf8(buffer).unwrap()
    }

    /// The editor, which `direct` messages go to.
    fn pointer(&self) -> *const c_void {
        ptr::with_exposed_provenance(self.send(Message::GetDirectPointer, 0, 0) as usize)
    }

    pub fn window(&self) -> Rc<ScintillaWin> {
        // SAFETY: the window has a reference while it exists.
        unsafe { &*self.pointer().cast::<ScintillaWin>() }.me.upgrade().unwrap()
    }

    fn at_notification(&self, code: Notification, react: impl Fn(HWND) + 'static) {
        REACTION.set(Some((code, Box::new(react))));
    }

    fn paint(&self) {
        unsafe {
            InvalidateRect(self.hwnd, ptr::null(), 0);
            UpdateWindow(self.hwnd);
        }
    }

    fn exists(&self) -> bool {
        unsafe { IsWindow(self.hwnd) != 0 }
    }

    /// Returns the log, after making sure that nothing is left.
    fn finish(self) -> Vec<String> {
        unsafe { DestroyWindow(self.parent) };
        assert!(release_resources(false), "a class is in use");
        assert_eq!(self.session.live_targets.get(), 0, "render targets");
        assert_eq!(self.session.live_dictionaries.get(), 0, "dictionaries");
        assert!(self.session.timers.borrow().is_empty(), "timers");
        let log = self.session.take_log();
        end_session();
        log
    }
}

/// Run a test on a desktop that nobody sees, without an input method.
fn out_of_sight(test: impl FnOnce() + Send + 'static) {
    on_private_desktop(|| {
        // That of this thread only
        assert_ne!(unsafe { ImmDisableIME(0) }, 0);
        test();
    });
}

pub fn on_bench(test: impl FnOnce(&Bench) + Send + 'static) {
    out_of_sight(|| {
        let bench = Bench::new();
        test(&bench);
        bench.finish();
    });
}

/// The classes can be registered again, also the one of call tips.
#[test]
fn registers_again_after_releasing() {
    out_of_sight(|| {
        for _ in 0..3 {
            let bench = Bench::new();
            assert_eq!(bench.send(Message::CallTipActive, 0, 0), 0);
            bench.send(Message::CallTipShow, 0, c"tip".as_ptr().expose_provenance() as isize);
            assert_eq!(bench.send(Message::CallTipActive, 0, 0), 1);
            bench.finish();
        }
    });
}

/// A class cannot be released while there are windows, and the windows go on.
#[test]
fn windows_outlive_a_failed_release() {
    out_of_sight(|| {
        let bench = Bench::new();
        bench.set_text("text");
        assert!(!release_resources(false));
        assert_eq!(bench.text(), "text");
        unsafe { DestroyWindow(bench.parent) };
        end_session();
        // For the next test in this process
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::UnregisterClassW(SCINTILLA_CLASS_NAME, instance()) };
    });
}

/// An application may destroy the editor in any notification; the original deletes itself
/// under its own functions.
#[test]
fn survives_its_end_in_a_notification() {
    for (code, act) in [
        (Notification::CharAdded, (|bench: &Bench| _ = bench.message(WM_CHAR, usize::from(b'x'), 1)) as fn(&Bench)),
        (Notification::Modified, |bench| bench.set_text("more")),
        (Notification::UpdateUI, Bench::paint),
        (Notification::Painted, Bench::paint),
        (Notification::StyleNeeded, |bench| {
            bench.send(Message::SetILexer, 0, 0);
            bench.set_text("some more text");
            bench.paint();
        }),
        (Notification::AutoCSelection, |bench| {
            bench.send(Message::AutoCShow, 0, c"one two".as_ptr().expose_provenance() as isize);
            bench.send(Message::AutoCComplete, 0, 0);
        }),
        (Notification::CallTipClick, |bench| {
            bench.send(Message::CallTipShow, 0, c"tip".as_ptr().expose_provenance() as isize);
            let window = unsafe { Rc::from_raw(bench.pointer().cast::<ScintillaWin>()) };
            let tip = window.base.ct().w_call_tip.get_id();
            // The window's own reference
            std::mem::forget(window);
            unsafe { SendMessageW(tip, windows_sys::Win32::UI::WindowsAndMessaging::WM_LBUTTONDOWN, 0, 0) };
        }),
    ] {
        on_bench(move |bench| {
            bench.set_text("text");
            bench.at_notification(code, |hwnd| {
                unsafe { DestroyWindow(hwnd) };
            });
            act(bench);
            assert!(!bench.exists(), "{code:?} did not come");
        });
    }
}

/// The same for a direct call, which also reports a status.
#[test]
fn direct_call_survives_the_end_of_the_window() {
    on_bench(|bench| {
        let pointer = bench.pointer();
        bench.at_notification(Notification::Modified, |hwnd| {
            unsafe { DestroyWindow(hwnd) };
        });
        let mut status = -1;
        unsafe { send_direct(pointer, Message::AddText.0 as u32, 3, b"abc".as_ptr().expose_provenance() as isize, &mut status) };
        assert_eq!(status, 0);
        assert!(!bench.exists());
    });
}

#[test]
fn direct_functions_accept_null() {
    on_bench(|bench| {
        bench.set_text("four");
        let pointer = bench.pointer().expose_provenance() as isize;
        let length = Message::GetLength.0 as u32;
        unsafe {
            assert_eq!(direct_function(pointer, length, 0, 0), 4);
            assert_eq!(direct_status_function(pointer, length, 0, 0, ptr::null_mut()), 4);
            let mut status = -1;
            assert_eq!(direct_status_function(0, length, 0, 0, &mut status), 0);
            assert_eq!(status, -1);
        }
        assert_eq!(bench.send(Message::EncodedFromUTF8, 0, 0), 0);
    });
}

/// The editor paints with a target that the application takes away in the meantime.
#[test]
fn keeps_the_render_target_while_painting() {
    on_bench(|bench| {
        bench.set_text("text");
        bench.send(Message::SetTechnology, 1, 0);
        bench.paint();
        bench.session.take_log();
        bench.at_notification(Notification::Painted, |hwnd| {
            unsafe { SendMessageW(hwnd, Message::SetTechnology.0 as u32, 0, 0) };
            // The one in use
            assert_eq!(session().live_targets.get(), 1);
        });
        bench.paint();
        assert_eq!(bench.session.live_targets.get(), 0);
        assert!(bench.session.take_log().iter().any(|line| line == "EndDraw"));
    });
}

#[test]
fn painting_inside_painting_is_harmless() {
    on_bench(|bench| {
        bench.set_text("text");
        bench.at_notification(Notification::UpdateUI, |hwnd| {
            unsafe { SendMessageW(hwnd, WM_PAINT, 0, 0) };
        });
        bench.paint();
        bench.paint();
        assert_eq!(bench.text(), "text");
    });
}

#[test]
fn pastes_text_without_its_nul() {
    on_bench(|bench| {
        let text: Vec<u8> = "한글".encode_utf16().flat_map(u16::to_le_bytes).collect();
        // Memory is given in steps of some bytes, so that only a long text shows its end.
        let long: Vec<u8> = text.repeat(4096);
        bench.session.put(CF_UNICODETEXT.into(), &long);
        bench.send(Message::Paste, 0, 0);
        assert!(bench.text().starts_with(&"한글".repeat(4096)));
        assert!(bench.send(Message::GetLength, 0, 0) < 4096 * 6 + 100);

        bench.set_text("");
        bench.session.put(CF_UNICODETEXT.into(), &[]);
        bench.send(Message::Paste, 0, 0);
        assert_eq!(bench.text(), "");
    });
}

/// Nothing is left of text that the clipboard does not take. The heap would tell of a
/// second release.
#[test]
fn keeps_no_text_that_the_clipboard_refuses() {
    on_bench(|bench| {
        bench.set_text("text");
        bench.session.answers.borrow_mut().push(("Set", 1));
        bench.send(Message::SelectAll, 0, 0);
        bench.send(Message::Copy, 0, 0);
        assert!(bench.session.clipboard_contents().iter().all(|(format, _)| format != "text"));
        bench.send(Message::Copy, 0, 0);
        assert_eq!(bench.session.clipboard_contents()[0], ("text".to_owned(), wide_bytes(&"text".encode_utf16().collect::<Vec<_>>())));
    });
}

#[test]
fn composition_with_too_few_attributes() {
    on_bench(|bench| {
        bench.send(Message::SetIMEInteraction, 1, 0);
        bench.session.composition.replace(Composition {
            text: "한글한글".encode_utf16().collect(),
            result: "나".encode_utf16().collect(),
            attributes: vec![ATTR_TARGET_CONVERTED as u8],
            ..Default::default()
        });
        bench.message(WM_IME_COMPOSITION, 0, GCS_COMPSTR as isize);
        assert_eq!(bench.text(), "한글한글");
        // The composition is replaced by the result.
        bench.message(WM_IME_COMPOSITION, 0, GCS_RESULTSTR as isize);
        assert_eq!(bench.text(), "나");
    });
}

#[test]
fn refuses_a_small_structure_for_reconversion() {
    on_bench(|bench| {
        bench.set_text("한글 text");
        for request in [IMR_RECONVERTSTRING, IMR_DOCUMENTFEED] {
            let size = bench.message(WM_IME_REQUEST, request as usize, 0) as usize;
            assert_eq!(size, size_of::<RECONVERTSTRING>() + 2 * 8);
            let mut memory = [0x5555_5555u32; 20];
            let mut ask = |claimed: usize| {
                memory.fill(0x5555_5555);
                memory[0] = claimed as u32;
                let result = bench.message(WM_IME_REQUEST, request as usize, memory.as_mut_ptr().expose_provenance() as isize);
                (result as usize, memory)
            };
            let (result, memory) = ask(size - 1);
            assert_eq!(result, 0);
            assert!(memory[1..].iter().all(|&word| word == 0x5555_5555));
            let (result, memory) = ask(size);
            assert_eq!(result, size);
            assert_eq!(memory[2], 7, "the length of the text");
            // Some input methods leave the size out.
            assert_eq!(ask(0).0, size);
        }
    });
}

/// What an input method chooses outside the text is refused.
#[test]
fn refuses_a_reconversion_outside_the_text() {
    on_bench(|bench| {
        bench.set_text("text");
        bench.session.reconvert_target.set(Some((1, 4000)));
        let mut memory = [0u32; 20];
        let result = bench.message(WM_IME_REQUEST, IMR_RECONVERTSTRING as usize, memory.as_mut_ptr().expose_provenance() as isize);
        assert_eq!(result, 0);
        assert_eq!(bench.send(Message::GetStatus, 0, 0), 1);
        assert_eq!(bench.text(), "text");
    });
}

#[test]
fn window_text_never_ends_without_nul() {
    on_bench(|bench| {
        bench.set_text("ab😀");
        for (room, expected, status) in [(1, "", 0), (3, "ab", 0), (4, "", 1), (5, "ab😀", 0), (9, "ab😀", 0)] {
            let mut buffer = [0xABABu16; 10];
            bench.send(Message::SetStatus, 0, 0);
            let length = bench.message(WM_GETTEXT, room, buffer.as_mut_ptr().expose_provenance() as isize) as usize;
            assert_eq!((String::from_utf16_lossy(&buffer[..length]), buffer[length]), (expected.to_owned(), 0), "{room}");
            assert_eq!(bench.send(Message::GetStatus, 0, 0), status, "{room}");
            assert!(buffer[room..].iter().all(|&unit| unit == 0xABAB), "{room}");
        }
    });
}

/// Text from another program, which may have no NUL either.
#[test]
fn drops_text_where_the_mouse_is() {
    on_bench(|bench| {
        bench.session.dropped_text.replace(Some("drop".encode_utf16().collect()));
        for step in [
            DragStep::Enter { own: false, keys: 8, x: 12, y: 22 },
            DragStep::Over { keys: 8, x: 12, y: 22 },
            DragStep::Drop { own: false, keys: 8, x: 12, y: 22 },
        ] {
            super::test_support::run_drag_step(&bench.session, step);
        }
        assert_eq!(bench.text(), "drop");
        let window = bench.window();
        let mut effect = 7;
        assert!(window.drop_data(None, 0, POINTL::default(), &mut effect) < 0, "no data");
        bench.send(Message::SetDragDropEnabled, 0, 0);
        assert_eq!(window.drag_enter(None, 0, &mut effect), S_OK);
        assert_eq!(effect, 0);
        assert_ne!(DROPEFFECT_COPY, 0);
    });
}

#[test]
fn global_memory_of_a_drag_belongs_to_its_receiver() {
    on_bench(|bench| {
        bench.set_text("text");
        bench.send(Message::SelectAll, 0, 0);
        bench.session.drag_steps.replace(vec![DragStep::Get(CF_UNICODETEXT, 1, -1, 1)]);
        bench.window().drag_selection();
        let memory = global_memory(b"x");
        assert!(!memory.is_null());
        unsafe { GlobalFree(memory) };
        assert!(bench.session.take_log().iter().any(|line| line.starts_with("Get(")));
    });
}
