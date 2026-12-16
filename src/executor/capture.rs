//! Capturing stdout: runs a closure with fd 1 (Unix) or the std output handle (Windows) pointed at a pipe, and returns what was written.
//! Used by `$(…)` and by builtin stages of a pipeline.

/// Run `f` with stdout (fd 1 / the std output handle) redirected into a
/// pipe and return everything written to it, by builtins and by child
/// processes alike. A thread drains the pipe while `f` runs, so large
/// output can't fill the pipe and deadlock.
pub(super) fn capture_stdout(f: impl FnOnce()) -> Vec<u8> {
    use std::io::{Read, Write};

    #[cfg(unix)]
    unsafe {
        use std::os::unix::io::FromRawFd;

        let mut fds = [0i32; 2];
        if libc::pipe(fds.as_mut_ptr()) != 0 {
            f();
            return Vec::new();
        }
        let (read_fd, write_fd) = (fds[0], fds[1]);
        let reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            std::fs::File::from_raw_fd(read_fd)
                .read_to_end(&mut buf)
                .ok();
            buf
        });

        std::io::stdout().flush().ok();
        let old_stdout = libc::dup(1);
        libc::dup2(write_fd, 1);
        libc::close(write_fd);

        f();

        std::io::stdout().flush().ok();
        libc::dup2(old_stdout, 1); // closes the last write end, so the reader sees EOF
        libc::close(old_stdout);
        reader.join().unwrap_or_default()
    }

    #[cfg(windows)]
    unsafe {
        use std::os::windows::io::FromRawHandle;
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
        use windows_sys::Win32::System::Console::{GetStdHandle, SetStdHandle, STD_OUTPUT_HANDLE};
        use windows_sys::Win32::System::Pipes::CreatePipe;

        let mut sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: std::ptr::null_mut(),
            bInheritHandle: 1,
        };
        let mut read_handle = INVALID_HANDLE_VALUE;
        let mut write_handle = INVALID_HANDLE_VALUE;
        if CreatePipe(&mut read_handle, &mut write_handle, &mut sa, 0) == 0 {
            f();
            return Vec::new();
        }
        let read_handle = read_handle as usize; // raw handles aren't Send
        let reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            std::fs::File::from_raw_handle(read_handle as _)
                .read_to_end(&mut buf)
                .ok();
            buf
        });

        std::io::stdout().flush().ok();
        let old_stdout = GetStdHandle(STD_OUTPUT_HANDLE);
        SetStdHandle(STD_OUTPUT_HANDLE, write_handle);

        f();

        std::io::stdout().flush().ok();
        SetStdHandle(STD_OUTPUT_HANDLE, old_stdout);
        CloseHandle(write_handle); // the reader sees EOF
        reader.join().unwrap_or_default()
    }
}
