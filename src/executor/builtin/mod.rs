// src/executor/builtin/mod.rs
mod core;
mod find;
mod fs;
mod grep;
mod jobs;
mod mini;
pub mod pkg;
mod table;
mod test;
mod text;
mod util;

pub use table::{all_names, is_builtin};
pub use util::command_not_found;

use crate::shell::Shell;

/// Run `args[0]` as a builtin. Returns `None` if it isn't one.
pub fn run_builtin(shell: &mut Shell, args: &[String]) -> Option<i32> {
    let builtin = table::lookup(&args[0])?;
    crossterm::terminal::disable_raw_mode().ok();
    let code = (builtin.run)(shell, args);
    crossterm::terminal::enable_raw_mode().ok();
    Some(code)
}
