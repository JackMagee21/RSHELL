//! Builtin commands. `table.rs` is the single list of them; each other file holds one
//! group of commands. `run_builtin` dispatches a command name to its entry.

mod alias;
mod find;
mod fs;
mod grep;
mod help;
mod jobs;
mod ls;
mod mini;
mod nav;
pub mod pkg;
mod session;
mod suggest;
mod table;
mod test;
mod text;
mod vars;
mod xargs;

pub use suggest::command_not_found;
pub use table::{all_names, is_builtin};

use crate::shell::Shell;

/// Run `args[0]` as a builtin. Returns `None` if it isn't one.
pub fn run_builtin(shell: &mut Shell, args: &[String]) -> Option<i32> {
    let builtin = table::lookup(&args[0])?;
    crossterm::terminal::disable_raw_mode().ok();
    let code = (builtin.run)(shell, args);
    crossterm::terminal::enable_raw_mode().ok();
    Some(code)
}
