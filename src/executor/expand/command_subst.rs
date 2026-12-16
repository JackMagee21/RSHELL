//! `$(…)` and backticks: runs the command inside RShell on a copy of the shell (a POSIX subshell) and returns its output.

use crate::shell::Shell;
use std::cell::Cell;

thread_local! {
    /// Exit status of the most recent command substitution.
    static SUBST_STATUS: Cell<Option<i32>> = const { Cell::new(None) };
}

/// The exit status of the last `$(…)` since the previous call, if any.
pub fn take_subst_status() -> Option<i32> {
    SUBST_STATUS.take()
}

/// Run `cmd` inside RShell, in a copy of the shell so variable, `cd` and
/// function changes stay inside it (POSIX subshell), and return its output
/// minus trailing newlines.
pub(super) fn command_substitution(shell: &Shell, cmd: &str) -> String {
    let mut sub = shell.clone();
    sub.persist = false;
    sub.subshell = true;

    let cwd = std::env::current_dir().ok();
    let env_before: Vec<_> = std::env::vars_os().collect();

    let out = crate::executor::capture::capture_stdout(|| {
        sub.run_script(cmd, "$(…)");
    });
    SUBST_STATUS.set(Some(sub.exit_requested.unwrap_or(sub.last_exit_code)));

    // Undo the process-wide changes the subshell made.
    if let Some(cwd) = cwd {
        std::env::set_current_dir(cwd).ok();
    }
    for (key, _) in std::env::vars_os() {
        if !env_before.iter().any(|(k, _)| *k == key) {
            unsafe { std::env::remove_var(&key) };
        }
    }
    for (key, value) in env_before {
        // Windows' hidden per-drive keys (`=C:`) can't be passed to set_var.
        if key.to_string_lossy().starts_with('=') {
            continue;
        }
        if std::env::var_os(&key).as_ref() != Some(&value) {
            unsafe { std::env::set_var(&key, &value) };
        }
    }

    let text = String::from_utf8_lossy(&out);
    text.trim_end_matches(['\n', '\r']).to_string()
}
