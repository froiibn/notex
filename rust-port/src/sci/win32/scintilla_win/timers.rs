//! Timers and idle time. The editor's fine timers are timers of the window, and so is the
//! idler: WM_TIMER messages are of very low priority, and are only posted when the
//! message queue is empty.

use std::cell::Cell;
use std::ptr;

use windows_sys::Win32::Foundation::WAIT_TIMEOUT;
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, SendMessageW, QS_HOTKEY, QS_INPUT, QS_POINTER, QS_TOUCH};

use super::{system, ScintillaWin};
use crate::sci::editor::{TickReason, WorkItems};
use crate::sci::Position;

// Two idle messages SC_WIN_IDLE and SC_WORK_IDLE.

/// Low priority so should occur after the next WM_PAINT. It is for lengthy actions like
/// wrapping and background styling. The first parameter is the tick count when it
/// started, or 0 to initialise, the second whether to skip the test for user input.
pub const SC_WIN_IDLE: u32 = 5001;
/// High priority and should occur before the next WM_PAINT. It is for shorter actions
/// like restyling the text just inserted and delivering SCN_UPDATEUI.
pub const SC_WORK_IDLE: u32 = 5002;

/// `idleTimerID`.
const IDLE_TIMER_ID: usize = 2;
/// `fineTimerStart`: the timer for the first `TickReason`.
const FINE_TIMER_START: usize = 3;

const TICK_REASONS: [TickReason; 5] = [TickReason::Caret, TickReason::Scroll, TickReason::Widen, TickReason::Dwell, TickReason::Platform];

/// The timers that run.
#[derive(Default)]
pub(super) struct Timers {
    /// One for each reason up to `Dwell`; 0 when it does not run.
    fine: [Cell<usize>; 4],
    /// `Idler::state`: the idle timer runs.
    idle: Cell<bool>,
}

impl Timers {
    fn fine(&self, reason: TickReason) -> Option<&Cell<usize>> {
        self.fine.get(reason as usize)
    }
}

/// The period of the system's caret; 0 for one that does not blink.
pub(super) fn caret_period() -> i32 {
    (unsafe { system::get_caret_blink_time() } as i32).max(0)
}

impl ScintillaWin {
    /// The override of `FineTickerRunning`.
    pub(super) fn timer_running(&self, reason: TickReason) -> bool {
        self.timers.fine(reason).is_some_and(|timer| timer.get() != 0)
    }

    /// The override of `FineTickerStart`.
    pub(super) fn start_timer(&self, reason: TickReason, millis: i32, tolerance: i32) {
        self.base.fine_ticker_cancel(reason);
        let Some(timer) = self.timers.fine(reason) else {
            return;
        };
        let id = FINE_TIMER_START + reason as usize;
        timer.set(unsafe {
            if tolerance != 0 {
                system::set_coalescable_timer(self.main_hwnd(), id, millis as u32, None, tolerance as u32)
            } else {
                system::set_timer(self.main_hwnd(), id, millis as u32, None)
            }
        });
    }

    /// The override of `FineTickerCancel`.
    pub(super) fn cancel_timer(&self, reason: TickReason) {
        if let Some(timer) = self.timers.fine(reason)
            && timer.get() != 0
        {
            unsafe { system::kill_timer(self.main_hwnd(), timer.get()) };
            timer.set(0);
        }
    }

    pub(super) fn cancel_all_timers(&self) {
        for reason in &TICK_REASONS[..self.timers.fine.len()] {
            self.base.fine_ticker_cancel(*reason);
        }
    }

    /// The override of `SetIdle`.
    pub(super) fn set_idle_timer(&self, on: bool) -> bool {
        const WAIT_TIME_MILLIS: u32 = 10;
        let idle = &self.timers.idle;
        if idle.get() != on {
            if on {
                idle.set(unsafe { system::set_timer(self.main_hwnd(), IDLE_TIMER_ID, WAIT_TIME_MILLIS, None) } != 0);
            } else {
                unsafe { system::kill_timer(self.main_hwnd(), IDLE_TIMER_ID) };
                idle.set(false);
            }
        }
        idle.get()
    }

    /// WM_TIMER.
    pub(super) fn timer_message(&self, id: usize) {
        if id == IDLE_TIMER_ID && self.timers.idle.get() {
            unsafe { SendMessageW(self.main_hwnd(), SC_WIN_IDLE, 0, 1) };
        } else if let Some(&reason) = id.checked_sub(FINE_TIMER_START).and_then(|reason| TICK_REASONS.get(reason)) {
            self.base.tick_for(reason);
        }
    }

    /// `IdleMessage`.
    pub(super) fn idle_message(&self, message: u32, w_param: usize, l_param: isize) {
        match message {
            SC_WIN_IDLE if self.timers.idle.get() && (l_param != 0 || no_input_waits()) => {
                if self.base.idle() {
                    // User input was given priority above, but all events do get a turn.  Other
                    // messages, notifications, etc. will get interleaved with the idle messages.

                    // However, some things like WM_PAINT are a lower priority, and will not fire
                    // when there's a message posted.  So, several times a second, we stop and let
                    // the low priority events have a turn (after which the timer will fire again).
                    // The tick count wraps after 49 days. The WM_TIMER will kick off another
                    // SC_WIN_IDLE after the wrap.
                    const MAX_WORK_TIME: u32 = 50;
                    let current = unsafe { system::get_tick_count() };
                    let start = if w_param != 0 { w_param as u32 } else { current };
                    if current >= start && current > MAX_WORK_TIME && current - MAX_WORK_TIME < start {
                        unsafe { PostMessageW(self.main_hwnd(), SC_WIN_IDLE, start as usize, 0) };
                    }
                } else {
                    self.base.set_idle(false);
                }
            }
            SC_WORK_IDLE => self.base.idle_work(),
            _ => {}
        }
    }

    /// The override of `IdleWork`.
    pub(super) fn work_when_idle(&self) {
        self.style_idle_in_queue.set(false);
        self.base.base_idle_work();
    }

    /// The override of `QueueIdleWork`.
    pub(super) fn queue_work(&self, items: WorkItems, up_to: Position) {
        self.base.base_queue_idle_work(items, up_to);
        if !self.style_idle_in_queue.get() && unsafe { PostMessageW(self.main_hwnd(), SC_WORK_IDLE, 0, 0) } != 0 {
            self.style_idle_in_queue.set(true);
        }
    }
}

/// Whether the user has nothing in the queue of this thread.
fn no_input_waits() -> bool {
    /// `QS_INPUT` since Windows 8.
    const ANY_INPUT: u32 = QS_INPUT | QS_TOUCH | QS_POINTER;
    unsafe { system::msg_wait_for_multiple_objects(0, ptr::null(), 0, 0, ANY_INPUT | QS_HOTKEY) == WAIT_TIMEOUT }
}
