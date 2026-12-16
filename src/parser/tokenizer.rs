//! Converts a raw input string into a flat list of tokens. Words keep their
//! raw text (quotes included); expansion and quote removal happen at run
//! time in executor::expand, as POSIX specifies.

use anyhow::Result;

/// A word (raw text, quotes kept) or an operator.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Word(String),
    Pipe,
    And,
    Or,
    Semicolon,
    Ampersand,
    RedirectOut,
    RedirectAppend,
    RedirectIn,
    RedirectErr,
    RedirectErrOut,
}

/// Split `input` into words and operators. Errors on an unterminated quote or `$(`.
pub fn tokenize(input: &str) -> Result<Vec<Token>> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();

    while let Some(&c) = chars.peek() {
        match c {
            ' ' | '\t' | '\n' | '\r' => {
                chars.next();
            }

            '|' => {
                chars.next();
                if chars.peek() == Some(&'|') {
                    chars.next();
                    tokens.push(Token::Or);
                } else {
                    tokens.push(Token::Pipe);
                }
            }

            '&' => {
                chars.next();
                if chars.peek() == Some(&'&') {
                    chars.next();
                    tokens.push(Token::And);
                } else {
                    tokens.push(Token::Ampersand);
                }
            }

            ';' => {
                chars.next();
                tokens.push(Token::Semicolon);
            }

            '>' => {
                chars.next();
                if chars.peek() == Some(&'>') {
                    chars.next();
                    tokens.push(Token::RedirectAppend);
                } else {
                    tokens.push(Token::RedirectOut);
                }
            }

            '<' => {
                chars.next();
                tokens.push(Token::RedirectIn);
            }

            '2' if chars.clone().nth(1) == Some('>') => {
                let s: String = chars.clone().take(4).collect();
                let len = if s == "2>&1" { 4 } else { 2 };
                for _ in 0..len {
                    chars.next();
                }
                tokens.push(if len == 4 {
                    Token::RedirectErrOut
                } else {
                    Token::RedirectErr
                });
            }

            // A '#' starting a word comments out the rest of the line.
            '#' => while chars.next_if(|&c| c != '\n').is_some() {},

            // backslash-newline between words = line continuation
            '\\' if chars.clone().nth(1) == Some('\n') => {
                chars.next();
                chars.next();
            }

            _ => tokens.push(Token::Word(read_word(&mut chars)?)),
        }
    }

    Ok(tokens)
}

/// Read one word up to the next unquoted metacharacter, keeping its raw
/// text: quotes, backslashes, `$(…)`, `${…}` and backticks are left in for
/// the expansion step (`executor::expand`) to interpret.
pub fn read_word(chars: &mut std::iter::Peekable<std::str::Chars>) -> Result<String> {
    let mut word = String::new();
    while let Some(&c) = chars.peek() {
        if matches!(c, ' ' | '\t' | '\n' | '\r' | '|' | '&' | ';' | '>' | '<') {
            break;
        }
        chars.next();
        word.push(c);
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    word.push(next);
                }
            }
            '\'' => read_until(chars, &mut word, '\'')?,
            '"' => read_until(chars, &mut word, '"')?,
            '`' => read_until(chars, &mut word, '`')?,
            '$' if chars.peek() == Some(&'(') => {
                word.push(chars.next().unwrap());
                read_until(chars, &mut word, ')')?;
            }
            '$' if chars.peek() == Some(&'{') => {
                word.push(chars.next().unwrap());
                read_until(chars, &mut word, '}')?;
            }
            _ => {}
        }
    }
    Ok(word)
}

/// Copy characters into `word` up to and including the `close` that ends
/// the quote or substitution just opened, honouring nesting and quotes
/// inside it. Errors if the input ends first.
fn read_until(
    chars: &mut std::iter::Peekable<std::str::Chars>,
    word: &mut String,
    close: char,
) -> Result<()> {
    let literal = close == '\''; // nothing is special inside single quotes
    while let Some(c) = chars.next() {
        word.push(c);
        if c == close {
            return Ok(());
        }
        if literal {
            continue;
        }
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    word.push(next);
                }
            }
            '\'' if close == ')' || close == '}' => read_until(chars, word, '\'')?,
            '"' if close != '"' => read_until(chars, word, '"')?,
            '`' if close != '`' => read_until(chars, word, '`')?,
            '(' if close == ')' => read_until(chars, word, ')')?,
            '$' if chars.peek() == Some(&'(') => {
                word.push(chars.next().unwrap());
                read_until(chars, word, ')')?;
            }
            '$' if chars.peek() == Some(&'{') => {
                word.push(chars.next().unwrap());
                read_until(chars, word, '}')?;
            }
            _ => {}
        }
    }
    let what = match close {
        '\'' => "single quote",
        '"' => "double quote",
        '`' => "backquote",
        ')' => "$(",
        _ => "${",
    };
    anyhow::bail!("unterminated {what}")
}

#[cfg(test)]
mod tests;
