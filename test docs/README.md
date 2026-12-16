# RSHELL Tests

This folder documents the test suite. The tests themselves live next to the code they cover, under `src/`.

- [failure-cases.md](failure-cases.md): what each failure-case test checks, and the two bugs they found.

## Running the tests

```sh
make test            # runs cargo test
cargo test           # same thing, directly
cargo test parser::  # only tests whose path starts with parser::
cargo test rm_       # only tests whose name contains rm_
cargo test --test inputs                # only the user-input tables
cargo test -- --ignored                 # only the known-bug and not-yet-supported cases
```

CI (`.github/workflows/ci.yml`) runs the tests, clippy and a formatting check on Linux, Windows and macOS (x64 and ARM) for every push to `main` and every pull request.

## Where the tests live

Unit tests use Rust's built-in test framework. Most modules keep their tests in a `tests.rs` file next to the source, pulled in with `#[cfg(test)] mod tests;`.

| Area | Source | Tests |
|------|--------|-------|
| Parser | `src/parser/mod.rs` | `src/parser/tests.rs` |
| Tokenizer | `src/parser/tokenizer.rs` | `src/parser/tokenizer/tests.rs` |
| Block parsing (`if`/`for`/`while`) | `src/parser/block.rs` | `src/parser/block/tests.rs` |
| Word expansion | `src/executor/expand.rs` | `src/executor/expand/tests.rs` |
| Arithmetic `$((…))` | `src/executor/expand/arithmetic.rs` | `src/executor/expand/arithmetic/tests.rs` |
| `test` / `[` builtin | `src/executor/builtin/test.rs` | `src/executor/builtin/test/tests.rs` |
| Filesystem builtins | `src/executor/builtin/fs.rs` | `src/executor/builtin/fs/tests.rs` |
| Other builtins | `src/executor/builtin/*` | `*/tests.rs` next to each one |
| End to end (real binary, `-c`) | everything | `tests/cli.rs` |
| What users type: ~230 inputs | everything | `tests/inputs.rs` |
| Never-panics sweeps | tokenizer, parser, line splitter, expansion, arithmetic | `odd_*` tests, using `src/test_inputs.rs` |

### User-input tests

- **`tests/inputs.rs`** holds tables of `(name, script, expected stdout, expected status)`, one test per area: quoting, variables, assignments, `$(…)`, arithmetic, globs, lists, pipelines, redirects, control flow, functions, whitespace, builtins, arguments, `~`. Each case runs in a fresh scratch folder holding the same fixture files. The expected results come from `/bin/sh` wherever RShell agrees with POSIX; deliberate differences have a comment.
- **Known bugs** are `#[ignore]` tests that state the correct result: `known_bugs` and `not_yet_supported` in `tests/inputs.rs`, plus two in `src/shell/script/tests.rs`. `cargo test -- --ignored` lists what's still broken. When a fix makes a case pass, move it into its group.
- **Never-panics sweeps** (`odd_*`) feed every combination of up to 3 tricky tokens (quotes, `$(`, `;`, keywords, `é`…) plus 20,000 random longer strings to each parsing stage. A crash names the input that caused it.
- **Prompt completeness** (`prompt_input_*` in `src/shell/script/tests.rs`) lists what makes the interactive prompt wait for more input (`...`) and what runs right away.

To add a case, add a line to the right table in `tests/inputs.rs`. To get the expected result, run the script with `/bin/sh -c` in a folder holding the same fixture files.

## Conventions

- **Happy path and failure cases sit side by side.** Failure-case tests have a `// ── Failure cases` divider so they are easy to find.
- **Failure means one of two things.** Either the function returns `Err` (for parsers and expansion), or it returns a non-zero exit code (for builtins). Tests assert which one.
- **Filesystem tests use the system temp dir.** Each test gets its own scratch directory under `std::env::temp_dir()`, named after the test, and removes it at the end. Tests never write inside the repo.
- **Platform gates.** `parse_chmod_mode` only exists on Unix, so the `chmod` tests are gated with `#[cfg(unix)]`. Everything else runs on Windows, Linux, and macOS.

## Known gaps

These are behaviours that are not tested yet, or that look wrong but are not asserted:

- **Output-producing behaviour** (command substitution, anything printed) is tested end to end in `tests/cli.rs`, which runs the real binary with `-c`. libtest captures `println!` inside unit tests, so those can't see it.
- **Untested modules.** `src/executor/builtin/pkg/`, the executor (`src/executor/*.rs`), and `src/shell/` have many error branches with no failure-case tests.
