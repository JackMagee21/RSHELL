//! ls: lists directories in columns or long format (-l), with colours and human sizes.

use crate::shell::Shell;

/// `ls [-la] [dir]`: List directory contents.
pub fn builtin_ls(shell: &Shell, args: &[String]) -> i32 {
    let mut show_hidden = false;
    let mut long_format = false;
    let mut targets: Vec<std::path::PathBuf> = Vec::new();

    for arg in &args[1..] {
        if arg.starts_with('-') {
            for ch in arg.chars().skip(1) {
                match ch {
                    'a' | 'A' => show_hidden = true,
                    'l' => long_format = true,
                    _ => {}
                }
            }
        } else {
            let joined = shell.cwd.join(arg);
            targets.push(std::path::PathBuf::from(normalise_str(
                &joined.display().to_string(),
            )));
        }
    }

    if targets.is_empty() {
        targets.push(normalise_cwd(&shell.cwd));
    }

    let mut code = 0;
    for target in &targets {
        if target.is_file() {
            let name = target
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| target.display().to_string());
            if long_format {
                if let Ok(meta) = target.metadata() {
                    println!(
                        "-  {:>10}  {}",
                        format_size(meta.len()),
                        color_name(&name, false, target)
                    );
                }
            } else {
                println!("{}", color_name(&name, false, target));
            }
            continue;
        }

        let entries = match std::fs::read_dir(target) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("ls: {}: {}", target.display(), e);
                code = 1;
                continue;
            }
        };

        let mut items: Vec<std::fs::DirEntry> = entries
            .flatten()
            .filter(|e| show_hidden || !e.file_name().to_string_lossy().starts_with('.'))
            .collect();

        items.sort_by(|a, b| {
            let ad = a.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let bd = b.file_type().map(|t| t.is_dir()).unwrap_or(false);
            match (ad, bd) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => a.file_name().cmp(&b.file_name()),
            }
        });

        if long_format {
            for item in &items {
                let meta = match item.metadata() {
                    Ok(m) => m,
                    Err(_) => continue,
                };
                let name = item.file_name().to_string_lossy().to_string();
                let is_dir = meta.is_dir();
                println!(
                    "{} {:>10}  {}",
                    if is_dir { "d" } else { "-" },
                    format_size(meta.len()),
                    color_name(&name, is_dir, &item.path())
                );
            }
            continue;
        }

        let names: Vec<String> = items
            .iter()
            .map(|item| {
                let name = item.file_name().to_string_lossy().to_string();
                let is_dir = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
                color_name(&name, is_dir, &item.path())
            })
            .collect();

        let max_len = names.iter().map(|n| strip_ansi_len(n)).max().unwrap_or(0);
        let col_width = (max_len + 2).max(16);
        let cols = (80usize / col_width).max(1);

        for (i, name) in names.iter().enumerate() {
            let padding = col_width.saturating_sub(strip_ansi_len(name));
            print!("{}{}", name, " ".repeat(padding));
            if (i + 1) % cols == 0 {
                println!();
            }
        }
        // `% cols` rather than `is_multiple_of`, which needs Rust 1.90+
        #[allow(clippy::manual_is_multiple_of)]
        if !names.is_empty() && names.len() % cols != 0 {
            println!();
        }
    }
    code
}

fn normalise_str(s: &str) -> String {
    let s = s.trim_start_matches("\\\\?\\");
    s.replace('\\', "/")
}

fn normalise_cwd(p: &std::path::Path) -> std::path::PathBuf {
    std::path::PathBuf::from(normalise_str(&p.display().to_string()))
}

/// Visible width of `s`: its length with ANSI colour codes left out.
pub fn strip_ansi_len(s: &str) -> usize {
    let mut len = 0;
    let mut in_escape = false;
    for ch in s.chars() {
        if ch == '\x1b' {
            in_escape = true;
        } else if in_escape && ch.is_ascii_alphabetic() {
            in_escape = false;
        } else if !in_escape {
            len += 1;
        }
    }
    len
}

/// A byte count as a short human size (`500B`, `2.0K`, `5.0M`, `3.0G`).
pub fn format_size(size: u64) -> String {
    if size >= 1_073_741_824 {
        format!("{:.1}G", size as f64 / 1_073_741_824.0)
    } else if size >= 1_048_576 {
        format!("{:.1}M", size as f64 / 1_048_576.0)
    } else if size >= 1024 {
        format!("{:.1}K", size as f64 / 1024.0)
    } else {
        format!("{}B", size)
    }
}

/// `name` coloured for ls: blue with a trailing `/` for directories, green for executables.
pub fn color_name(name: &str, is_dir: bool, path: &std::path::Path) -> String {
    if is_dir {
        format!("\x1b[34m{}/\x1b[0m", name)
    } else if is_executable(path) {
        format!("\x1b[32m{}\x1b[0m", name)
    } else {
        name.to_string()
    }
}

/// Whether `path` is executable: any execute bit on Unix, an .exe/.bat/.cmd extension on Windows.
pub fn is_executable(path: &std::path::Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(windows)]
    {
        path.extension()
            .map(|e| matches!(e.to_str(), Some("exe") | Some("bat") | Some("cmd")))
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests;
