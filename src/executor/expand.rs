// src/executor/expand.rs
//
// Word expansion, in POSIX order: tilde, parameter, command substitution
// and arithmetic, then field splitting, globbing and quote removal. Words
// arrive raw from the tokenizer, quotes included, so quoting decides what
// is expanded, split and globbed.

use crate::shell::Shell;
use anyhow::{bail, Result};
use std::cell::Cell;

thread_local! {
    /// Exit status of the most recent command substitution.
    static SUBST_STATUS: Cell<Option<i32>> = const { Cell::new(None) };
}

/// The exit status of the last `$(…)` since the previous call, if any.
pub fn take_subst_status() -> Option<i32> {
    SUBST_STATUS.take()
}

// ── Public API ────────────────────────────────────────────────────────────────

/// Expand a command's raw words into its final arguments.
pub fn expand_args(shell: &Shell, words: &[String]) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for word in words {
        out.extend(expand_word(shell, word)?);
    }
    Ok(out)
}

/// Expand one raw word into zero or more fields.
pub fn expand_word(shell: &Shell, raw: &str) -> Result<Vec<String>> {
    let mut fields = Fields::default();
    expand_into(shell, raw, &mut fields)?;
    Ok(fields.finish())
}

/// Expand one raw word into a single string, with no field splitting or
/// globbing: for assignment values and redirect targets.
pub fn expand_word_single(shell: &Shell, raw: &str) -> Result<String> {
    let mut fields = Fields {
        no_split: true,
        ..Fields::default()
    };
    expand_into(shell, raw, &mut fields)?;
    Ok(fields.text)
}

// ── Field building ────────────────────────────────────────────────────────────

/// The fields of a word being expanded. Quoted text is kept whole and its
/// glob characters escaped; unquoted expansion results are split on
/// whitespace and may glob.
#[derive(Default)]
struct Fields {
    done: Vec<String>,
    text: String,
    pattern: String,
    globs: bool,
    /// The current field exists even if empty (e.g. from `""`).
    started: bool,
    /// The current "…" held an empty `"$@"`, which makes no field at all.
    empty_at: bool,
    no_split: bool,
}

impl Fields {
    fn quoted(&mut self, s: &str) {
        self.text.push_str(s);
        self.pattern.push_str(&glob::Pattern::escape(s));
        self.started = true;
    }

    fn unquoted(&mut self, c: char) {
        self.text.push(c);
        self.pattern.push(c);
        self.globs |= matches!(c, '*' | '?' | '[');
        self.started = true;
    }

    /// An unquoted expansion result: split into fields on whitespace.
    fn split(&mut self, s: &str) {
        for c in s.chars() {
            if c.is_whitespace() && !self.no_split {
                self.end_field();
            } else {
                self.unquoted(c);
            }
        }
    }

    fn end_field(&mut self) {
        if !self.started {
            return;
        }
        let text = std::mem::take(&mut self.text);
        let pattern = std::mem::take(&mut self.pattern);
        if std::mem::take(&mut self.globs) {
            let options = glob::MatchOptions {
                require_literal_leading_dot: true, // `*` skips dotfiles, like sh
                ..Default::default()
            };
            let mut matches: Vec<String> = glob::glob_with(&pattern, options)
                .map(|paths| paths.flatten().map(|p| display_path(&p)).collect())
                .unwrap_or_default();
            if !matches.is_empty() {
                matches.sort();
                self.done.extend(matches);
                self.started = false;
                return;
            }
        }
        self.done.push(text);
        self.started = false;
    }

    fn finish(mut self) -> Vec<String> {
        self.end_field();
        self.done
    }
}

/// A matched path with `/` separators on every OS.
fn display_path(path: &std::path::Path) -> String {
    let s = path.display().to_string();
    if cfg!(windows) {
        s.replace('\\', "/")
    } else {
        s
    }
}

// ── The expander ──────────────────────────────────────────────────────────────

fn expand_into(shell: &Shell, raw: &str, f: &mut Fields) -> Result<()> {
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    let mut in_double = false;

    // Tilde at the start of an unquoted word
    if chars.first() == Some(&'~') && matches!(chars.get(1), None | Some('/')) {
        let home = dirs::home_dir().map(|h| h.display().to_string());
        if let Some(home) = home {
            f.quoted(&home);
            i = 1;
        }
    }

    while i < chars.len() {
        let c = chars[i];
        match c {
            '\'' if !in_double => {
                let end = find(&chars, i + 1, '\'')?;
                f.quoted(&chars[i + 1..end].iter().collect::<String>());
                i = end + 1;
            }
            '"' => {
                // A closing quote makes the field exist even if empty (`""`),
                // except `"$@"` with no parameters, which yields no field.
                if in_double && !std::mem::take(&mut f.empty_at) {
                    f.started = true;
                }
                in_double = !in_double;
                i += 1;
            }
            '\\' => {
                match chars.get(i + 1) {
                    // backslash-newline disappears
                    Some('\n') => {}
                    // Inside "…" a backslash only escapes these
                    Some(&n) if in_double && !matches!(n, '$' | '`' | '"' | '\\') => {
                        f.quoted(&format!("\\{n}"));
                    }
                    Some(&n) => f.quoted(&n.to_string()),
                    None => f.quoted("\\"),
                }
                i += 2;
            }
            '`' => {
                let end = find(&chars, i + 1, '`')?;
                let cmd: String = chars[i + 1..end].iter().collect();
                let out = command_substitution(shell, &cmd);
                if in_double {
                    f.quoted(&out)
                } else {
                    f.split(&out)
                }
                i = end + 1;
            }
            '$' => {
                i = expand_dollar(shell, &chars, i, in_double, f)?;
            }
            _ if in_double => {
                f.quoted(&c.to_string());
                i += 1;
            }
            _ => {
                f.unquoted(c);
                i += 1;
            }
        }
    }
    Ok(())
}

