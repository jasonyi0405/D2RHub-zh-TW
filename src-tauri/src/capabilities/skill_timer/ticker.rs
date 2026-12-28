//! An even beat for a thread with windows.
//!
//! The timers of `SetTimer` only fire on the coarse clock of Windows: 33 ms
//! became 47, sometimes 100, and the countdown visibly stuttered.

use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_FAILED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CreateWaitableTimerExW, SetWaitableTimer, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE,
    TIMER_ALL_ACCESS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MsgWaitForMultipleObjectsEx, PeekMessageW, MSG, MWMO_INPUTAVAILABLE,
    PM_REMOVE, QS_ALLINPUT, WM_QUIT,
};

pub(super) struct Ticker {
    timer: HANDLE,
    period: Duration,
}

impl Ticker {
    pub(super) fn new(period: Duration) -> Result<Self, String> {
        let create = |flags| unsafe {
            CreateWaitableTimerExW(None, PCWSTR::null(), flags, TIMER_ALL_ACCESS.0)
        };
        // Windows before 2018 does not know the precise kind.
        let timer = create(CREATE_WAITABLE_TIMER_HIGH_RESOLUTION)
            .or_else(|_| create(0))
            .map_err(|error| format!("CreateWaitableTimerEx: {error}"))?;
        Ok(Self { timer, period })
    }

    fn wake_at(&self, next: Instant) -> Result<(), String> {
        let left = next.saturating_duration_since(Instant::now());
        // Negative: from now on, in units of 100 ns.
        let due = -((left.as_nanos() / 100).max(1) as i64);
        unsafe { SetWaitableTimer(self.timer, &due, 0, None, None, false) }
            .map_err(|error| format!("SetWaitableTimer: {error}"))
    }

    /// Handles the messages of this thread until it is told to quit, and calls
    /// `tick` once per period. Beats missed meanwhile are left out.
    pub(super) fn run(&self, mut tick: impl FnMut()) -> Result<(), String> {
        let mut next = Instant::now();
        self.wake_at(next)?;
        loop {
            let handles = [self.timer];
            let woken = unsafe {
                MsgWaitForMultipleObjectsEx(
                    Some(&handles),
                    INFINITE,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                )
            };
            if woken == WAIT_FAILED {
                let error = windows::core::Error::from_win32();
                return Err(format!("MsgWaitForMultipleObjectsEx: {error}"));
            }
            if woken == WAIT_OBJECT_0 {
                tick();
                next = (next + self.period).max(Instant::now());
                self.wake_at(next)?;
            }
            // After a beat as well: with slow ones the timer is always due.
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                if message.message == WM_QUIT {
                    return Ok(());
                }
                unsafe { DispatchMessageW(&message) };
            }
        }
    }
}

impl Drop for Ticker {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.timer) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::PostQuitMessage;

    #[test]
    fn keeps_the_beat_and_ends_when_told() {
        let period = Duration::from_millis(20);
        let mut beats = Vec::new();
        let started = Instant::now();
        Ticker::new(period)
            .unwrap()
            .run(|| {
                beats.push(started.elapsed());
                // One slow beat does not cause a burst afterwards.
                if beats.len() == 10 {
                    std::thread::sleep(Duration::from_millis(100));
                }
                if beats.len() == 30 {
                    unsafe { PostQuitMessage(0) };
                }
            })
            .unwrap();
        assert_eq!(beats.len(), 30);
        let whole = beats[29] - beats[0];
        assert!(whole >= Duration::from_millis(29 * 20 + 70), "{whole:?}");
        let mut between: Vec<Duration> = beats.windows(2).map(|it| it[1] - it[0]).collect();
        between.sort();
        // A busy computer may delay some of them, but not half.
        assert!(between[14] < Duration::from_millis(28), "{between:?}");
    }

    #[test]
    fn hears_messages_even_if_every_beat_is_too_slow() {
        let mut beats = 0;
        let ticker = Ticker::new(Duration::from_millis(1)).unwrap();
        ticker
            .run(|| {
                beats += 1;
                assert!(beats < 20, "the message was never heard");
                std::thread::sleep(Duration::from_millis(5));
                if beats == 5 {
                    unsafe { PostQuitMessage(0) };
                }
            })
            .unwrap();
        assert_eq!(beats, 5);
    }
}
