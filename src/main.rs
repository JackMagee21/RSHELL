// src/main.rs
mod completion;
mod executor;
mod glob;
mod parser;
mod readline;
mod shell;
#[cfg(test)]
mod test_inputs;

use readline::{ReadlineError, ShellReadline};
use shell::{JobStatus, Shell};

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

// ── Command-line arguments ────────────────────────────────────────────────────

const USAGE: &str = "\
Usage: rSHELL [-i] [script [args...]]
       rSHELL [-i] -c command [name [args...]]
       rSHELL [-i] -s [args...]

  script       Run commands from a file, with $1.. set to args
  -c command   Run the command string, with $0 set to name and $1.. to args
  -s           Read commands from stdin, with $1.. set to args
  -i           Interactive: load ~/.myshellrc and history, show the prompt
  -h, --help   Show this help
  -V, --version
               Show the version

With no script or -c, rSHELL is interactive when stdin is a terminal and
otherwise reads commands from stdin.";

/// What the command line asked for.
#[derive(Debug, PartialEq)]
enum Invocation {
    Help,
    Version,
    Run {
        source: Source,
        /// Positional parameters $1..
        args: Vec<String>,
        /// -i: force the interactive prompt, rc file and history.
        force_interactive: bool,
    },
}

#[derive(Debug, PartialEq)]
enum Source {
    /// Prompt if stdin is a terminal, otherwise read stdin as a script.
    Default,
    /// -s: read commands from stdin.
    Stdin,
    /// -c: run a command string; `name` becomes $0.
    Command {
        command: String,
        name: Option<String>,
    },
    /// Run a script file.
    File(String),
}

/// Parse arguments the way sh/bash do: options first, then either the
/// command string (-c) or a script path, then positional parameters.
fn parse_args(args: &[String]) -> Result<Invocation, String> {
    let mut force_interactive = false;
    let mut command_mode = false;
    let mut stdin_mode = false;
    let mut i = 0;

    while let Some(arg) = args.get(i) {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Invocation::Help),
            "-V" | "--version" => return Ok(Invocation::Version),
            "--" => {
                i += 1;
                break;
            }
            // Login shells need nothing special yet; accept the flag so
            // terminals configured with `rSHELL -l` work.
            "-l" | "--login" => {}
            flag if flag.starts_with('-') && flag.len() > 1 && !flag.starts_with("--") => {
                for c in flag[1..].chars() {
                    match c {
                        'i' => force_interactive = true,
                        'c' => command_mode = true,
                        's' => stdin_mode = true,
                        'l' => {}
                        _ => return Err(format!("-{c}: invalid option")),
                    }
                }
            }
            flag if flag.starts_with("--") => return Err(format!("{flag}: invalid option")),
            _ => break,
        }
        i += 1;
    }

    let mut rest = args[i..].iter().cloned();
    let source = if command_mode {
        let command = rest
            .next()
            .ok_or_else(|| "-c: option requires an argument".to_string())?;
        Source::Command {
            command,
            name: rest.next(),
        }
    } else if stdin_mode {
        Source::Stdin
    } else if let Some(path) = rest.next() {
        Source::File(path)
    } else {
        Source::Default
    };

    Ok(Invocation::Run {
        source,
        args: rest.collect(),
        force_interactive,
    })
}

// ── Modes ─────────────────────────────────────────────────────────────────────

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

fn setup_platform() {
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

// ── Banner ────────────────────────────────────────────────────────────────────

fn print_banner() {
    println!(
        "\x1b[36m
    ██████╗ ███████╗██╗  ██╗███████╗██╗     ██╗     
    ██╔══██╗██╔════╝██║  ██║██╔════╝██║     ██║     
    ██████╔╝███████╗███████║█████╗  ██║     ██║     
    ██╔══██╗╚════██║██╔══██║██╔══╝  ██║     ██║     
    ██║  ██║███████║██║  ██║███████╗███████╗███████╗
    ╚═╝  ╚═╝╚══════╝╚═╝  ╚═╝╚══════╝╚══════╝╚══════╝
\x1b[0m  \x1b[90mCtrl+C cancel  Ctrl+D exit  Ctrl+Z suspend  Ctrl+L clear\x1b[0m
"
    );
}

// ── REPL ──────────────────────────────────────────────────────────────────────

fn run_repl(shell: &mut Shell, readline: &mut ShellReadline) -> i32 {
    loop {
        check_background_jobs(shell);

        match read_command(shell, readline) {
            ReadResult::Input(input) => execute_input(shell, input),
            ReadResult::Interrupted => {
                shell.last_exit_code = 130;
            }
            ReadResult::Eof => {
                println!("exit");
                return shell.last_exit_code;
            }
            ReadResult::Error(e) => {
                eprintln!("rshell: readline error: {e}");
                // Try to recover rather than killing the shell entirely
                crossterm::terminal::disable_raw_mode().ok();
                crossterm::terminal::enable_raw_mode().ok();
            }
        }
    }
}

// ── Input reading ─────────────────────────────────────────────────────────────

enum ReadResult {
    Input(String),
    Interrupted,
    Eof,
    Error(String),
}

/// Read a complete, possibly multiline, command from the user.
/// Keeps prompting with '...' until the input is syntactically complete.
fn read_command(shell: &Shell, readline: &mut ShellReadline) -> ReadResult {
    let mut input = String::new();

    loop {
        let prompt = if input.is_empty() {
            shell.build_prompt()
        } else {
            "\x1b[90m... \x1b[0m".to_string()
        };

        match readline.readline(&prompt) {
            Ok(line) => {
                let line = line.trim_end().to_string();

                if !input.is_empty() {
                    input.push('\n');
                }
                input.push_str(&line);

                if shell::is_incomplete(&input) {
                    continue;
                }

                return ReadResult::Input(input);
            }
            Err(ReadlineError::Interrupted) => {
                println!("^C");
                return ReadResult::Interrupted;
            }
            Err(ReadlineError::Eof) => {
                return ReadResult::Eof;
            }
            Err(ReadlineError::Other(e)) => {
                return ReadResult::Error(e);
            }
        }
    }
}

// ── Execution ─────────────────────────────────────────────────────────────────

fn execute_input(shell: &mut Shell, input: String) {
    // Expand history references before anything else
    let input = shell.expand_history(&input);
    if input.is_empty() {
        return;
    }

    // Save to history in one place — removes the duplication between
    // shell.history and the file that existed before
    shell.add_history(input.clone());

    if let Err(e) = shell.eval(&input) {
        eprintln!("\x1b[31mrshell: {e}\x1b[0m");
        shell.last_exit_code = 1;
    }
}

// ── Background job reporting ──────────────────────────────────────────────────

fn check_background_jobs(shell: &mut Shell) {
    shell.reap_jobs();

    let done: Vec<_> = shell
        .jobs
        .iter()
        .filter(|(_, j)| j.status == JobStatus::Done)
        .map(|(id, j)| (*id, j.command.clone()))
        .collect();

    for (id, cmd) in done {
        println!("[{}] Done  {}", id, cmd);
        shell.jobs.remove(&id);
    }
}

#[cfg(test)]
mod tests;