/// Expand the `$…` at `chars[i]`. Returns the index after it.
fn expand_dollar(
    shell: &Shell,
    chars: &[char],
    i: usize,
    in_double: bool,
    f: &mut Fields,
) -> Result<usize> {
    let put = |f: &mut Fields, s: &str| {
        if in_double {
            f.quoted(s)
        } else {
            f.split(s)
        }
    };

    match chars.get(i + 1) {
        Some('(') if chars.get(i + 2) == Some(&'(') => {
            let end = find(chars, i + 3, ')')?; // the first `)` of `))`
            if chars.get(end + 1) != Some(&')') {
                bail!("arithmetic: expected '))'");
            }
            let expr: String = chars[i + 3..end].iter().collect();
            let value = arithmetic(shell, &expr)?;
            put(f, &value.to_string());
            Ok(end + 2)
        }
        Some('(') => {
            let end = find(chars, i + 2, ')')?;
            let cmd: String = chars[i + 2..end].iter().collect();
            put(f, &command_substitution(shell, &cmd));
            Ok(end + 1)
        }
        Some('{') => {
            let end = find(chars, i + 2, '}')?;
            let name: String = chars[i + 2..end].iter().collect();
            // shortcut: only ${name}; ${name:-default} etc. come with the POSIX milestone
            put(f, &param(shell, &name));
            Ok(end + 1)
        }
        Some('@') if in_double => {
            // "$@": each positional parameter is its own field
            let args = positional(shell);
            f.empty_at = args.is_empty();
            for (n, arg) in args.iter().enumerate() {
                if n > 0 {
                    f.end_field();
                }
                f.quoted(arg);
            }
            Ok(i + 2)
        }
        Some(&c) if matches!(c, '?' | '$' | '#' | '@' | '*') || c.is_ascii_digit() => {
            put(f, &param(shell, &c.to_string()));
            Ok(i + 2)
        }
        Some(&c) if c.is_alphabetic() || c == '_' => {
            let len = chars[i + 1..]
                .iter()
                .take_while(|c| c.is_alphanumeric() || **c == '_')
                .count();
            let name: String = chars[i + 1..i + 1 + len].iter().collect();
            put(f, &param(shell, &name));
            Ok(i + 1 + len)
        }
        // A lone `$` is literal
        _ => {
            put(f, "$");
            Ok(i + 1)
        }
    }
}

/// Index of the `close` ending the quote or substitution that starts at
/// `from`, skipping nested quotes and parentheses.
fn find(chars: &[char], from: usize, close: char) -> Result<usize> {
    let mut i = from;
    while i < chars.len() {
        let c = chars[i];
        if c == close {
            return Ok(i);
        }
        if close != '\'' {
            match c {
                '\\' => i += 1,
                '\'' if close != '"' && close != '`' => i = find(chars, i + 1, '\'')?,
                '"' if close != '"' => i = find(chars, i + 1, '"')?,
                '(' if close == ')' => i = find(chars, i + 1, ')')?,
                _ => {}
            }
        }
        i += 1;
    }
    bail!("unterminated '{close}'")
}

// ── Parameters ────────────────────────────────────────────────────────────────

fn param(shell: &Shell, name: &str) -> String {
    match name {
        "?" => shell.last_exit_code.to_string(),
        "$" => std::process::id().to_string(),
        "#" => positional(shell).len().to_string(),
        "@" | "*" => positional(shell).join(" "),
        _ => lookup_var(shell, name),
    }
}

/// $1..$9 that are set.
/// shortcut: stops at $9; move positional params into Shell when adding `shift`.
fn positional(shell: &Shell) -> Vec<String> {
    (1..=9)
        .map_while(|i| shell.env.get(&i.to_string()).cloned())
        .collect()
}

fn lookup_var(shell: &Shell, name: &str) -> String {
    shell
        .env
        .get(name)
        .cloned()
        .or_else(|| std::env::var(name).ok())
        .unwrap_or_default()
}

// ── Arithmetic ────────────────────────────────────────────────────────────────

