// src/shell/script.rs
//
// Running multi-line shell text: script files, `rSHELL -c`, piped stdin,
// `source`, and function bodies. Also holds the "is this input complete?"
// check the interactive prompt uses to decide whether to show '...'.

use super::Shell;

// ── Incomplete input detection ────────────────────────────────────────────────

/// Returns true if the input is incomplete and we should keep reading.
/// Handles trailing operators, unclosed quotes, and open block keywords.
pub fn is_incomplete(input: &str) -> bool {
    let trimmed = input.trim_end();

    // Trailing operator means more input is expected
    if trimmed.ends_with('|')
        || trimmed.ends_with("&&")
        || trimmed.ends_with("||")
        || ends_with_line_continuation(trimmed)
    {
        return true;
    }

    // Unclosed quotes
    let (plain, open_quote) = strip_quotes(trimmed);
    if open_quote {
        return true;
    }

    // Open blocks: do/then and unclosed '{'. Closed by done/fi and '}'.
    let open_blocks =
        count_keyword(&plain, "do") + count_keyword(&plain, "then") + brace_depth(&plain);

    let close_blocks = count_keyword(&plain, "done") + count_keyword(&plain, "fi");

    open_blocks > close_blocks
}

/// Replace quoted text and escaped characters with spaces, so keywords and
/// braces inside them are ignored. Also returns whether a quote is still open.
fn strip_quotes(s: &str) -> (String, bool) {
    let mut out = String::with_capacity(s.len());
    let mut in_single = false;
    let mut in_double = false;
    let mut subst_depth = 0usize; // open `$(` (and parentheses inside them)
    let mut in_backtick = false;
    let mut chars = s.chars().peekable();
    let mut word_start = true;
    while let Some(c) = chars.next() {
        let quoted = in_single || in_double || subst_depth > 0 || in_backtick;
        // An unquoted `#` starting a word comments out the rest of the line,
        // so quotes and keywords in comments don't count (`$#` is not one).
        if c == '#' && !quoted && word_start {
            for c in chars.by_ref() {
                if c == '\n' {
                    out.push('\n');
                    break;
                }
            }
            word_start = true;
            continue;
        }
        word_start = !quoted && (c.is_whitespace() || c == ';');
        match c {
            '\\' if !in_single => {
                chars.next();
                out.push(' ');
            }
            '\'' if !in_double => {
                in_single = !in_single;
                out.push(' ');
            }
            '"' if !in_single => {
                in_double = !in_double;
                out.push(' ');
            }
            '$' if !in_single && chars.peek() == Some(&'(') => {
                chars.next();
                subst_depth += 1;
                out.push_str("  ");
            }
            '(' if subst_depth > 0 && !in_single && !in_double => {
                subst_depth += 1;
                out.push(' ');
            }
            ')' if subst_depth > 0 && !in_single && !in_double => {
                subst_depth -= 1;
                out.push(' ');
            }
            '`' if !in_single => {
                in_backtick = !in_backtick;
                out.push(' ');
            }
            _ => out.push(if quoted { ' ' } else { c }),
        }
    }
    let open = in_single || in_double || subst_depth > 0 || in_backtick;
    (out, open)
}

/// Count how many times a word-boundary keyword appears in a string.
fn count_keyword(s: &str, keyword: &str) -> usize {
    let mut count = 0;
    let mut pos = 0;
    while pos + keyword.len() <= s.len() {
        // Bytes, not &str: `pos` can land inside a multi-byte character.
        if s.as_bytes()[pos..].starts_with(keyword.as_bytes()) {
            let before = pos == 0
                || s.as_bytes()[pos - 1].is_ascii_whitespace()
                || s.as_bytes()[pos - 1] == b';';
            let after_pos = pos + keyword.len();
            let after = after_pos == s.len()
                || s.as_bytes()[after_pos].is_ascii_whitespace()
                || s.as_bytes()[after_pos] == b';';
            if before && after {
                count += 1;
            }
        }
        pos += 1;
    }
    count
}

