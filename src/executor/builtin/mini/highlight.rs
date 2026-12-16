//! Syntax highlighting for mini: colours keywords, strings, numbers and comments for Rust, Python, JS/TS and shell files.

/// `line` with ANSI colours for the language its file extension `ext` names; unknown extensions are returned unchanged.
pub(super) fn highlight_line(line: &str, ext: &str) -> String {
    match ext {
        "rs" => highlight_rust(line),
        "py" => highlight_python(line),
        "js" | "ts" => highlight_js(line),
        "sh" | "bash" | "zsh" => highlight_shell(line),
        _ => line.to_string(),
    }
}

/// Highlights Rust: keywords, strings, numbers, `//` comments.
fn highlight_rust(line: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "fn", "let", "mut", "pub", "use", "mod", "struct", "enum", "impl", "trait", "if", "else",
        "for", "while", "loop", "match", "return", "self", "Self", "super", "crate", "true",
        "false", "const", "static", "type", "where", "async", "await", "move", "ref", "in",
        "break", "continue", "as", "dyn", "extern", "unsafe", "Box", "Option", "Result", "Some",
        "None", "Ok", "Err", "Vec", "String",
    ];
    colorize(
        line, KEYWORDS, "\x1b[34m", "\x1b[32m", "\x1b[33m", "\x1b[90m", "//",
    )
}

/// Highlights Python: keywords, strings, numbers, `#` comments.
fn highlight_python(line: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "def", "class", "if", "elif", "else", "for", "while", "return", "import", "from", "as",
        "with", "try", "except", "finally", "raise", "pass", "break", "continue", "lambda",
        "yield", "global", "nonlocal", "True", "False", "None", "and", "or", "not", "in", "is",
    ];
    colorize(
        line, KEYWORDS, "\x1b[34m", "\x1b[32m", "\x1b[33m", "\x1b[90m", "#",
    )
}

/// Highlights JavaScript/TypeScript: keywords, strings, numbers, `//` comments.
fn highlight_js(line: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "function",
        "const",
        "let",
        "var",
        "if",
        "else",
        "for",
        "while",
        "return",
        "class",
        "new",
        "this",
        "import",
        "export",
        "default",
        "async",
        "await",
        "try",
        "catch",
        "finally",
        "throw",
        "true",
        "false",
        "null",
        "undefined",
        "typeof",
        "instanceof",
        "in",
        "of",
    ];
    colorize(
        line, KEYWORDS, "\x1b[34m", "\x1b[32m", "\x1b[33m", "\x1b[90m", "//",
    )
}

/// Highlights shell scripts: keywords, strings, numbers, `#` comments.
fn highlight_shell(line: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "if", "then", "else", "elif", "fi", "for", "in", "do", "done", "while", "case", "esac",
        "function", "return", "local", "export", "echo", "source", "alias", "cd", "exit",
    ];
    colorize(
        line, KEYWORDS, "\x1b[34m", "\x1b[32m", "\x1b[33m", "\x1b[90m", "#",
    )
}

/// Apply colour to keywords, strings, numbers, and comments in a line.
/// keyword_col, string_col, number_col, comment_col are ANSI escape prefixes.
fn colorize(
    line: &str,
    keywords: &[&str],
    keyword_col: &str,
    string_col: &str,
    number_col: &str,
    comment_col: &str,
    comment_prefix: &str,
) -> String {
    // If the whole line is a comment, colour it entirely
    let trimmed = line.trim_start();
    if trimmed.starts_with(comment_prefix) {
        return format!("{}{}\x1b[0m", comment_col, line);
    }

    // Find inline comment position (crude but effective)
    let comment_pos = find_comment_pos(line, comment_prefix);

    let (code_part, comment_part) = if let Some(pos) = comment_pos {
        (&line[..pos], Some(&line[pos..]))
    } else {
        (line, None)
    };

    let mut out = String::new();
    let mut chars = code_part.chars().peekable();
    let mut word = String::new();

    let flush_word = |word: &mut String, out: &mut String| {
        if word.is_empty() {
            return;
        }
        // Check if it's a keyword
        if keywords.contains(&word.as_str()) {
            out.push_str(&format!("{}{}\x1b[0m", keyword_col, word));
        }
        // Check if it's a number
        else if word.chars().all(|c| c.is_ascii_digit() || c == '.') && !word.is_empty() {
            out.push_str(&format!("{}{}\x1b[0m", number_col, word));
        } else {
            out.push_str(word);
        }
        word.clear();
    };

    let mut in_string = false;
    let mut string_char = '"';

    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            if c == '\\' {
                // Escaped char — consume next
                if let Some(nc) = chars.next() {
                    out.push(nc);
                }
            } else if c == string_char {
                out.push_str("\x1b[0m");
                in_string = false;
            }
            continue;
        }

        if c == '"' || c == '\'' {
            flush_word(&mut word, &mut out);
            in_string = true;
            string_char = c;
            out.push_str(string_col);
            out.push(c);
            continue;
        }

        if c.is_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            flush_word(&mut word, &mut out);
            out.push(c);
        }
    }
    flush_word(&mut word, &mut out);

    if let Some(comment) = comment_part {
        out.push_str(&format!("{}{}\x1b[0m", comment_col, comment));
    }

    out
}

/// Find the position of a comment marker that isn't inside a string.
fn find_comment_pos(line: &str, prefix: &str) -> Option<usize> {
    let mut in_string = false;
    let mut string_char = '"';
    let chars: Vec<char> = line.chars().collect();
    let pchars: Vec<char> = prefix.chars().collect();

    let mut i = 0;
    while i < chars.len() {
        if in_string {
            if chars[i] == '\\' {
                i += 2;
                continue;
            }
            if chars[i] == string_char {
                in_string = false;
            }
        } else {
            if chars[i] == '"' || chars[i] == '\'' {
                in_string = true;
                string_char = chars[i];
            } else if chars[i..].starts_with(&pchars) {
                return Some(line.char_indices().nth(i).map(|(b, _)| b).unwrap_or(i));
            }
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests;
