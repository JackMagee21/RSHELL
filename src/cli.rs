//! Command-line arguments: turns `rSHELL [options] [script [args…]]` into an [`Invocation`].

/// The `--help` text, also printed after a bad option.
pub const USAGE: &str = "\
Usage: rSHELL [-i] [script [args...]]
       rSHELL [-i] -c command [name [args...]]
       rSHELL [-i] -s [args...]

  script       Run commands from a file, with $1.. set to args
  -c command   Run the command string, with $0 set to name and $1.. to args
  -s           Read commands from stdin, with $1.. set to args
  -i           Interactive: load ~/.myshellrc and history, show the prompt
  -h, --help   Show this help
  -V, --version
               Show the version

With no script or -c, rSHELL is interactive when stdin is a terminal and
otherwise reads commands from stdin.";

/// What the command line asked for.
#[derive(Debug, PartialEq)]
pub enum Invocation {
    Help,
    Version,
    Run {
        source: Source,
        /// Positional parameters $1..
        args: Vec<String>,
        /// -i: force the interactive prompt, rc file and history.
        force_interactive: bool,
    },
}

/// Where the commands to run come from.
#[derive(Debug, PartialEq)]
pub enum Source {
    /// Prompt if stdin is a terminal, otherwise read stdin as a script.
    Default,
    /// -s: read commands from stdin.
    Stdin,
    /// -c: run a command string; `name` becomes $0.
    Command {
        command: String,
        name: Option<String>,
    },
    /// Run a script file.
    File(String),
}

/// Parse arguments the way sh/bash do: options first, then either the
/// command string (-c) or a script path, then positional parameters.
pub fn parse_args(args: &[String]) -> Result<Invocation, String> {
    let mut force_interactive = false;
    let mut command_mode = false;
    let mut stdin_mode = false;
    let mut i = 0;

    while let Some(arg) = args.get(i) {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Invocation::Help),
            "-V" | "--version" => return Ok(Invocation::Version),
            "--" => {
                i += 1;
                break;
            }
            // Login shells need nothing special yet; accept the flag so
            // terminals configured with `rSHELL -l` work.
            "-l" | "--login" => {}
            flag if flag.starts_with('-') && flag.len() > 1 && !flag.starts_with("--") => {
                for c in flag[1..].chars() {
                    match c {
                        'i' => force_interactive = true,
                        'c' => command_mode = true,
                        's' => stdin_mode = true,
                        'l' => {}
                        _ => return Err(format!("-{c}: invalid option")),
                    }
                }
            }
            flag if flag.starts_with("--") => return Err(format!("{flag}: invalid option")),
            _ => break,
        }
        i += 1;
    }

    let mut rest = args[i..].iter().cloned();
    let source = if command_mode {
        let command = rest
            .next()
            .ok_or_else(|| "-c: option requires an argument".to_string())?;
        Source::Command {
            command,
            name: rest.next(),
        }
    } else if stdin_mode {
        Source::Stdin
    } else if let Some(path) = rest.next() {
        Source::File(path)
    } else {
        Source::Default
    };

    Ok(Invocation::Run {
        source,
        args: rest.collect(),
        force_interactive,
    })
}

#[cfg(test)]
mod tests;
