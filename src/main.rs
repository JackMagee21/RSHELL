//! Entry point: parses the command line and picks the mode (interactive prompt, script file, `-c`, or stdin).

mod cli;
mod completion;
mod executor;
mod glob;
mod parser;
mod platform;
mod readline;
mod repl;
mod shell;
#[cfg(test)]
mod test_inputs;

use cli::{parse_args, Invocation, Source, USAGE};
use platform::setup_platform;
use readline::ShellReadline;
use repl::{print_banner, run_repl};
use shell::Shell;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let invocation = match parse_args(&args) {
        Ok(inv) => inv,
        Err(msg) => {
            eprintln!("rSHELL: {msg}");
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };

    setup_platform();
    std::process::exit(run(invocation));
}

/// Run what the command line asked for and return the exit status.
fn run(invocation: Invocation) -> i32 {
    use std::io::{IsTerminal, Read};

    let (source, args, force_interactive) = match invocation {
        Invocation::Help => {
            println!("{USAGE}");
            return 0;
        }
        Invocation::Version => {
            println!("rSHELL {}", env!("CARGO_PKG_VERSION"));
            return 0;
        }
        Invocation::Run {
            source,
            args,
            force_interactive,
        } => (source, args, force_interactive),
    };

    let stdin_is_terminal = std::io::stdin().is_terminal();
    let interactive = force_interactive
        || (matches!(source, Source::Default | Source::Stdin) && stdin_is_terminal);

    let mut shell = Shell::new();
    if interactive {
        shell.load_history();
        shell.load_rc().unwrap_or_else(|e| {
            eprintln!("rshell: warning: failed to load .myshellrc: {e}");
        });
    }

    match source {
        Source::Command { command, name } => {
            let name = name.unwrap_or_else(|| "rSHELL".to_string());
            shell.set_script_args(&name, &args);
            shell.run_script(&command, &name)
        }
        Source::File(path) => {
            let text = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(e) => {
                    eprintln!("rSHELL: {path}: {e}");
                    // 127 like sh when the script can't be found, else 126.
                    return if e.kind() == std::io::ErrorKind::NotFound {
                        127
                    } else {
                        126
                    };
                }
            };
            shell.set_script_args(&path, &args);
            shell.run_script(&text, &path)
        }
        Source::Default | Source::Stdin if interactive => {
            if !args.is_empty() {
                shell.set_script_args("rSHELL", &args);
            }
            // Only interactive sessions save aliases/functions to the rc file.
            shell.persist = true;
            print_banner();
            let mut readline = ShellReadline::new();
            run_repl(&mut shell, &mut readline)
        }
        Source::Default | Source::Stdin => {
            let mut text = String::new();
            if let Err(e) = std::io::stdin().read_to_string(&mut text) {
                eprintln!("rSHELL: stdin: {e}");
                return 1;
            }
            shell.set_script_args("rSHELL", &args);
            shell.run_script(&text, "stdin")
        }
    }
}

// ── Platform setup ────────────────────────────────────────────────────────────

// ── Banner ────────────────────────────────────────────────────────────────────

// ── REPL ──────────────────────────────────────────────────────────────────────

// ── Input reading ─────────────────────────────────────────────────────────────

// ── Execution ─────────────────────────────────────────────────────────────────

// ── Background job reporting ──────────────────────────────────────────────────