/// Evaluate `$((expr))`: expand `$`-references, then treat bare names as
/// variables (unset or empty = 0), as POSIX allows.
fn arithmetic(shell: &Shell, expr: &str) -> Result<i64> {
    let expr = expand_word_single(shell, expr)?;
    let mut resolved = String::new();
    let mut chars = expr.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_alphabetic() || c == '_' {
            let mut name = String::new();
            while let Some(c) = chars.next_if(|c| c.is_alphanumeric() || *c == '_') {
                name.push(c);
            }
            let value = lookup_var(shell, &name);
            resolved.push_str(if value.trim().is_empty() {
                "0"
            } else {
                value.trim()
            });
        } else {
            resolved.push(c);
            chars.next();
        }
    }
    eval_arithmetic(&resolved).map_err(|e| anyhow::anyhow!("arithmetic: {e}"))
}

// ── Command substitution ──────────────────────────────────────────────────────

/// Run `cmd` inside RShell, in a copy of the shell so variable, `cd` and
/// function changes stay inside it (POSIX subshell), and return its output
/// minus trailing newlines.
fn command_substitution(shell: &Shell, cmd: &str) -> String {
    let mut sub = shell.clone();
    sub.persist = false;
    sub.subshell = true;

    let cwd = std::env::current_dir().ok();
    let env_before: Vec<_> = std::env::vars_os().collect();

    let out = super::pipeline::capture_stdout(|| {
        sub.run_script(cmd, "$(…)");
    });
    SUBST_STATUS.set(Some(sub.exit_requested.unwrap_or(sub.last_exit_code)));

    // Undo the process-wide changes the subshell made.
    if let Some(cwd) = cwd {
        std::env::set_current_dir(cwd).ok();
    }
    for (key, _) in std::env::vars_os() {
        if !env_before.iter().any(|(k, _)| *k == key) {
            unsafe { std::env::remove_var(&key) };
        }
    }
    for (key, value) in env_before {
        // Windows' hidden per-drive keys (`=C:`) can't be passed to set_var.
        if key.to_string_lossy().starts_with('=') {
            continue;
        }
        if std::env::var_os(&key).as_ref() != Some(&value) {
            unsafe { std::env::set_var(&key, &value) };
        }
    }

    let text = String::from_utf8_lossy(&out);
    text.trim_end_matches(['\n', '\r']).to_string()
}

fn eval_arithmetic(expr: &str) -> Result<i64> {
    let (value, rest) = parse_additive(expr.trim())?;
    if !rest.trim().is_empty() {
        bail!("unexpected '{}'", rest.trim());
    }
    Ok(value)
}

/// Checked i64 arithmetic: overflow is an error, not a panic.
fn checked(value: Option<i64>) -> Result<i64> {
    value.ok_or_else(|| anyhow::anyhow!("integer overflow"))
}

fn parse_additive(s: &str) -> Result<(i64, &str)> {
    let (mut left, mut rest) = parse_multiplicative(s)?;
    loop {
        let r = rest.trim_start();
        if let Some(r) = r.strip_prefix('+') {
            let (right, new_rest) = parse_multiplicative(r.trim_start())?;
            left = checked(left.checked_add(right))?;
            rest = new_rest;
        } else if let Some(r) = r.strip_prefix('-') {
            let (right, new_rest) = parse_multiplicative(r.trim_start())?;
            left = checked(left.checked_sub(right))?;
            rest = new_rest;
        } else {
            break;
        }
    }
    Ok((left, rest))
}

fn parse_multiplicative(s: &str) -> Result<(i64, &str)> {
    let (mut left, mut rest) = parse_unary(s)?;
    loop {
        let r = rest.trim_start();
        if let Some(r) = r.strip_prefix('*') {
            let (right, new_rest) = parse_unary(r.trim_start())?;
            left = checked(left.checked_mul(right))?;
            rest = new_rest;
        } else if let Some(r) = r.strip_prefix('/') {
            let (right, new_rest) = parse_unary(r.trim_start())?;
            if right == 0 {
                anyhow::bail!("division by zero");
            }
            left = checked(left.checked_div(right))?;
            rest = new_rest;
        } else if let Some(r) = r.strip_prefix('%') {
            let (right, new_rest) = parse_unary(r.trim_start())?;
            if right == 0 {
                anyhow::bail!("modulo by zero");
            }
            left = checked(left.checked_rem(right))?;
            rest = new_rest;
        } else {
            break;
        }
    }
    Ok((left, rest))
}

fn parse_unary(s: &str) -> Result<(i64, &str)> {
    let s = s.trim_start();
    if let Some(r) = s.strip_prefix('-') {
        let (val, rest) = parse_primary(r.trim_start())?;
        Ok((checked(val.checked_neg())?, rest))
    } else if let Some(r) = s.strip_prefix('+') {
        parse_primary(r.trim_start())
    } else {
        parse_primary(s)
    }
}

fn parse_primary(s: &str) -> Result<(i64, &str)> {
    let s = s.trim_start();
    if let Some(r) = s.strip_prefix('(') {
        let (val, rest) = parse_additive(r.trim_start())?;
        match rest.trim_start().strip_prefix(')') {
            Some(rest) => Ok((val, rest)),
            None => anyhow::bail!("expected closing )"),
        }
    } else {
        let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        if end == 0 {
            anyhow::bail!("expected number, got: {}", s);
        }
        Ok((s[..end].parse()?, &s[end..]))
    }
}

#[cfg(test)]
mod tests;
