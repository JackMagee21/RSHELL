//! One-time process setup at startup (terminal colours on Windows, signal handling on Unix).

/// Ignore SIGTTOU/SIGTTIN on Unix so background jobs can't stop the shell; enable ANSI colours in the Windows console.
pub fn setup_platform() {
    // Unix signal handling
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGTTOU, libc::SIG_IGN);
        libc::signal(libc::SIGTTIN, libc::SIG_IGN);
    }

    // Windows — enable ANSI escape processing so colours work correctly
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Console::{
            GetConsoleMode, GetStdHandle, SetConsoleMode, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
            STD_OUTPUT_HANDLE,
        };
        unsafe {
            let handle = GetStdHandle(STD_OUTPUT_HANDLE);
            let mut mode = 0u32;
            if GetConsoleMode(handle, &mut mode) != 0 {
                SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
            }
        }
    }

    // Restore terminal on panic — without this a crash leaves the user's
    // terminal in raw mode and they have to type 'reset' blind to fix it
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        crossterm::terminal::disable_raw_mode().ok();
        default_hook(info);
    }));
}
