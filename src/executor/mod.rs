//! Runs parsed commands: walks the AST (`;`, `&&`, `||`, pipelines, blocks, loops) and hands each simple command to `simple.rs`.
//!
//! Where the rest lives: `simple.rs` (one command), `expand.rs` (word expansion), `redirect.rs`,
//! `external.rs` (OS processes), `function.rs` (user functions), `pipeline.rs` (`a | b`).

pub mod builtin;
mod capture;
mod expand;
mod external;
mod function;
mod pipeline;
mod redirect;
mod simple;

use crate::parser::ast::Command;
use crate::shell::Shell;
use anyhow::Result;

pub use expand::expand_args;
pub use external::build_command;

use function::run_function;
use simple::run_simple;

// ── Public API ────────────────────────────────────────────────────────────────

/// Run a parsed command and store its exit status in `$?`.
pub fn execute(shell: &mut Shell, cmd: Command) -> Result<()> {
    let code = run(shell, cmd)?;
    shell.last_exit_code = code;
    Ok(())
}

// ── Command dispatch ──────────────────────────────────────────────────────────

/// Run a command and record its status in `$?`, so the next command in a
/// `;`, `&&` or `||` list sees it.
pub fn run(shell: &mut Shell, cmd: Command) -> Result<i32> {
    // `exit` in a subshell: run nothing more until $(…) returns.
    if let Some(code) = shell.exit_requested {
        return Ok(code);
    }
    let code = run_node(shell, cmd)?;
    shell.last_exit_code = code;
    Ok(code)
}

fn run_node(shell: &mut Shell, cmd: Command) -> Result<i32> {
    match cmd {
        Command::Simple {
            args,
            redirects,
            background,
        } => run_simple(shell, args, redirects, background),

        Command::Pipeline(cmds) => pipeline::run_pipeline(shell, cmds),

        Command::And(left, right) => {
            let code = run(shell, *left)?;
            if code == 0 {
                run(shell, *right)
            } else {
                Ok(code)
            }
        }

        Command::Or(left, right) => {
            let code = run(shell, *left)?;
            if code != 0 {
                run(shell, *right)
            } else {
                Ok(code)
            }
        }

        Command::Sequence(left, right) => {
            run(shell, *left)?;
            run(shell, *right)
        }

        Command::If {
            condition,
            body,
            else_body,
        } => {
            let code = run(shell, *condition)?;
            if code == 0 {
                run_block(shell, body)
            } else if let Some(else_cmds) = else_body {
                run_block(shell, else_cmds)
            } else {
                Ok(0)
            }
        }

        Command::For { var, items, body } => {
            let mut last_code = 0;
            let expanded_items = expand_args(shell, &items)?;
            for item in expanded_items {
                shell.env.insert(var.clone(), item.clone());
                unsafe {
                    std::env::set_var(&var, &item);
                }
                last_code = run_block(shell, body.clone())?;
            }
            Ok(last_code)
        }

        Command::While { condition, body } => {
            let mut last_code = 0;
            loop {
                let code = run(shell, *condition.clone())?;
                if code != 0 {
                    break;
                }
                last_code = run_block(shell, body.clone())?;
            }
            Ok(last_code)
        }

        Command::FunctionDef { name, body } => {
            shell
                .functions
                .insert(name.clone(), crate::shell::ShellFunction { body });
            shell.save_functions();
            Ok(0)
        }

        Command::FunctionCall { name, args } => run_function(shell, &name, &args),
    }
}

// ── Block / function execution ────────────────────────────────────────────────

fn run_block(shell: &mut Shell, cmds: Vec<Command>) -> Result<i32> {
    let mut last_code = 0;
    for cmd in cmds {
        last_code = run(shell, cmd)?;
        // set -e: stop on first non-zero exit
        if last_code != 0 && shell.exit_on_error {
            return Ok(last_code);
        }
    }
    Ok(last_code)
}

// ── Simple command execution ──────────────────────────────────────────────────

// ── External command execution ────────────────────────────────────────────────

// ── Command building ──────────────────────────────────────────────────────────
