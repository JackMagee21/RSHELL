//! xargs: runs a command with arguments read from input.

/// `xargs CMD`: Build and run commands from stdin.
pub fn builtin_xargs(args: &[String]) -> i32 {
    if args.len() < 2 {
        eprintln!("usage: xargs <command> [args...]");
        return 1;
    }

    let tmp = std::env::temp_dir().join("rshell_pipe_in.tmp");
    let input = match std::fs::read_to_string(&tmp) {
        Ok(s) => s,
        Err(_) => {
            eprintln!("xargs: no input (must be used in a pipeline)");
            return 1;
        }
    };

    let file_args: Vec<String> = input
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    if file_args.is_empty() {
        return 0;
    }

    let cmd_name = &args[1];
    let initial_args = &args[2..];

    let mut full_args: Vec<String> = vec![cmd_name.clone()];
    full_args.extend(initial_args.iter().cloned());
    full_args.extend(file_args);

    // Try as builtin first, then fall back to external
    // We need a shell reference for builtins that need it — for stateless
    // builtins (wc, grep, sort etc) we can call them directly
    match cmd_name.as_str() {
        "wc" => super::text::builtin_wc(&full_args),
        "grep" => super::grep::builtin_grep(&full_args),
        "sort" => super::text::builtin_sort(&full_args),
        "head" => super::text::builtin_head(&full_args),
        "tail" => super::text::builtin_tail(&full_args),
        "cat" => super::fs::builtin_cat(&full_args),
        "rm" => super::fs::builtin_rm(&full_args),
        "chmod" => super::fs::builtin_chmod(&full_args),
        _ => {
            // Fall back to external command
            crossterm::terminal::disable_raw_mode().ok();
            let mut cmd = std::process::Command::new(cmd_name);
            cmd.args(&full_args[1..]);
            let code = match cmd.status() {
                Ok(status) => status.code().unwrap_or(0),
                Err(e) => {
                    if e.kind() == std::io::ErrorKind::NotFound {
                        eprintln!("xargs: {}: command not found", cmd_name);
                    } else {
                        eprintln!("xargs: {}: {}", cmd_name, e);
                    }
                    1
                }
            };
            crossterm::terminal::enable_raw_mode().ok();
            code
        }
    }
}
