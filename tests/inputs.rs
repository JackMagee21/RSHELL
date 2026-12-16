// Table-driven tests of what users type: each case runs `rSHELL -c SCRIPT`
// in a scratch directory with a few fixture files, and checks stdout and
// the exit status.
//
// Expected results come from /bin/sh wherever RShell agrees with POSIX.
// Deliberate differences carry a comment. Bugs and missing features sit in
// the #[ignore] tests at the end, with the result they should give.

use std::path::Path;
use std::process::Command;

/// (name, script, expected stdout, expected exit status)
type Case<'a> = (&'a str, &'a str, &'a str, i32);

/// Files every case can rely on: a.txt b.txt c.log .hidden "sp ace.txt",
/// lines.txt (one two three two), dir/x.rs and dir/sub/y.rs.
fn make_fixtures(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir.join("dir/sub")).unwrap();
    std::fs::create_dir_all(dir.join("home")).unwrap();
    for f in [
        "a.txt",
        "b.txt",
        "c.log",
        ".hidden",
        "sp ace.txt",
        "dir/x.rs",
        "dir/sub/y.rs",
    ] {
        std::fs::write(dir.join(f), "").unwrap();
    }
    std::fs::write(dir.join("lines.txt"), "one\ntwo\nthree\ntwo\n").unwrap();
}

