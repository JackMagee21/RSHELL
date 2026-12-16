//! User-defined functions (`name() { … }`, `function name`): spotting a definition and storing its body.

use super::{script, Shell};
use anyhow::Result;

/// A user-defined shell function.
#[derive(Debug, Clone)]
pub struct ShellFunction {
    pub body: Vec<String>,
}

/// Detect if a line starts a function definition, returning the function name.
pub fn parse_function_start(line: &str) -> Option<String> {
    let line = line.trim();

    if let Some(rest) = line.strip_prefix("function ") {
        let name = rest
            .split(|c: char| c == '(' || c == '{' || c.is_whitespace())
            .next()?
            .trim()
            .to_string();
        if !name.is_empty() {
            return Some(name);
        }
    }

    if let Some(paren) = line.find("()") {
        let name = line[..paren].trim().to_string();
        if !name.is_empty()
            && name.chars().all(|c| c.is_alphanumeric() || c == '_')
            && line[paren + 2..].trim().starts_with('{')
        {
            return Some(name);
        }
    }

    None
}

impl Shell {
    /// Store a function definition: `name() { cmd; cmd }` on one line, or
    /// with its body over several lines.
    pub(super) fn parse_inline_function(&mut self, input: &str, name: String) -> Result<()> {
        let open = match input.find('{') {
            Some(i) => i,
            None => {
                self.functions.insert(name, ShellFunction { body: vec![] });
                self.save_functions();
                return Ok(());
            }
        };
        let close = input.rfind('}').unwrap_or(input.len());
        let body_str = &input[open + 1..close];
        let body: Vec<String> = if body_str.contains('\n') {
            // Multi-line body: keep each complete command (e.g. a whole
            // if/fi block) together as one entry.
            script::split_commands(body_str)
                .0
                .into_iter()
                .map(|chunk| chunk.text.trim().to_string())
                .collect()
        } else {
            body_str
                .split(';')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };
        self.functions.insert(name, ShellFunction { body });
        self.save_functions();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
