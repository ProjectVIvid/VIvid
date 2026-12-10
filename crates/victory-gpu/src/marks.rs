//! The player's marks: F7 and F8 put a line in the log for the run report.

/// At the present of `frame`: the player's marks for the run report (`scripts/run-report.py`), with
/// our window in front. F7: something loading late (an object, a texture, detail popping in); F8: a
/// graphical glitch (flicker, wrong colours, black or missing things). Each is a log line with the
/// frame and the time, which the report puts beside what the frames were doing then.
pub(crate) fn poll_marks(frame: u64) {
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_F7, VK_F8};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    static DOWN: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];
    static COUNT: AtomicU32 = AtomicU32::new(0);
    for (i, (key, what)) in [(VK_F7, "late loading"), (VK_F8, "graphical glitch")].into_iter().enumerate() {
        // SAFETY: a plain query.
        let down = unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
        if DOWN[i].swap(down, Relaxed) || !down {
            continue;
        }
        let mut process = 0;
        // SAFETY: plain queries; room for the answer.
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
        if process == std::process::id() {
            let n = COUNT.fetch_add(1, Relaxed) + 1;
            tracing::warn!(mark = n, frame, what, "PLAYER MARK {n}: {what} (F{})", 7 + i);
        }
    }
}