/// Number of '{' not yet closed by a '}'.
fn brace_depth(s: &str) -> usize {
    let mut depth: i32 = 0;
    let mut in_single = false;
    let mut in_double = false;
    for c in s.chars() {
        match c {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '{' if !in_single && !in_double => depth += 1,
            '}' if !in_single && !in_double => depth -= 1,
            _ => {}
        }
    }
    // If depth > 0 there are unclosed braces — treat each as an open block
    depth.max(0) as usize
}

// ── Splitting text into complete commands ─────────────────────────────────────

/// One complete command from multi-line text, and the line it starts on.
#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    /// 1-based line number of the command's first line.
    pub line: usize,
    pub text: String,
}

/// Split multi-line text into complete commands. Lines are joined while a
/// block, quote or trailing operator is still open, and backslash-newline
/// is removed (POSIX line continuation). Blank and comment-only lines are
/// skipped unless they're inside a quote.
///
/// The second value is the start line of a command still open at the end
/// of the text, if there is one; it is not included in the chunks.
pub fn split_commands(text: &str) -> (Vec<Chunk>, Option<usize>) {
    let mut chunks = Vec::new();
    let mut buf = String::new();
    let mut start = 0;

    for (i, raw) in text.lines().enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let in_quote = !buf.is_empty() && strip_quotes(&buf).1;
        let skippable = {
            let t = line.trim_start();
            t.is_empty() || t.starts_with('#')
        };

        if buf.is_empty() {
            if skippable {
                continue;
            }
            start = i + 1;
        } else if ends_with_line_continuation(&buf) {
            buf.pop();
        } else if skippable && !in_quote {
            continue;
        } else {
            buf.push('\n');
        }
        buf.push_str(line);

        if !is_incomplete(&buf) {
            chunks.push(Chunk {
                line: start,
                text: std::mem::take(&mut buf),
            });
        }
    }

    let unterminated = (!buf.is_empty()).then_some(start);
    (chunks, unterminated)
}

/// True if `s` ends in a backslash that escapes the newline after it, i.e.
/// an odd number of trailing backslashes outside single quotes.
fn ends_with_line_continuation(s: &str) -> bool {
    let trailing = s.chars().rev().take_while(|&c| c == '\\').count();
    if trailing % 2 == 0 {
        return false;
    }
    // Inside single quotes a backslash is literal.
    let before = &s[..s.len() - 1];
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = before.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' if !in_single => {
                chars.next();
            }
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            _ => {}
        }
    }
    !in_single
}

// ── Running scripts ───────────────────────────────────────────────────────────

impl Shell {
    /// Run multi-line shell text, such as a script file. `name` labels
    /// error messages. Returns the exit status of the last command.
    pub fn run_script(&mut self, text: &str, name: &str) -> i32 {
        let (chunks, unterminated) = split_commands(text);
        for chunk in chunks {
            if let Err(e) = self.eval(&chunk.text) {
                eprintln!("rshell: {name}: line {}: {e}", chunk.line);
                self.last_exit_code = 1;
            }
            if self.exit_requested.is_some() || (self.exit_on_error && self.last_exit_code != 0) {
                break;
            }
        }
        if let Some(line) = unterminated {
            eprintln!("rshell: {name}: line {line}: syntax error: unexpected end of file");
            self.last_exit_code = 2;
        }
        self.last_exit_code
    }

    /// Set $0 and the positional parameters $1.. for a script or `-c` run.
    pub fn set_script_args(&mut self, name: &str, args: &[String]) {
        let mut set = |key: String, value: &str| {
            self.env.insert(key.clone(), value.to_string());
            unsafe { std::env::set_var(&key, value) };
        };
        set("0".to_string(), name);
        for (i, arg) in args.iter().enumerate() {
            set((i + 1).to_string(), arg);
        }
        // Clear stale $N inherited from the environment.
        for i in args.len() + 1..=9 {
            let key = i.to_string();
            self.env.remove(&key);
            unsafe { std::env::remove_var(&key) };
        }
    }
}

#[cfg(test)]
mod tests;
