//! Reads a long file on another thread, so that the window keeps answering while the file is
//! read. When the reading takes longer than a moment, a small dialog shows how far it got and
//! lets the user stop it.

use std::io;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, RedrawWindow},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{PBM_SETPOS, PBM_SETRANGE32},
        Input::KeyboardAndMouse::EnableWindow,
        WindowsAndMessaging::*,
    },
};

use crate::dialog_layout::{self, Template};
use crate::large_utf8_loader::Progress;

/// How long the reading may take before the dialog appears.
const QUIET: Duration = Duration::from_millis(250);
const TIMER: usize = 1;
const LABEL: u16 = 100;
const BAR: u16 = 101;
const STEPS: usize = 1000;
/// `SS_ENDELLIPSIS` of the Windows SDK, for a long file name.
const END_ELLIPSIS: u32 = 0x4000;

/// A value that the reading thread makes and then hands over whole: the thread keeps no part
/// of it, so the waiting thread is the only one that ever uses it afterwards.
struct Handover<T>(T);

// SAFETY: see `Handover`. `work` in `run` makes the value and gives up everything of it.
unsafe impl<T> Send for Handover<T> {}

struct Waiting<T> {
    receiver: mpsc::Receiver<Handover<T>>,
    progress: Arc<Progress>,
    /// The dialog, for the thread to wake when it is done; null while there is none.
    dialog: Arc<AtomicPtr<core::ffi::c_void>>,
    result: Option<T>,
}

/// Runs `work` on another thread and waits for it. `work` makes its result itself and keeps
/// nothing of it. None when the user stopped it.
pub(crate) fn run<T: 'static>(
    owner: HWND,
    name: &str,
    work: impl FnOnce(&Progress) -> T + Send + 'static,
) -> io::Result<Option<T>> {
    run_described(owner, &format!("Opening {name}"), work)
}

/// `run` for other work than opening a file: `text` says what is being done.
pub(crate) fn run_described<T: 'static>(
    owner: HWND,
    text: &str,
    work: impl FnOnce(&Progress) -> T + Send + 'static,
) -> io::Result<Option<T>> {
    let progress = Arc::new(Progress::default());
    let (sender, receiver) = mpsc::channel();
    let dialog = Arc::new(AtomicPtr::<core::ffi::c_void>::new(null_mut()));
    let (shared, wake) = (Arc::clone(&progress), Arc::clone(&dialog));
    std::thread::Builder::new()
        .name("file load".into())
        .spawn(move || {
            let _ = sender.send(Handover(work(&shared)));
            let dialog = wake.load(Ordering::Acquire);
            if !dialog.is_null() {
                unsafe { PostMessageW(dialog, WM_TIMER, TIMER, 0) };
            }
        })?;
    let stopped = || io::Error::other("The file could not be read");
    let result = match receiver.recv_timeout(QUIET) {
        Ok(Handover(result)) => result,
        Err(mpsc::RecvTimeoutError::Disconnected) => return Err(stopped()),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            let mut waiting = Waiting { receiver, progress: Arc::clone(&progress), dialog, result: None };
            show(owner, text, &mut waiting);
            match waiting.result.take() {
                Some(result) => result,
                None => waiting.receiver.recv().map_err(|_| stopped())?.0,
            }
        }
    };
    Ok((!progress.cancelled()).then_some(result))
}

fn show<T>(owner: HWND, text: &str, waiting: &mut Waiting<T>) {
    const SIZE: [u16; 2] = [220, 62];
    let (margin, width) = (dialog_layout::MARGIN, SIZE[0] - 2 * dialog_layout::MARGIN);
    let bar_top = margin + dialog_layout::LABEL_HEIGHT + dialog_layout::GAP;
    let mut template = Template::modal(crate::identity::APP_NAME, SIZE, false);
    template
        .control(
            LABEL,
            dialog_layout::STATIC,
            dialog_layout::VISIBLE | END_ELLIPSIS,
            [margin, margin, width, dialog_layout::LABEL_HEIGHT],
            text,
        )
        .named(BAR, "msctls_progress32", dialog_layout::VISIBLE, [margin, bar_top, width, 10], "")
        .commands(SIZE, &[(IDCANCEL as u16, "Cancel")]);
    let template = template.finish();
    let shown = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            template.as_ptr().cast(),
            owner,
            Some(dialog_proc::<T>),
            (waiting as *mut Waiting<T>) as isize,
        )
    };
    if shown != -1 && !owner.is_null() {
        // The window could not paint itself while the file was read.
        unsafe {
            RedrawWindow(owner, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN)
        };
    }
}

unsafe extern "system" fn dialog_proc<T>(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    let waiting = || unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Waiting<T>).as_mut() };
    match message {
        WM_INITDIALOG => {
            crate::dark_mode::style_dialog(window);
            unsafe {
                SetWindowLongPtrW(window, GWLP_USERDATA, lparam);
                SendMessageW(GetDlgItem(window, BAR.into()), PBM_SETRANGE32, 0, STEPS as isize);
                SetTimer(window, TIMER, 100, None);
            }
            if let Some(waiting) = waiting() {
                waiting.dialog.store(window, Ordering::Release);
            }
            1
        }
        WM_DESTROY => {
            if let Some(waiting) = waiting() {
                waiting.dialog.store(null_mut(), Ordering::Release);
            }
            0
        }
        WM_TIMER if wparam == TIMER => {
            let Some(waiting) = waiting() else { return 0 };
            if let Ok(Handover(result)) = waiting.receiver.try_recv() {
                waiting.result = Some(result);
                unsafe {
                    KillTimer(window, TIMER);
                    EndDialog(window, 0);
                }
            } else {
                let done = waiting.progress.done.load(Ordering::Relaxed);
                let total = waiting.progress.total.load(Ordering::Relaxed).max(1);
                let position = (done.min(total) as u128 * STEPS as u128 / total as u128) as usize;
                unsafe { SendMessageW(GetDlgItem(window, BAR.into()), PBM_SETPOS, position, 0) };
            }
            1
        }
        WM_COMMAND if wparam & 0xffff == IDCANCEL as usize => {
            // The thread stops at its next block; the timer ends the dialog when it has.
            if let Some(waiting) = waiting() {
                waiting.progress.cancel.store(true, Ordering::Relaxed);
                unsafe { EnableWindow(GetDlgItem(window, IDCANCEL), 0) };
            }
            1
        }
        WM_CLOSE => {
            unsafe { SendMessageW(window, WM_COMMAND, IDCANCEL as usize, 0) };
            1
        }
        _ => 0,
    }
}
