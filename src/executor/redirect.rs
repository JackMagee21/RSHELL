//! Redirects (`>`, `>>`, `<`, `2>`): expands their targets, and writes `echo` output straight to a file.

use super::expand::expand_word_single;
use crate::parser::ast::Redirect;
use crate::shell::Shell;
use anyhow::Result;
use std::fs::OpenOptions;

/// Expand each redirect's target word (variables, `~`, quotes) to a single file name.
pub(super) fn expand_redirects(shell: &Shell, redirects: Vec<Redirect>) -> Result<Vec<Redirect>> {
    redirects
        .into_iter()
        .map(|r| expand_redirect(shell, r))
        .collect()
}

/// Expand a redirect's target filename.
pub(super) fn expand_redirect(shell: &Shell, r: Redirect) -> Result<Redirect> {
    let file = |f: &str| expand_word_single(shell, f);
    Ok(match r {
        Redirect::StdoutTo(f) => Redirect::StdoutTo(file(&f)?),
        Redirect::StdoutAppend(f) => Redirect::StdoutAppend(file(&f)?),
        Redirect::StdinFrom(f) => Redirect::StdinFrom(file(&f)?),
        Redirect::StderrTo(f) => Redirect::StderrTo(file(&f)?),
        Redirect::StderrToStdout => Redirect::StderrToStdout,
    })
}

/// Handle `echo` when its output is being redirected (> or >>).
pub(super) fn run_echo_redirect(args: &[String], redirects: &[Redirect]) -> Result<i32> {
    let mut start = 1;
    let mut no_newline = false;

    if args.get(1).map(|s| s.as_str()) == Some("-n") {
        no_newline = true;
        start = 2;
    }

    let output = args[start..]
        .join(" ")
        .replace("\\n", "\n")
        .replace("\\t", "\t");

    for redirect in redirects {
        match redirect {
            Redirect::StdoutTo(file) => {
                let content = if no_newline {
                    output.clone()
                } else {
                    format!("{}\n", output)
                };
                return Ok(std::fs::write(file, content).map(|_| 0).unwrap_or(1));
            }
            Redirect::StdoutAppend(file) => {
                use std::io::Write;
                let content = if no_newline {
                    output.clone()
                } else {
                    format!("{}\n", output)
                };
                let mut f = OpenOptions::new().append(true).create(true).open(file)?;
                f.write_all(content.as_bytes())?;
                return Ok(0);
            }
            _ => {}
        }
    }

    Ok(0)
}

#[cfg(test)]
mod tests;
