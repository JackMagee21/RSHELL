//! The interactive prompt loop: banner, reading (multi-line) input, running it, reporting finished background jobs.

use crate::readline::{ReadlineError, ShellReadline};
use crate::shell::{JobStatus, Shell};

/// The welcome banner shown when an interactive session starts.
pub fn print_banner() {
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

/// The interactive loop: read a command (with `...` continuation lines), run it, repeat until `exit` or Ctrl+D. Returns the exit status.
pub fn run_repl(shell: &mut Shell, readline: &mut ShellReadline) -> i32 {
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

                if crate::shell::is_incomplete(&input) {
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
