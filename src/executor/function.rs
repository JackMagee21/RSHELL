//! Calling a user-defined shell function: sets $1.. for the call, runs the body, restores the caller's $1.. afterwards.

use super::builtin;
use crate::shell::Shell;
use anyhow::Result;

/// Call the user function `name` with `args` as $1..; the caller's $1.. are restored afterwards.
pub(super) fn run_function(shell: &mut Shell, name: &str, args: &[String]) -> Result<i32> {
    let func = match shell.functions.get(name).cloned() {
        Some(f) => f,
        None => {
            builtin::command_not_found(name);
            return Ok(127);
        }
    };

    // Save and set positional parameters $1..$9
    let saved_args = save_positional_args(shell);
    for (i, arg) in args.iter().enumerate() {
        let key = (i + 1).to_string();
        shell.env.insert(key.clone(), arg.clone());
        unsafe {
            std::env::set_var(&key, arg);
        }
    }

    // Execute function body
    let mut last_code = 0;
    for line in &func.body {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match shell.eval(line) {
            Ok(_) => last_code = shell.last_exit_code,
            Err(e) => {
                eprintln!("myshell: function {}: {}", name, e);
                last_code = 1;
            }
        }
    }

    // Restore positional parameters
    restore_positional_args(shell, saved_args);

    Ok(last_code)
}

/// Save $1..$9 so they can be restored after a function call.
fn save_positional_args(shell: &Shell) -> Vec<(String, Option<String>)> {
    (1..=9)
        .map(|i| {
            let key = i.to_string();
            let old = shell.env.get(&key).cloned();
            (key, old)
        })
        .collect()
}

/// Restore $1..$9 after a function call.
fn restore_positional_args(shell: &mut Shell, saved: Vec<(String, Option<String>)>) {
    for (key, old_val) in saved {
        match old_val {
            Some(v) => {
                shell.env.insert(key.clone(), v.clone());
                unsafe {
                    std::env::set_var(&key, v);
                }
            }
            None => {
                shell.env.remove(&key);
                unsafe {
                    std::env::remove_var(&key);
                }
            }
        }
    }
}
