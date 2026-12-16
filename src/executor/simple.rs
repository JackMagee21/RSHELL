//! One simple command (`NAME=v cmd args > file`): applies assignments, expands words, then runs an alias, function, builtin or external program.

use super::builtin;
use super::expand::{expand_args, expand_word_single};
use super::external::run_external;
use super::function::run_function;
use super::redirect::{expand_redirects, run_echo_redirect};
use crate::parser::ast::Redirect;
use crate::shell::Shell;
use anyhow::Result;

/// Run one simple command: apply `NAME=value` words, expand the rest, then run it as an alias, function, builtin or external program.
pub(super) fn run_simple(
    shell: &mut Shell,
    words: Vec<String>,
    redirects: Vec<Redirect>,
    background: bool,
) -> Result<i32> {
    // Leading NAME=value words are assignments (POSIX 2.9.1). The command's
    // own words are expanded first; assignments then happen left to right,
    // so `a=1 b=$a` sees the new a.
    let n_assign = words.iter().take_while(|w| assignment(w).is_some()).count();
    super::expand::take_subst_status();
    let args = expand_args(shell, &words[n_assign..])?;
    let redirects = expand_redirects(shell, redirects)?;

    let mut saved = Vec::new();
    let mut result = Ok(());
    for word in &words[..n_assign] {
        let (name, raw_value) = assignment(word).unwrap();
        match expand_word_single(shell, raw_value) {
            Ok(value) => {
                saved.push((name.to_string(), shell.env.get(name).cloned()));
                set_var(shell, name, Some(value));
            }
            Err(e) => {
                result = Err(e);
                break;
            }
        }
    }

    if args.is_empty() {
        // `x=1` on its own: the variables stay set. Its status is that of
        // the last $(…) in it, so `x=$(cmd) || …` works.
        result?;
        return Ok(super::expand::take_subst_status().unwrap_or(0));
    }

    // `x=1 cmd`: the variables apply to this command only.
    let code = result.and_then(|_| run_command(shell, args, redirects, background));
    for (name, old) in saved.into_iter().rev() {
        set_var(shell, &name, old);
    }
    code
}

/// `NAME=value` → (NAME, raw value), if `word` is an assignment.
fn assignment(word: &str) -> Option<(&str, &str)> {
    let (name, value) = word.split_once('=')?;
    let mut chars = name.chars();
    let first = chars.next()?;
    let valid = (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    valid.then_some((name, value))
}

/// Set (or with `None`, unset) a variable in the shell and the process
/// environment, which is where children and lookups find it.
/// shortcut: every variable is exported; add unexported shell variables with `export` semantics in the POSIX milestone.
fn set_var(shell: &mut Shell, name: &str, value: Option<String>) {
    match value {
        Some(v) => {
            unsafe { std::env::set_var(name, &v) };
            shell.env.insert(name.to_string(), v);
        }
        None => {
            unsafe { std::env::remove_var(name) };
            shell.env.remove(name);
        }
    }
}

/// Run an already-expanded command: alias, function, builtin or program.
fn run_command(
    shell: &mut Shell,
    mut args: Vec<String>,
    redirects: Vec<Redirect>,
    background: bool,
) -> Result<i32> {
    // Special case: echo with redirects bypasses the normal builtin path
    if args[0] == "echo" && !redirects.is_empty() {
        return run_echo_redirect(&args, &redirects);
    }

    // Expand alias if one exists (but don't recurse on the same name)
    if let Some(alias_val) = shell.aliases.get(&args[0]).cloned() {
        let alias_args: Vec<String> = alias_val.split_whitespace().map(String::from).collect();
        if alias_args[0] != args[0] {
            let mut new_args = alias_args;
            new_args.extend(args.into_iter().skip(1));
            args = new_args;
        }
    }

    // User-defined function
    if shell.functions.contains_key(&args[0]) {
        let name = args[0].clone();
        let func_args = args[1..].to_vec();
        return run_function(shell, &name, &func_args);
    }

    // Shell builtin
    if let Some(code) = builtin::run_builtin(shell, &args) {
        return Ok(code);
    }

    // External command
    run_external(shell, &args, &redirects, background)
}
