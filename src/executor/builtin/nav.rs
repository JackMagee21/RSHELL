//! Moving around directories: cd, pwd, and the pushd/popd/dirs stack.

use crate::shell::Shell;
use std::path::PathBuf;

/// `cd [dir]`: Change directory (- for previous, ~ for home).
pub fn builtin_cd(shell: &mut Shell, args: &[String]) -> i32 {
    let target: PathBuf = match args.get(1).map(|s| s.as_str()) {
        None | Some("~") => match dirs::home_dir() {
            Some(h) => h,
            None => {
                eprintln!("cd: cannot find home directory");
                return 1;
            }
        },
        Some("-") => match &shell.prev_dir {
            Some(p) => p.clone(),
            None => {
                eprintln!("cd: no previous directory");
                return 1;
            }
        },
        Some(path) => {
            if path.starts_with("~/") || path.starts_with("~\\") {
                dirs::home_dir().unwrap_or_default().join(&path[2..])
            } else {
                shell.cwd.join(path)
            }
        }
    };

    let target = match target.canonicalize() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("cd: {}: {}", args.get(1).unwrap_or(&String::new()), e);
            return 1;
        }
    };

    match std::env::set_current_dir(&target) {
        Ok(_) => {
            shell.prev_dir = Some(shell.cwd.clone());
            shell.cwd = target;
            0
        }
        Err(e) => {
            eprintln!("cd: {e}");
            1
        }
    }
}

/// `pwd`: Print working directory.
pub fn builtin_pwd(shell: &Shell) -> i32 {
    println!("{}", shell.cwd.display());
    0
}

/// `pushd [dir]`: Push directory onto stack and cd.
pub fn builtin_pushd(shell: &mut Shell, args: &[String]) -> i32 {
    match args.get(1) {
        Some(dir) => {
            shell.dir_stack.push(shell.cwd.clone());
            let cd_args = vec!["cd".to_string(), dir.clone()];
            let result = builtin_cd(shell, &cd_args);
            if result != 0 {
                shell.dir_stack.pop();
                return result;
            }
        }
        None => match shell.dir_stack.pop() {
            Some(top) => {
                shell.dir_stack.push(shell.cwd.clone());
                let dir_str = top.display().to_string();
                let cd_args = vec!["cd".to_string(), dir_str];
                if builtin_cd(shell, &cd_args) != 0 {
                    shell.dir_stack.pop();
                    return 1;
                }
            }
            None => {
                eprintln!("pushd: directory stack empty");
                return 1;
            }
        },
    }
    print_dir_stack(shell);
    0
}

/// `popd`: Pop directory stack and cd back.
pub fn builtin_popd(shell: &mut Shell) -> i32 {
    match shell.dir_stack.pop() {
        Some(dir) => {
            let dir_str = dir.display().to_string();
            let cd_args = vec!["cd".to_string(), dir_str];
            let result = builtin_cd(shell, &cd_args);
            if result == 0 {
                print_dir_stack(shell);
            }
            result
        }
        None => {
            eprintln!("popd: directory stack empty");
            1
        }
    }
}

/// `dirs`: Show directory stack.
pub fn builtin_dirs(shell: &Shell) -> i32 {
    let home = dirs::home_dir()
        .map(|h| h.display().to_string())
        .unwrap_or_default();
    let cwd = shell.cwd.display().to_string();
    let cwd = if cwd.starts_with(&home) {
        cwd.replacen(&home, "~", 1)
    } else {
        cwd
    };
    print!("{}", cwd);
    for dir in shell.dir_stack.iter().rev() {
        let d = dir.display().to_string();
        let d = if d.starts_with(&home) {
            d.replacen(&home, "~", 1)
        } else {
            d
        };
        print!("  {}", d);
    }
    println!();
    0
}

fn print_dir_stack(shell: &Shell) {
    let home = dirs::home_dir()
        .map(|h| h.display().to_string())
        .unwrap_or_default();
    let cwd = shell.cwd.display().to_string();
    let cwd = if cwd.starts_with(&home) {
        cwd.replacen(&home, "~", 1)
    } else {
        cwd
    };
    print!("{}", cwd);
    for dir in shell.dir_stack.iter().rev() {
        let d = dir.display().to_string();
        let d = if d.starts_with(&home) {
            d.replacen(&home, "~", 1)
        } else {
            d
        };
        print!("  {}", d);
    }
    println!();
}
