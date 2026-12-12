// Rust port of Scintilla's ElapsedPeriod.h: how long an action takes.
// Copyright 2018 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// The durations decide how much is styled and wrapped at a time, so a test that compares
// results installs a clock of its own on its thread.

use std::cell::Cell;
use std::sync::OnceLock;
use std::time::Instant;

/// Seconds since an arbitrary moment.
pub type Clock = fn() -> f64;

thread_local! {
    static CLOCK: Cell<Clock> = Cell::new(steady_clock);
}

fn steady_clock() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// Measure with another clock on this thread; `None` for the system's.
pub fn set_clock(clock: Option<Clock>) {
    CLOCK.set(clock.unwrap_or(steady_clock));
}

fn now() -> f64 {
    CLOCK.get()()
}

/// Simplified access to high precision timing.
#[derive(Debug, Clone, Copy)]
pub struct ElapsedPeriod {
    start: f64,
}

impl ElapsedPeriod {
    /// Capture the moment.
    #[allow(clippy::new_without_default, reason = "a moment has no default")]
    pub fn new() -> Self {
        Self { start: now() }
    }

    /// Seconds since the moment captured.
    pub fn duration(&self) -> f64 {
        now() - self.start
    }

    /// `Duration(true)`: the seconds so far, and measure from now on.
    pub fn restart(&mut self) -> f64 {
        let current = now();
        current - std::mem::replace(&mut self.start, current)
    }
}
