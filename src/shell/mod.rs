//! The shell's state (`Shell`: variables, aliases, functions, jobs, cwd) and `eval`,
//! which runs one complete command. Everything else about the shell lives in:
//! `script.rs` (multi-line text), `functions.rs`, `jobs.rs`, `rc.rs` (~/.myshellrc),
//! `history.rs` and `prompt.rs`.

mod functions;
mod history;
mod jobs;
mod prompt;
mod rc;
mod script;

pub use functions::{parse_function_start, ShellFunction};
pub use jobs::{Job, JobStatus};
pub use script::is_incomplete;

use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;

/// Cloned to run `$(…)` as a subshell.
#[derive(Clone)]
pub struct Shell {
    pub env: HashMap<String, String>,
    pub cwd: PathBuf,
    pub prev_dir: Option<PathBuf>,
    pub history: Vec<String>,
    pub aliases: HashMap<String, String>,
    pub functions: HashMap<String, ShellFunction>,
    pub last_exit_code: i32,
    pub jobs: HashMap<usize, Job>,
    pub dir_stack: Vec<PathBuf>,
    pub exit_on_error: bool,
    /// Save aliases and functions to the rc file when they're defined.
    /// Only interactive sessions turn this on, so scripts, `-c` and
    /// loading the rc file itself never rewrite it.
    pub persist: bool,
    /// Running `$(…)`: `exit` ends the subshell, not the process.
    pub subshell: bool,
    /// Set by `exit` in a subshell; execution stops until it unwinds.
    pub exit_requested: Option<i32>,
}

impl Shell {
    /// Add `line` to the history list and append it to the history file.
    pub fn add_history(&mut self, line: String) {
        self.history.push(line.clone());
        self.save_history_line(&line);
    }

    /// A shell for the current directory and process environment, with `~/.rshell/bin` first in PATH.
    pub fn new() -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
        let env: HashMap<String, String> = std::env::vars().collect();

        let mut shell = Shell {
            env,
            cwd,
            prev_dir: None,
            history: Vec::new(),
            aliases: HashMap::new(),
            functions: HashMap::new(),
            last_exit_code: 0,
            jobs: HashMap::new(),
            dir_stack: Vec::new(),
            exit_on_error: false,
            persist: false,
            subshell: false,
            exit_requested: None,
        };

        // Set $0 to the shell executable name
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_else(|| "rshell".to_string());
        shell.env.insert("0".to_string(), exe.clone());
        unsafe {
            std::env::set_var("0", &exe);
        }

        // Default aliases
        shell.aliases.insert("ll".to_string(), "ls -la".to_string());
        shell.aliases.insert("la".to_string(), "ls -a".to_string());
        shell.aliases.insert("..".to_string(), "cd ..".to_string());
        shell
            .aliases
            .insert("...".to_string(), "cd ../..".to_string());

        // Add ~/.rshell/bin to PATH so installed packages are available
        let rshell_bin = crate::executor::builtin::pkg::rshell_bin_dir();
        let rshell_bin_str = rshell_bin.to_string_lossy().to_string();
        let current_path = std::env::var("PATH").unwrap_or_default();
        if !current_path.contains(&rshell_bin_str) {
            #[cfg(windows)]
            let sep = ";";
            #[cfg(not(windows))]
            let sep = ":";
            let new_path = format!("{}{}{}", rshell_bin_str, sep, current_path);
            unsafe {
                std::env::set_var("PATH", &new_path);
            }
            shell.env.insert("PATH".to_string(), new_path);
        }
        let _ = std::fs::create_dir_all(&rshell_bin);

        shell
    }

    /// Parse and execute a single input string.
    pub fn eval(&mut self, input: &str) -> Result<()> {
        let input = input.trim();
        if input.is_empty() || input.starts_with('#') {
            return Ok(());
        }

        if let Some(func_name) = parse_function_start(input) {
            return self.parse_inline_function(input, func_name);
        }

        let ast = crate::parser::parse(input)?;
        crate::executor::execute(self, ast)
    }
}
