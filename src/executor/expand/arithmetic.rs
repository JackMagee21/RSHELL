//! `$((…))` arithmetic: resolves variable names, then evaluates + - * / % and parentheses on 64-bit integers, with overflow as an error.

use super::{expand_word_single, lookup_var};
use crate::shell::Shell;
use anyhow::{bail, Result};

/// Evaluate `$((expr))`: expand `$`-references, then treat bare names as
/// variables (unset or empty = 0), as POSIX allows.
pub(super) fn arithmetic(shell: &Shell, expr: &str) -> Result<i64> {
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

/// Evaluate an integer expression with + - * / % and parentheses. Errors on division by zero, overflow and trailing text.
pub(super) fn eval_arithmetic(expr: &str) -> Result<i64> {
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