/// Run every case in its own fresh scratch dir; report all failures at once.
fn run_cases(test: &str, cases: &[Case]) {
    let root = std::env::temp_dir().join(format!("rshell_inputs_{test}"));
    let mut failures = Vec::new();
    for (i, &(name, script, want_out, want_status)) in cases.iter().enumerate() {
        let dir = root.join(i.to_string());
        make_fixtures(&dir);
        let home = dir.join("home");
        let out = Command::new(env!("CARGO_BIN_EXE_rSHELL"))
            .args(["-c", script])
            .current_dir(&dir)
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .output()
            .expect("run rSHELL");
        let got_out = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
        let got_status = out.status.code().unwrap_or(-1);
        if got_out != want_out || got_status != want_status {
            failures.push(format!(
                "{name}\n    script: {script:?}\n    want:   {want_out:?} status {want_status}\n    got:    {got_out:?} status {got_status}\n    stderr: {:?}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        failures.is_empty(),
        "{} of {} cases failed:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

#[test]
fn quoting() {
    run_cases(
        "quoting",
        &[
            ("quote.single_literal", "echo 'a b  c'", "a b  c\n", 0),
            // RShell's echo reads `\n` like bash's POSIX mode (macOS /bin/sh); dash differs.
            (
                "quote.single_keeps_dollar_and_backslash",
                "echo '$HOME \\n \\'",
                "$HOME \n \\\n",
                0,
            ),
            ("quote.double_keeps_spaces", "echo \"a   b\"", "a   b\n", 0),
            (
                "quote.double_expands_vars",
                "x=hi; echo \"[$x]\"",
                "[hi]\n",
                0,
            ),
            ("quote.double_escaped_dollar", "echo \"\\$x\"", "$x\n", 0),
            ("quote.double_escaped_quote", "echo \"a\\\"b\"", "a\"b\n", 0),
            (
                "quote.double_backslash_other_kept",
                "echo \"a\\qb\"",
                "a\\qb\n",
                0,
            ),
            ("quote.adjacent_parts_join", "echo a'b'\"c\"d", "abcd\n", 0),
            (
                "quote.empty_single_is_an_arg",
                "f() { echo $#; }\nf ''",
                "1\n",
                0,
            ),
            (
                "quote.empty_double_is_an_arg",
                "f() { echo $#; }\nf \"\" \"\"",
                "2\n",
                0,
            ),
            ("quote.single_inside_double", "echo \"it's\"", "it's\n", 0),
            (
                "quote.double_inside_single",
                "echo 'say \"hi\"'",
                "say \"hi\"\n",
                0,
            ),
            ("quote.unquoted_backslash_space", "echo a\\ b", "a b\n", 0),
            (
                "quote.unquoted_backslash_dollar",
                "echo \\$HOME",
                "$HOME\n",
                0,
            ),
            // echo prints backslashes as-is, like bash's default echo
            ("quote.backslash_backslash", "echo a\\\\b", "a\\b\n", 0),
            (
                "quote.operators_inside_quotes",
                "echo 'a|b;c&&d>e'",
                "a|b;c&&d>e\n",
                0,
            ),
            (
                "quote.hash_inside_quotes",
                "echo '# not a comment' \"#also\"",
                "# not a comment #also\n",
                0,
            ),
            (
                "quote.unicode",
                "echo \"héllo wörld ✓\"",
                "héllo wörld ✓\n",
                0,
            ),
            ("quote.newline_inside_quotes", "echo 'a\nb'", "a\nb\n", 0),
            ("quote.unterminated_single", "echo 'abc", "", 2),
            ("quote.unterminated_double", "echo \"abc", "", 2),
        ],
    );
}

#[test]
fn variables() {
    run_cases(
        "variables",
        &[
            ("var.unset_is_empty", "echo \"[$nope]\"", "[]\n", 0),
            (
                "var.unset_unquoted_disappears",
                "f() { echo $#; }\nf $nope",
                "0\n",
                0,
            ),
            ("var.braced", "x=ab; echo ${x}c", "abc\n", 0),
            (
                "var.name_stops_at_nonword",
                "x=ab; echo $x-y $x.y",
                "ab-y ab.y\n",
                0,
            ),
            (
                "var.underscore_digits",
                "my_var2=v; echo $my_var2",
                "v\n",
                0,
            ),
            ("var.dollar_alone", "echo $ a$", "$ a$\n", 0),
            (
                "var.status_true_false",
                "true; echo $?; false; echo $?",
                "0\n1\n",
                0,
            ),
            ("var.status_after_and_or", "false || echo $?", "1\n", 0),
            (
                "var.pid_is_number",
                "x=$$; test \"$x\" -gt 0 && echo ok",
                "ok\n",
                0,
            ),
            (
                "var.field_splitting",
                "f() { echo $#; }\nx='a   b  c'; f $x",
                "3\n",
                0,
            ),
            (
                "var.no_split_in_quotes",
                "f() { echo $#; }\nx='a   b  c'; f \"$x\"",
                "1\n",
                0,
            ),
            (
                "var.glob_chars_in_value_quoted",
                "x='*'; echo \"$x\"",
                "*\n",
                0,
            ),
            (
                "var.leading_trailing_space_trimmed_unquoted",
                "x='  a  '; echo [$x]",
                "[ a ]\n",
                0,
            ),
            (
                "var.positional_in_function",
                "f() { echo \"$1|$2|$#\"; }\nf a 'b c'",
                "a|b c|2\n",
                0,
            ),
            (
                "var.dollar_at_forwarding",
                "inner() { echo $#; }\nouter() { inner \"$@\"; }\nouter a 'b c' d",
                "3\n",
                0,
            ),
            (
                "var.dollar_star_joined",
                "f() { echo \"$*\"; }\nf a b c",
                "a b c\n",
                0,
            ),
            (
                "var.dollar_at_empty",
                "inner() { echo $#; }\nouter() { inner \"$@\"; }\nouter",
                "0\n",
                0,
            ),
            (
                "var.export_visible",
                "export FOO=bar; echo $FOO",
                "bar\n",
                0,
            ),
            (
                "var.unset_removes",
                "x=1; unset x; echo \"[$x]\"",
                "[]\n",
                0,
            ),
            (
                "var.concat",
                "x=a; y=b; echo $x$y \"$x\"'$y'",
                "ab a$y\n",
                0,
            ),
            (
                "var.braced_then_text",
                "x=a; echo ${x}_tail $x_tail",
                "a_tail\n",
                0,
            ),
            (
                "var.positional_ten",
                "f() { echo $10; }\nf 1 2 3 4 5 6 7 8 9 ten",
                "10\n",
                0,
            ),
        ],
    );
}

#[test]
fn assignments() {
    run_cases(
        "assignments",
        &[
            ("assign.simple", "x=10; echo $x", "10\n", 0),
            ("assign.empty_value", "x=; echo \"[$x]\"", "[]\n", 0),
            ("assign.value_with_equals", "x=a=b; echo $x", "a=b\n", 0),
            (
                "assign.quoted_value_with_spaces",
                "x=\"a b\"; echo \"$x\"",
                "a b\n",
                0,
            ),
            ("assign.from_var", "a=1; b=$a; echo $b", "1\n", 0),
            ("assign.left_to_right", "a=1 b=$a; echo $b", "1\n", 0),
            (
                "assign.multiple_on_one_line",
                "a=1 b=2 c=3; echo $a$b$c",
                "123\n",
                0,
            ),
            ("assign.no_glob_in_value", "x=*; echo \"$x\"", "*\n", 0),
            (
                "assign.no_split_in_value",
                "y='a  b'; x=$y; echo \"$x\"",
                "a  b\n",
                0,
            ),
            (
                "assign.prefix_not_visible_to_own_args",
                "X=old; X=new echo $X",
                "old\n",
                0,
            ),
            (
                "assign.prefix_restored_after",
                "X=1; X=2 true; echo $X",
                "1\n",
                0,
            ),
            ("assign.invalid_name_is_command", "1x=5", "", 127),
            ("assign.status_zero", "x=1; echo $?", "0\n", 0),
            ("assign.status_from_subst", "x=$(false); echo $?", "1\n", 0),
        ],
    );
}

#[test]
fn command_substitution() {
    run_cases(
        "command_substitution",
        &[
            ("subst.simple", "echo $(echo hi)", "hi\n", 0),
            ("subst.backticks", "echo `echo hi`", "hi\n", 0),
            (
                "subst.nested",
                "echo $(echo a $(echo b $(echo c)))",
                "a b c\n",
                0,
            ),
            (
                "subst.trailing_newlines_stripped",
                "x=$(echo a; echo; echo); echo \"[$x]\"",
                "[a]\n",
                0,
            ),
            (
                "subst.inner_newlines_kept_quoted",
                "x=$(echo a; echo b); echo \"$x\"",
                "a\nb\n",
                0,
            ),
            (
                "subst.inner_newlines_split_unquoted",
                "echo $(echo a; echo b)",
                "a b\n",
                0,
            ),
            ("subst.pipe_inside", "echo $(echo b a | sort)", "b a\n", 0),
            ("subst.quotes_inside", "echo $(echo 'a  b')", "a b\n", 0),
            (
                "subst.quoted_quotes_inside",
                "echo \"$(echo \"inner quoted\")\"",
                "inner quoted\n",
                0,
            ),
            ("subst.paren_inside_quotes", "echo $(echo ')')", ")\n", 0),
            (
                "subst.in_middle_of_word",
                "echo pre$(echo mid)post",
                "premidpost\n",
                0,
            ),
            (
                "subst.empty_output",
                "f() { echo $#; }\nf $(true)",
                "0\n",
                0,
            ),
            (
                "subst.empty_output_quoted",
                "f() { echo $#; }\nf \"$(true)\"",
                "1\n",
                0,
            ),
            ("subst.sees_variables", "x=5; echo $(echo $x)", "5\n", 0),
            (
                "subst.variable_changes_stay_inside",
                "x=1; y=$(x=2; echo $x); echo $x $y",
                "1 2\n",
                0,
            ),
            (
                "subst.exit_only_ends_subshell",
                "x=$(echo a; exit 3; echo b); echo $x $?",
                "a 3\n",
                0,
            ),
            (
                "subst.multiline",
                "x=$(echo a\necho b); echo $x",
                "a b\n",
                0,
            ),
            ("subst.unterminated", "echo $(echo hi", "", 2),
        ],
    );
}

#[test]
fn arithmetic() {
    run_cases(
        "arithmetic",
        &[
            ("arith.basic", "echo $((1 + 2))", "3\n", 0),
            (
                "arith.precedence",
                "echo $((2 + 3 * 4)) $(((2 + 3) * 4))",
                "14 20\n",
                0,
            ),
            (
                "arith.left_assoc",
                "echo $((10 - 2 - 3)) $((100 / 10 / 2))",
                "5 5\n",
                0,
            ),
            (
                "arith.division_truncates",
                "echo $((7 / 2)) $((-7 / 2))",
                "3 -3\n",
                0,
            ),
            ("arith.modulo", "echo $((7 % 3)) $((-7 % 3))", "1 -1\n", 0),
            (
                "arith.vars_bare_and_dollar",
                "x=4; echo $((x * 2)) $(($x * 2))",
                "8 8\n",
                0,
            ),
            ("arith.unset_var_is_zero", "echo $((nope + 1))", "1\n", 0),
            ("arith.no_spaces", "echo $((1+2*3))", "7\n", 0),
            (
                "arith.lots_of_spaces",
                "echo $((   1   +   2   ))",
                "3\n",
                0,
            ),
            (
                "arith.nested_parens",
                "echo $((((1 + 2)) * ((3))))",
                "9\n",
                0,
            ),
            ("arith.in_word", "echo a$((1+1))b", "a2b\n", 0),
            (
                "arith.big",
                "echo $((9223372036854775807))",
                "9223372036854775807\n",
                0,
            ),
            // an arithmetic error abandons the line
            ("arith.div_by_zero", "echo $((1 / 0))", "", 1),
            ("arith.mod_by_zero", "echo $((1 % 0))", "", 1),
            ("arith.garbage", "echo $((1 2))", "", 1),
            // overflow is an error instead of wrapping
            ("arith.overflow", "echo $((9223372036854775807 + 1))", "", 1),
            ("arith.two_in_a_row", "echo $((1+1))$((2))", "22\n", 0),
            ("arith.negative_result", "echo $((3 - 5))", "-2\n", 0),
        ],
    );
}

#[test]
fn globbing() {
    run_cases(
        "globbing",
        &[
            (
                "glob.star",
                "echo *.txt",
                "a.txt b.txt lines.txt sp ace.txt\n",
                0,
            ),
            ("glob.question", "echo ?.txt", "a.txt b.txt\n", 0),
            ("glob.bracket", "echo [ab].txt", "a.txt b.txt\n", 0),
            ("glob.no_match_literal", "echo *.nomatch", "*.nomatch\n", 0),
            (
                "glob.quoted_literal",
                "echo \"*.txt\" '*.txt'",
                "*.txt *.txt\n",
                0,
            ),
            ("glob.escaped_literal", "echo \\*.txt", "*.txt\n", 0),
            ("glob.star_skips_hidden", "echo *idden", "*idden\n", 0),
            ("glob.in_dir", "echo dir/*.rs", "dir/x.rs\n", 0),
            ("glob.dir_pattern", "echo d*/*.rs", "dir/x.rs\n", 0),
            (
                "glob.from_variable",
                "p='*.txt'; echo $p",
                "a.txt b.txt lines.txt sp ace.txt\n",
                0,
            ),
            (
                "glob.from_variable_quoted",
                "p='*.txt'; echo \"$p\"",
                "*.txt\n",
                0,
            ),
            (
                "glob.space_in_name",
                "for f in sp*; do echo \"[$f]\"; done",
                "[sp ace.txt]\n",
                0,
            ),
            ("glob.negated_bracket", "echo [!a].txt", "b.txt\n", 0),
            (
                "glob.all_sorted",
                "echo *",
                "a.txt b.txt c.log dir home lines.txt sp ace.txt\n",
                0,
            ),
            ("glob.dir_contents", "echo dir/*", "dir/sub dir/x.rs\n", 0),
            // brace expansion is a bash extension, not POSIX
            ("glob.brace_not_posix", "echo {a,b}.txt", "{a,b}.txt\n", 0),
        ],
    );
}

#[test]
fn lists() {
    run_cases(
        "lists",
        &[
            ("list.semicolon", "echo a; echo b", "a\nb\n", 0),
            ("list.and_success", "true && echo yes", "yes\n", 0),
            ("list.and_failure", "false && echo yes; echo $?", "1\n", 0),
            ("list.or_failure", "false || echo no", "no\n", 0),
            ("list.or_success", "true || echo no; echo done", "done\n", 0),
            ("list.chain", "false && echo a || echo b", "b\n", 0),
            ("list.chain2", "true && echo a || echo b", "a\n", 0),
            ("list.trailing_semicolon", "echo a;", "a\n", 0),
        ],
    );
}

#[test]
fn pipelines() {
    run_cases(
        "pipelines",
        &[
            ("pipe.simple", "echo hello | cat", "hello\n", 0),
            ("pipe.status_last", "false | true; echo $?", "0\n", 0),
            ("pipe.status_last_fail", "true | false; echo $?", "1\n", 0),
            (
                "pipe.three",
                "cat lines.txt | sort | uniq",
                "one\nthree\ntwo\n",
                0,
            ),
            ("pipe.subst_in_stage", "x=hi; echo $x | cat", "hi\n", 0),
            ("pipe.trailing_pipe", "echo a |", "", 2),
        ],
    );
}

#[test]
fn redirects() {
    run_cases(
        "redirects",
        &[
            (
                "redir.out_and_cat",
                "echo hi > out1.txt; cat out1.txt",
                "hi\n",
                0,
            ),
            (
                "redir.append",
                "echo a > out2.txt; echo b >> out2.txt; cat out2.txt",
                "a\nb\n",
                0,
            ),
            (
                "redir.quoted_target",
                "echo hi > \"out 3.txt\"; cat \"out 3.txt\"",
                "hi\n",
                0,
            ),
            (
                "redir.var_target",
                "f=out4.txt; echo hi > $f; cat out4.txt",
                "hi\n",
                0,
            ),
            ("redir.no_spaces", "echo hi>o5.txt; cat o5.txt", "hi\n", 0),
            (
                "redir.before_command",
                ">o6.txt echo hi; cat o6.txt",
                "hi\n",
                0,
            ),
            (
                "redir.append_creates",
                "echo a >> o7.txt; cat o7.txt",
                "a\n",
                0,
            ),
            (
                "redir.overwrite",
                "echo a > o8.txt; echo b > o8.txt; cat o8.txt",
                "b\n",
                0,
            ),
        ],
    );
}

#[test]
fn control_flow() {
    run_cases(
        "control_flow",
        &[
            ("ctl.if_true", "if true; then echo yes; fi", "yes\n", 0),
            (
                "ctl.if_false_else",
                "if false; then echo yes; else echo no; fi",
                "no\n",
                0,
            ),
            (
                "ctl.if_test_string",
                "x=a\nif test \"$x\" = a; then echo match; fi",
                "match\n",
                0,
            ),
            (
                "ctl.if_bracket",
                "if [ 1 -lt 2 ]; then echo lt; fi",
                "lt\n",
                0,
            ),
            (
                "ctl.if_status",
                "if false; then echo x; fi\necho $?",
                "0\n",
                0,
            ),
            (
                "ctl.for_words",
                "for x in a b c; do echo $x; done",
                "a\nb\nc\n",
                0,
            ),
            (
                "ctl.for_quoted_item",
                "for x in 'a b' c; do echo \"[$x]\"; done",
                "[a b]\n[c]\n",
                0,
            ),
            (
                "ctl.for_subst",
                "for x in $(echo 1 2 3); do echo $x; done",
                "1\n2\n3\n",
                0,
            ),
            (
                "ctl.for_glob",
                "for f in *.txt; do echo $f; done",
                "a.txt\nb.txt\nlines.txt\nsp ace.txt\n",
                0,
            ),
            (
                "ctl.for_then_command_same_line",
                "for x in a; do echo $x; done; echo after",
                "a\nafter\n",
                0,
            ),
            (
                "ctl.while_counter",
                "i=0\nwhile test $i -lt 3; do echo $i; i=$((i + 1)); done",
                "0\n1\n2\n",
                0,
            ),
            (
                "ctl.while_false",
                "while false; do echo never; done\necho end",
                "end\n",
                0,
            ),
            ("ctl.unterminated_if", "if true; then echo yes", "", 2),
        ],
    );
}

#[test]
fn functions() {
    run_cases("functions", &[
    ("func.define_and_call", "greet() { echo \"hello $1\"; }\ngreet world", "hello world\n", 0),
    ("func.multiline", "greet() {\n  echo \"hello $1\"\n  echo bye\n}\ngreet you", "hello you\nbye\n", 0),
    ("func.status", "f() { false; }\nf; echo $?", "1\n", 0),
    ("func.args_restored", "f() { echo $1; }\nset_args() { f inner; echo $1; }\nset_args outer", "inner\nouter\n", 0),
    ("func.recursion", "count() {\n  if test $1 -gt 0; then\n    echo $1\n    count $(($1 - 1))\n  fi\n}\ncount 3", "3\n2\n1\n", 0),
    ("func.function_keyword", "function hi { echo hi; }\nhi", "hi\n", 0),
    ("func.redefine", "f() { echo 1; }\nf() { echo 2; }\nf", "2\n", 0),
    ("func.with_if_body", "f() {\n  if test \"$1\" = y; then\n    echo yes\n  else\n    echo no\n  fi\n}\nf y; f n", "yes\nno\n", 0),
    ]);
}

#[test]
fn whitespace_and_comments() {
    run_cases("whitespace_and_comments", &[
    ("ws.empty", "", "", 0),
    ("ws.only_spaces", "   ", "", 0),
    ("ws.tabs", "echo\ta\t\tb", "a b\n", 0),
    ("ws.leading_trailing", "   echo   a   ", "a\n", 0),
    ("ws.comment_only", "# just a comment", "", 0),
    ("ws.trailing_comment", "echo a # comment", "a\n", 0),
    ("ws.comment_with_quote", "echo a # don't", "a\n", 0),
    ("ws.hash_mid_word", "echo a#b", "a#b\n", 0),
    ("ws.blank_lines_between", "echo a\n\n\necho b", "a\nb\n", 0),
    ("ws.line_continuation", "echo a \\\nb", "a b\n", 0),
    ("ws.crlf", "echo a\r\necho b", "a\nb\n", 0),
    ("ws.many_args", "echo 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30", "1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30\n", 0),
    ]);
}

#[test]
fn builtins() {
    run_cases("builtins", &[
    // echo -n suppresses the newline (bash's POSIX mode prints -n)
    ("builtin.echo_n", "echo -n a; echo b", "ab\n", 0),
    ("builtin.echo_no_args", "echo", "\n", 0),
    ("builtin.cd_missing", "cd /no/such/dir; echo $?", "1\n", 0),
    ("builtin.true_false", "true; echo $?; false; echo $?", "0\n1\n", 0),
    ("builtin.test_strings", "test a = a; echo $?; test a = b; echo $?; test -z \"\"; echo $?; test -n \"\"; echo $?", "0\n1\n0\n1\n", 0),
    ("builtin.test_numbers", "test 2 -gt 1; echo $?; test 2 -le 1; echo $?; [ 3 -eq 3 ]; echo $?", "0\n1\n0\n", 0),
    ("builtin.test_files", "test -f a.txt; echo $?; test -d dir; echo $?; test -e nope; echo $?", "0\n0\n1\n", 0),
    ("builtin.test_not", "test ! -f nope; echo $?", "0\n", 0),
    ("builtin.exit_code", "exit 7", "", 7),
    ("builtin.exit_masks", "exit 256", "", 0),
    // matches dash
    ("builtin.exit_nonnumeric", "exit abc", "", 2),
    ("builtin.exit_stops_script", "echo a; exit 0; echo b", "a\n", 0),
    ("builtin.unknown_command", "nosuchcommand_xyz; echo $?", "127\n", 0),
    ("builtin.alias", "alias hey='echo aliased'\nhey there", "aliased there\n", 0),
    ("builtin.source", "echo 'echo sourced $x' > src.sh; x=1; . ./src.sh", "sourced 1\n", 0),
    ]);
}

#[test]
fn arguments() {
    run_cases(
        "arguments",
        &[
            (
                "args.special_chars",
                "echo % ^ @ , . : + = ~x a=b",
                "% ^ @ , . : + = ~x a=b\n",
                0,
            ),
            ("args.dash_args", "echo -- -x", "-- -x\n", 0),
            ("args.equals_after_command", "echo a=b", "a=b\n", 0),
            ("args.emoji", "echo 🦀 '🦀 🦀'", "🦀 🦀 🦀\n", 0),
            (
                "args.many_spaces_between",
                "echo a                                   b",
                "a b\n",
                0,
            ),
        ],
    );
}

#[test]
fn tilde() {
    run_cases(
        "tilde",
        &[
            ("tilde.quoted_literal", "echo \"~\" '~'", "~ ~\n", 0),
            ("tilde.mid_word_literal", "echo a~b", "a~b\n", 0),
        ],
    );
}

#[test]
fn very_long_word() {
    // The whole -c script must stay under Windows' 32767-character command line.
    let word = "x".repeat(8_000);
    let script = format!("echo {word} \"{word}\"");
    let out = format!("{word} {word}\n");
    run_cases(
        "very_long_word",
        &[("args.very_long_word", &script, &out, 0)],
    );
}

/// Absolute paths, `~` (Windows ignores $HOME) and an external `printf`.
#[cfg(unix)]
#[test]
fn unix_only() {
    run_cases(
        "unix_only",
        &[
            (
                "subst.cd_stays_inside",
                "cd /; x=$(cd /tmp; pwd); pwd",
                "/\n",
                0,
            ),
            ("builtin.cd_pwd", "cd /tmp && cd / && pwd", "/\n", 0),
            (
                "builtin.cd_dash",
                "cd /; cd /tmp; cd - > /dev/null; pwd",
                "/\n",
                0,
            ),
            (
                "tilde.alone",
                "test ~ = \"$HOME\" && echo same",
                "same\n",
                0,
            ),
            (
                "tilde.slash",
                "test ~/x = \"$HOME/x\" && echo same",
                "same\n",
                0,
            ),
            ("posix.printf_external", "printf '%s-%s\\n' a b", "a-b\n", 0),
        ],
    );
}

// ── Known bugs: run with `cargo test --test inputs -- --ignored`.
// Each case states the correct (POSIX) result. When a fix makes one pass,
// move it into its group above.

#[test]
#[ignore = "known bugs"]
fn known_bugs() {
    run_cases(
        "known_bugs",
        &[
            // builtins ignore `<`: cat prints lines.txt instead of failing on nope.txt
            (
                "redir.missing_input",
                "cat lines.txt < nope.txt; echo $?",
                "1\n",
                0,
            ),
            // builtins ignore `2>`: the error goes to the terminal, err.txt is never made
            (
                "redir.stderr_to_file",
                "ls nope 2> err.txt; test -s err.txt && echo written",
                "written\n",
                0,
            ),
            // a trailing `|`, `&&` or `\` is checked before comments and quotes are removed
            ("script.comment_ending_in_pipe", "echo a # x |", "a\n", 0),
            ("script.comment_ending_in_and", "echo a # x &&", "a\n", 0),
            ("script.escaped_pipe", "echo \\|", "|\n", 0),
            // `- -4` (unary minus applied twice) is rejected
            (
                "arith.unary",
                "echo $((-5 + 10)) $((+3)) $((- -4))",
                "5 3 4\n",
                0,
            ),
            // a pattern starting with `.` doesn't match dotfiles
            ("glob.hidden_skipped", "echo .h*", ".hidden\n", 0),
            // syntax errors exit 1 instead of 2
            ("list.many_semicolons", "echo a; ; echo b", "", 2),
            ("list.leading_semicolon", "; echo a", "", 2),
            ("list.lone_and", "&& echo a", "", 2),
            // builtins in a pipeline print the temp file's path
            (
                "pipe.into_builtin_wc",
                "cat lines.txt | wc -l",
                "       4\n",
                0,
            ),
            ("pipe.leading_pipe", "| echo a", "", 2),
            // builtins ignore `< file`
            ("redir.in", "cat < lines.txt", "one\ntwo\nthree\ntwo\n", 0),
            ("redir.no_target", "echo hi >", "", 2),
            // builtins ignore `> file`
            (
                "redir.builtin_pwd",
                "cat lines.txt > copy.txt; cat copy.txt",
                "one\ntwo\nthree\ntwo\n",
                0,
            ),
            // `elif` is not supported
            (
                "ctl.if_elif",
                "if false; then echo 1; elif true; then echo 2; else echo 3; fi",
                "2\n",
                0,
            ),
            // `if`/`for` with `then`/`do` on the next line
            (
                "ctl.if_multiline",
                "if true\nthen\n  echo yes\nfi",
                "yes\n",
                0,
            ),
            // `for x in; do` errors
            (
                "ctl.for_empty_list",
                "for x in; do echo $x; done; echo end",
                "end\n",
                0,
            ),
            (
                "ctl.for_multiline",
                "for x in 1 2\ndo\n  echo $x\ndone",
                "1\n2\n",
                0,
            ),
            // blocks nested in a one-line block
            (
                "ctl.nested_for",
                "for a in 1 2; do for b in x y; do echo $a$b; done; done",
                "1x\n1y\n2x\n2y\n",
                0,
            ),
            (
                "ctl.if_inside_for",
                "for x in 1 2 3; do if test $x = 2; then echo two; fi; done",
                "two\n",
                0,
            ),
            // `if`/`for`/`while` only work at the start of a line
            (
                "ctl.if_after_semicolon",
                "x=a; if test \"$x\" = a; then echo match; fi",
                "match\n",
                0,
            ),
            // commands after `done`/`fi` on the same line are dropped
            (
                "ctl.command_after_done",
                "while false; do echo never; done; echo end",
                "end\n",
                0,
            ),
            // function definitions only work at the start of a line
            (
                "func.defined_mid_line",
                "x=1; f() { echo in-f; }; f",
                "in-f\n",
                0,
            ),
            // one-line function bodies are split at every `;`
            (
                "func.one_line_body_with_if",
                "f() { if test $1 = y; then echo yes; fi; }\nf y",
                "yes\n",
                0,
            ),
            (
                "func.one_line_body_with_quoted_semicolon",
                "f() { echo 'a;b'; }\nf",
                "a;b\n",
                0,
            ),
            // `echo hi 2>&1` prints nothing
            ("redir.stderr_dup", "echo hi 2>&1", "hi\n", 0),
        ],
    );
}

/// POSIX features RShell doesn't have yet (milestone 2).
#[test]
#[ignore = "not implemented yet"]
fn not_yet_supported() {
    run_cases(
        "not_yet_supported",
        &[
            ("posix.default_value", "echo ${x:-default}", "default\n", 0),
            (
                "posix.assign_default",
                "echo ${x:=set}; echo $x",
                "set\nset\n",
                0,
            ),
            ("posix.length", "x=hello; echo ${#x}", "5\n", 0),
            ("posix.strip_suffix", "f=a.txt; echo ${f%.txt}", "a\n", 0),
            (
                "posix.case",
                "x=b\ncase $x in a) echo A;; b) echo B;; esac",
                "B\n",
                0,
            ),
            (
                "posix.until",
                "i=0\nuntil test $i -ge 2; do echo $i; i=$((i+1)); done",
                "0\n1\n",
                0,
            ),
            (
                "posix.heredoc",
                "cat <<EOF\nline $((1+1))\nEOF",
                "line 2\n",
                0,
            ),
            (
                "posix.subshell_parens",
                "(echo in-subshell)",
                "in-subshell\n",
                0,
            ),
            ("posix.brace_group", "{ echo a; echo b; }", "a\nb\n", 0),
            ("posix.not_operator", "! false; echo $?", "0\n", 0),
            ("posix.colon_builtin", ": ignored args; echo $?", "0\n", 0),
            ("posix.shift", "f() { shift; echo $1; }\nf a b", "b\n", 0),
            (
                "posix.read",
                "echo hello | { read v; echo got-$v; }",
                "got-hello\n",
                0,
            ),
            (
                "arith.compare_ops",
                "echo $((1 < 2)) $((2 == 2))",
                "1 1\n",
                0,
            ),
        ],
    );
}
