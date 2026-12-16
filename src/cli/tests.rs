// Tests for command-line parsing in main.rs.
use super::*;

fn parse(args: &[&str]) -> Result<Invocation, String> {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    parse_args(&args)
}

fn run_args(source: Source, args: &[&str], force_interactive: bool) -> Invocation {
    Invocation::Run {
        source,
        args: args.iter().map(|s| s.to_string()).collect(),
        force_interactive,
    }
}

#[test]
fn no_args_is_default_mode() {
    assert_eq!(parse(&[]), Ok(run_args(Source::Default, &[], false)));
}

#[test]
fn script_path_then_positional_args() {
    assert_eq!(
        parse(&["build.sh", "a", "-x"]),
        Ok(run_args(
            Source::File("build.sh".into()),
            &["a", "-x"],
            false
        ))
    );
}

#[test]
fn dash_c_takes_command_then_name_then_args() {
    assert_eq!(
        parse(&["-c", "echo $0 $1", "myname", "one"]),
        Ok(run_args(
            Source::Command {
                command: "echo $0 $1".into(),
                name: Some("myname".into()),
            },
            &["one"],
            false
        ))
    );
}

#[test]
fn combined_flags_and_double_dash() {
    assert_eq!(
        parse(&["-ic", "ls"]),
        Ok(run_args(
            Source::Command {
                command: "ls".into(),
                name: None
            },
            &[],
            true
        ))
    );
    assert_eq!(
        parse(&["--", "-weird-name.sh"]),
        Ok(run_args(Source::File("-weird-name.sh".into()), &[], false))
    );
}

#[test]
fn dash_s_reads_stdin_with_args() {
    assert_eq!(
        parse(&["-s", "a", "b"]),
        Ok(run_args(Source::Stdin, &["a", "b"], false))
    );
}

#[test]
fn help_and_version_flags() {
    assert_eq!(parse(&["--help"]), Ok(Invocation::Help));
    assert_eq!(parse(&["-h"]), Ok(Invocation::Help));
    assert_eq!(parse(&["--version"]), Ok(Invocation::Version));
    assert_eq!(parse(&["-V"]), Ok(Invocation::Version));
}

#[test]
fn login_flag_is_accepted() {
    assert_eq!(parse(&["-l"]), Ok(run_args(Source::Default, &[], false)));
    assert_eq!(
        parse(&["--login"]),
        Ok(run_args(Source::Default, &[], false))
    );
}

// ── Failure cases

#[test]
fn dash_c_without_command_is_an_error() {
    assert!(parse(&["-c"]).is_err());
}

#[test]
fn unknown_options_are_errors() {
    assert!(parse(&["-z"]).is_err());
    assert!(parse(&["--frobnicate"]).is_err());
}
