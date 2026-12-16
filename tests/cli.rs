// End-to-end tests: run the real rSHELL binary with `-c`.
//
// Command substitution and anything that writes to stdout can't be tested
// in-process: libtest captures println!, and swapping fd 1 in a
// multi-threaded test run would grab other tests' output.

use std::process::Command;

/// Run `script` with `rSHELL -c` and a scratch HOME; return (stdout, status).
fn sh(script: &str) -> (String, i32) {
    let home = std::env::temp_dir().join("rshell_cli_test_home");
    std::fs::create_dir_all(&home).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rSHELL"))
        .args(["-c", script])
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .output()
        .expect("run rSHELL");
    (
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn variable_assignment() {
    assert_eq!(sh("x=10; echo $x").0, "10\n");
    assert_eq!(sh("x=10\necho $((x * 2 + 5))").0, "25\n");
}

#[test]
fn prefix_assignment_applies_to_one_command_only() {
    assert_eq!(sh("X=1; X=2 true; echo $X").0, "1\n");
}

#[test]
fn quoting() {
    assert_eq!(sh("echo '$HOME' a\"b\"c").0, "$HOME abc\n");
    assert_eq!(sh("echo \"a   b\"").0, "a   b\n");
}

#[test]
fn command_substitution_with_pipes_and_sequences() {
    assert_eq!(sh("echo $(echo a | sort)").0, "a\n");
    assert_eq!(sh("echo [$(echo hi)]").0, "[hi]\n");
    assert_eq!(
        sh("x=$(echo nested $(echo deep)); echo $x").0,
        "nested deep\n"
    );
    assert_eq!(sh("echo `echo back`").0, "back\n");
}

#[test]
fn command_substitution_sees_functions_and_aliases() {
    assert_eq!(sh("f() { echo fn-out; }\necho got:$(f)").0, "got:fn-out\n");
    assert_eq!(sh("alias hey='echo aliased'\necho $(hey)").0, "aliased\n");
}

#[test]
fn command_substitution_is_a_subshell() {
    let (out, _) = sh("cd /tmp\necho $(cd /; x=1; pwd)\npwd\necho [$x]");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "/");
    assert_ne!(lines[1], "/");
    assert_eq!(lines[2], "[]");
}

#[test]
fn large_command_substitution_output_does_not_hang() {
    // More than any OS pipe buffer (64 KiB on Linux/macOS, 4 KiB on Windows)
    let (out, _) =
        sh("x=$(i=0; while test $i -lt 20000; do echo line$i; i=$((i + 1)); done); echo done");
    assert_eq!(out, "done\n");
}

#[test]
fn for_loop_items_are_expanded_words() {
    assert_eq!(
        sh("for x in 'a b' $(echo c d); do echo [$x]; done").0,
        "[a b]\n[c]\n[d]\n"
    );
}

#[test]
fn redirect_targets_are_expanded() {
    let dir = std::env::temp_dir().join("rshell_cli_redirect test");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("out.txt");
    let _ = std::fs::remove_file(&file);
    let script = format!("d='{}'; echo hi > \"$d/out.txt\"", dir.display());
    sh(&script);
    assert_eq!(std::fs::read_to_string(&file).unwrap().trim(), "hi");
    std::fs::remove_dir_all(&dir).unwrap();
}

// ── Failure cases

#[test]
fn arithmetic_error_is_reported_not_zero() {
    let (out, status) = sh("echo $((1/0))");
    assert_eq!(out, "");
    assert_ne!(status, 0);
}

#[test]
fn unterminated_quote_is_a_syntax_error() {
    let (_, status) = sh("echo 'oops");
    assert_eq!(status, 2);
}

#[test]
fn quoted_at_with_no_arguments_is_no_argument() {
    assert_eq!(
        sh("c() { echo argc=$#; }\ng() { c \"$@\"; }\ng").0,
        "argc=0\n"
    );
    assert_eq!(
        sh("for a in \"$@\"; do echo got; done\necho end").0,
        "end\n"
    );
}

#[test]
fn assignment_status_comes_from_command_substitution() {
    assert_eq!(sh("x=$(false); echo $?").0, "1\n");
    assert_eq!(sh("out=$(false) || echo failed").0, "failed\n");
    assert_eq!(sh("x=$(true); echo $?").0, "0\n");
}

#[test]
fn assignments_happen_left_to_right() {
    assert_eq!(sh("a=1 b=$a; echo \"[$b]\"").0, "[1]\n");
    // a prefix assignment isn't visible to the command's own words
    assert_eq!(sh("X=old; X=new echo $X").0, "old\n");
}

#[test]
fn exit_inside_command_substitution_only_ends_the_subshell() {
    assert_eq!(sh("x=$(echo a; exit 3; echo b); echo [$x] $?").0, "[a] 3\n");
    assert_eq!(sh("echo $(exit); echo still-here").0, "\nstill-here\n");
}

#[test]
fn multi_line_command_substitution() {
    assert_eq!(sh("x=$(echo a\necho b)\necho $x").0, "a b\n");
    assert_eq!(sh("x=`echo a\necho b`\necho $x").0, "a b\n");
}

#[test]
fn brace_for_loop_with_braced_variable() {
    assert_eq!(
        sh("x='1 2'\nfor a in ${x} { echo \"<$a>\" }").0,
        "<1>\n<2>\n"
    );
}

#[test]
fn arithmetic_overflow_is_an_error_not_a_crash() {
    // Like other shells, an expansion error abandons the rest of the line.
    let (out, status) = sh("echo $((9223372036854775807 + 1)); echo same-line\necho next-line");
    assert_eq!(out, "next-line\n");
    assert_ne!(status, 101, "101 means the shell panicked");
}
