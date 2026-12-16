//! Controlling the session: history, exit, source, clear, sleep.

use crate::shell::Shell;

/// `history`: Show command history.
pub fn builtin_history(shell: &Shell) -> i32 {
    for (i, line) in shell.history.iter().enumerate() {
        println!("{:4}  {}", i + 1, line);
    }
    0
}

/// `exit [N]`: exit with status N, or the last command's status.
pub fn builtin_exit(shell: &mut Shell, args: &[String]) -> i32 {
    let code = match args.get(1) {
        None => shell.last_exit_code,
        Some(n) => match n.parse::<i64>() {
            // Like other shells, only the low 8 bits reach the parent.
            Ok(n) => (n & 0xff) as i32,
            Err(_) => {
                eprintln!("exit: {n}: numeric argument required");
                2
            }
        },
    };
    if shell.subshell {
        // Inside $(…): end the subshell only; execution unwinds from here.
        shell.exit_requested = Some(code);
        return code;
    }
    std::process::exit(code)
}

/// `source FILE`: Execute commands from a file.
pub fn builtin_source(shell: &mut Shell, args: &[String]) -> i32 {
    if args.len() < 2 {
        eprintln!("source: filename required");
        return 1;
    }
    let path = shell.cwd.join(&args[1]);
    match std::fs::read_to_string(&path) {
        Ok(content) => shell.run_script(&content, &args[1]),
        Err(e) => {
            eprintln!("source: {}: {e}", args[1]);
            1
        }
    }
}

/// `clear / cls`: Clear the screen.
pub fn builtin_clear() -> i32 {
    print!("\x1B[2J\x1B[H");
    use std::io::Write;
    std::io::stdout().flush().ok();
    0
}

/// `sleep SECS`: Wait for N seconds.
pub fn builtin_sleep(args: &[String]) -> i32 {
    if args.len() < 2 {
        eprintln!("usage: sleep <seconds>");
        return 1;
    }
    match args[1].parse::<f64>() {
        Ok(secs) => {
            std::thread::sleep(std::time::Duration::from_secs_f64(secs));
            0
        }
        Err(_) => {
            eprintln!("sleep: invalid time: {}", args[1]);
            1
        }
    }
}
