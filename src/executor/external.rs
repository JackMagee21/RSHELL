//! Running an external program: builds the OS process with its redirects, then runs it in the foreground or background.

use super::builtin;
use crate::parser::ast::Redirect;
use crate::shell::Shell;
use anyhow::Result;
use std::fs::OpenOptions;
use std::process::{Command as Proc, Stdio};

/// Run `args` as an OS program, in the background (as a job) if `background`, otherwise waiting for it.
pub(super) fn run_external(
    shell: &Shell,
    args: &[String],
    redirects: &[Redirect],
    background: bool,
) -> Result<i32> {
    crossterm::terminal::disable_raw_mode().ok();

    let mut cmd = build_command(args, redirects)?;
    cmd.envs(&shell.env);

    let result = if background {
        spawn_background(cmd, &args[0])
    } else {
        run_foreground(cmd, &args[0])
    };

    crossterm::terminal::enable_raw_mode().ok();
    result
}

fn spawn_background(mut cmd: Proc, name: &str) -> Result<i32> {
    match cmd.spawn() {
        Ok(child) => {
            println!("[bg] pid {}", child.id());
            Ok(0)
        }
        Err(e) => {
            report_exec_error(name, &e);
            Ok(127)
        }
    }
}

fn run_foreground(mut cmd: Proc, name: &str) -> Result<i32> {
    match cmd.status() {
        Ok(status) => Ok(status.code().unwrap_or(0)),
        Err(e) => {
            report_exec_error(name, &e);
            Ok(127)
        }
    }
}

fn report_exec_error(name: &str, e: &std::io::Error) {
    if e.kind() == std::io::ErrorKind::NotFound {
        builtin::command_not_found(name);
    } else {
        eprintln!("myshell: {}: {}", name, e);
    }
}

/// Build the OS process for `args` with its redirects applied. On Windows, cmd's own commands (dir, type, copy…) run through `cmd /C`.
pub fn build_command(args: &[String], redirects: &[Redirect]) -> Result<Proc> {
    let mut cmd = platform_command(&args[0]);
    cmd.args(&args[1..]);

    for redirect in redirects {
        match redirect {
            Redirect::StdoutTo(file) => {
                let f = OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .open(file)?;
                cmd.stdout(Stdio::from(f));
            }
            Redirect::StdoutAppend(file) => {
                let f = OpenOptions::new().create(true).append(true).open(file)?;
                cmd.stdout(Stdio::from(f));
            }
            Redirect::StdinFrom(file) => {
                let f = OpenOptions::new().read(true).open(file)?;
                cmd.stdin(Stdio::from(f));
            }
            Redirect::StderrTo(file) => {
                let f = OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .open(file)?;
                cmd.stderr(Stdio::from(f));
            }
            Redirect::StderrToStdout => {
                cmd.stderr(Stdio::inherit());
            }
        }
    }

    Ok(cmd)
}

/// On Windows, route known cmd.exe builtins through `cmd /C`.
fn platform_command(program: &str) -> Proc {
    #[cfg(windows)]
    {
        const CMD_BUILTINS: &[&str] = &[
            "dir", "cls", "type", "copy", "del", "move", "ren", "md", "rd", "ver", "vol",
        ];
        if CMD_BUILTINS.contains(&program.to_lowercase().as_str()) {
            let mut cmd = Proc::new("cmd");
            cmd.args(["/C", program]);
            return cmd;
        }
    }
    Proc::new(program)
}
