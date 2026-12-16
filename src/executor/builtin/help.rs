//! Finding out about commands: help (pages generated from the builtin table) and which.

/// `which CMD`: Show path to a command.
pub fn builtin_which(args: &[String]) -> i32 {
    if args.len() < 2 {
        eprintln!("usage: which <command> [command2 ...]");
        return 1;
    }

    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let mut code = 0;

    for name in &args[1..] {
        if super::is_builtin(name) {
            println!("{}: shell builtin", name);
            continue;
        }

        let mut found = false;
        'outer: for dir in std::env::split_paths(&path_var) {
            let base = dir.join(name);
            let candidates = if cfg!(windows) {
                vec![base.clone(), dir.join(format!("{}.exe", name))]
            } else {
                vec![base]
            };
            for candidate in candidates {
                if candidate.exists() {
                    println!("{}", candidate.display().to_string().replace('\\', "/"));
                    found = true;
                    break 'outer;
                }
            }
        }

        if !found {
            eprintln!("{}: not found", name);
            code = 1;
        }
    }
    code
}

/// `help [topic]`: Show this help.
pub fn builtin_help_topic(args: &[String]) -> i32 {
    let topic = args.get(1).map(|s| s.as_str()).unwrap_or("overview");
    help_topic(topic)
}

fn help_topic(topic: &str) -> i32 {
    use super::table::Category;

    match topic {
        "overview" | "help" => print_help_overview(),
        "scripting" | "script" => print_help_scripting(),
        "all" => {
            for category in Category::ALL {
                print_help_category(category);
            }
            print_help_scripting();
        }
        _ => match Category::ALL
            .into_iter()
            .find(|c| c.topics().contains(&topic))
        {
            Some(category) => print_help_category(category),
            None => {
                eprintln!(
                    "help: unknown topic '{}' — type 'help' for a list of topics",
                    topic
                );
                return 1;
            }
        },
    }
    0
}

fn print_help_overview() {
    use super::table::{in_category, Category};

    println!(
        r#"
╔══════════════════════════════════════════════╗
║          rshell  —  Built-in Commands        ║
╚══════════════════════════════════════════════╝

  Type 'help <topic>' for details on a topic.

  Topics:"#
    );
    for category in Category::ALL {
        let examples: Vec<&str> = in_category(category).map(|b| b.names[0]).take(3).collect();
        let more = if in_category(category).count() > 3 {
            " ..."
        } else {
            ""
        };
        println!(
            "    help {:<12} {:<12}({}{})",
            category.topics()[0],
            category.title(),
            examples.join(", "),
            more
        );
    }
    println!("    help scripting    Scripting   (if, for, $VAR, globs ...)");
    println!("    help all          Show everything at once");
    println!();
}

fn print_help_category(category: super::table::Category) {
    println!();
    println!("  {}:", category.title());
    for builtin in super::table::in_category(category) {
        println!("    {:<26} {}", builtin.usage, builtin.summary);
    }
    let notes = category.notes();
    if !notes.is_empty() {
        println!();
        print!("{}", notes);
    }
    println!();
}

fn print_help_scripting() {
    println!(
        r#"
  Scripting:
    Control flow:
      if CMD; then ... fi
      if CMD; then ... else ... fi
      for VAR in ITEMS; do ... done
      while CMD; do ... done
      function name() {{ ... }}

    Expansion:
      $VAR / ${{VAR}}      variable
      $((2 + 2))         arithmetic
      $(command)         command substitution
      $#                 number of arguments
      $@  $*             all arguments
      $?                 last exit code
      $$                 current process id

    Globs:
      *                  match any characters
      ?                  match one character
      [abc]              match character class
      [a-z]              match character range

  Operators:
    |   pipe      &&  and    ||  or    ;  sequence   &  background
    >   stdout    >>  append  <  stdin  2>  stderr
"#
    );
}
