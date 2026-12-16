# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

RShell (`rSHELL` binary) is a bash-like shell written from scratch in Rust: its own parser, executor, builtins (no coreutils dependency), reedline-based line editor, glob engine, `mini` text editor, and a package manager. It targets Windows (primary motivation: replacing PowerShell) and Linux; macOS builds but is untested.

## Commands

```sh
cargo check            # make check — fastest feedback
cargo build            # make build — debug build, target/debug/rSHELL
cargo run --bin rSHELL # make run also installs Rust/MSVC if missing
cargo test             # make test
cargo test parser::    # tests whose path starts with parser::
cargo test rm_         # tests whose name contains rm_
cargo clippy           # make lint
cargo fmt              # make fmt
make linux             # release build for x86_64-unknown-linux-gnu
make exe               # Windows .exe via cargo-xwin (needs clang, llvm, nasm, msvc target; see Building.md)
```

CI (`.github/workflows/ci.yml`) runs on every push to `main` and on every PR. It runs `cargo fmt --check`, then `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` on Linux x64/ARM64, Windows x64/ARM64 and macOS Apple Silicon. Run the same three locally before committing; any formatting difference or clippy warning fails CI.

## Architecture

Input flow: `main.rs` → `Shell::eval` (`src/shell/mod.rs`) → `parser::parse` → `executor::execute`. `ARCHITECTURE.md` has the full flow, the file map and a "to change X, edit Y" table; keep it current when files move.

**One job per file.** Each file starts with a `//!` line stating its job, and everything another file uses has a `///` comment. When a change gives a file a second job, put that in a new file.

- **Modes** (`cli.rs` `parse_args`, `main.rs` `run`, following sh/bash):
  - `rSHELL script.sh args…` runs a script file.
  - `rSHELL -c 'cmd' [name args…]` runs a command string.
  - `-s`, or piped stdin with no script, reads commands from stdin.
  - `-i` forces interactive mode, and `--help` / `--version` work as usual.
  - Only interactive mode shows the banner and loads `~/.myshellrc` and history.

- **Multi-line text** is handled in `src/shell/script.rs`:
  - `is_incomplete` checks for a trailing `|`/`&&`/`||`/`\`, open quotes, and unmatched `do`/`then`/`{` versus `done`/`fi`. While it returns true, the prompt keeps showing `...`.
  - `split_commands` uses the same check to cut script text into complete commands, each with its starting line number.
  - `Shell::run_script` runs that text. It is used by script files, `-c`, stdin, `source`, and loading the rc file. Multi-line function bodies are split the same way.
- **`Shell::eval` does work before the parser runs.** Function definitions (`name() {…}`, `function name`) are detected by `parse_function_start` and stored directly, bypassing the parser.
- **`Shell::persist`**: aliases and functions are written back to `~/.myshellrc` as soon as they're defined, but only when `persist` is true. `main.rs` sets it only for interactive sessions, after the rc file has loaded, so scripts and `-c` never rewrite the user's rc file.
- **Parser** (`src/parser/`): `if`/`for`/`while` are recognized only at the very start of the input and handed to `block.rs` as raw text (before tokenizing). Everything else goes through `tokenizer.rs`, which only finds word boundaries and keeps each word's **raw text, quotes included**, then recursive descent `parse_sequence` → `parse_and_or` → `parse_pipeline` → `parse_simple`. AST is in `ast.rs`.
- **Functions** (`shell/functions.rs` stores them, `executor/function.rs` calls them) are stored as `Vec<String>` of raw lines (`ShellFunction`), and each line is re-`eval`ed on call, with `$1..$9` saved and restored around it.
- **Word expansion** (`src/executor/expand.rs`, `expand_word`; `$((…))` in `expand/arithmetic.rs`, `$(…)` in `expand/command_subst.rs`) runs at execution time, in POSIX order: `~`, then `$var`/`${var}`/`$(…)`/backticks/`$((…))`, then field splitting of unquoted results, then globbing of unquoted patterns (the `glob` crate), then quote removal. Quoting decides what is expanded, so nothing earlier may strip quotes or expand. `expand_word_single` is the no-split, no-glob version, for assignment values and redirect targets.
- **`run_simple`** (`src/executor/simple.rs`): leading `NAME=value` words are assignments. On their own they set the variable; before a command they apply to that command only. Then come expansion, alias, user function, builtin, and finally an external process.
- **Environment is kept in two places**: `shell.env` and the real process env (`std::env::set_var`). Code that sets variables updates both; keep that in step.
- **Command substitution `$(…)`** runs inside RShell on a `clone()` of the `Shell`, with stdout captured by `capture::capture_stdout`. The working directory and process env are restored afterwards, so it behaves as a POSIX subshell.
- **`capture_stdout`** (`executor/capture.rs`) swaps fd 1 (Unix) or the std output handle (Windows) for a pipe, which a thread drains. Builtin pipeline stages use it too. Anything that prints during a unit test lands in libtest's capture, not fd 1, so test output-producing behaviour end to end in `tests/cli.rs`, which runs the real binary.

### Builtins and pipelines

- **`BUILTINS` in `src/executor/builtin/table.rs` is the only list of builtins.** Each entry has its names (aliases included), its help category, a usage line, a one-line summary, and a `run: fn(&mut Shell, &[String]) -> i32`. Dispatch (`run_builtin`), pipelines (`is_builtin`), `which`, "did you mean?" suggestions, tab completion and the `help` pages are all generated from it, so adding a builtin is one entry there. The `help scripting` page is the only hand-written one, in `help.rs`.
- Builtins return exit codes and print their own errors.
- **How builtins get piped input**: `pipeline.rs` writes the previous stage's output to a temp file (`rshell_pipe_<pid>.tmp` in the temp dir) and **appends that path as the last argument**. So a builtin works in a pipeline only if it accepts a trailing file path argument. Builtin stdout is captured by swapping fd 1 with `dup2` on Unix, or `SetStdHandle` on Windows.

### Cross-platform

Platform differences use `#[cfg(unix)]` / `#[cfg(windows)]` throughout (job reaping, stdout capture, PATH separator, ANSI setup, `chmod`). `windows-sys` is a Windows-only dependency. Any change that touches processes, fds or paths needs both branches.

### Package manager

`src/executor/builtin/pkg/` downloads prebuilt binaries listed in `registry/registry.json` and creates shims in `~/.rshell/bin`, which `Shell::new` adds to the front of `PATH`. The registry is fetched from the `main` branch on GitHub (raw.githubusercontent.com), not read from the local file, and cached on disk for 1 hour. So edits to `registry/registry.json` reach users only after they are pushed to `main`. Each package has separate `windows` and `linux` entries (`url` + `bins` with archive `path` and `shim` name).

### User state

`~/.myshellrc` is sourced at startup. Aliases and functions defined during a session are written back to it automatically (`src/shell/rc.rs`, which also loads it). History is kept by `src/shell/history.rs`, which also handles `!!` / `!n` expansion before eval.

## Tests

Unit tests sit next to the code: `foo.rs` declares `#[cfg(test)] mod tests;`, and the tests live in `foo/tests.rs`. Conventions (from `test docs/README.md`):

- Happy-path and failure-case tests sit side by side; failure cases go under a `// ── Failure cases` divider.
- Failure means `Err` for parser/expansion functions and a non-zero exit code for builtins. Tests assert which one.
- Filesystem tests use their own scratch dir under `std::env::temp_dir()`, named after the test, and remove it at the end. They never write inside the repo.
- Unix-only behaviour (e.g. `chmod` parsing) is gated with `#[cfg(unix)]`.

`tests/inputs.rs` holds about 230 table-driven input cases (the expected results come from `/bin/sh`). Known bugs are `#[ignore]` cases that state the correct result: run `cargo test -- --ignored` to list them, and move a case into its group once it passes. `odd_*` tests sweep thousands of generated inputs (`src/test_inputs.rs`) to make sure nothing panics.

`test docs/README.md` lists known untested or questionable behaviour (unterminated quotes accepted, trailing garbage in arithmetic, possible `i64` overflow panic, untested `pkg/`, the executor, `shell/`). `test docs/failure-cases.md` documents the failure-case tests.

## Direction

`VISION.md` holds the agreed goals for 1.0 and the roadmap. In short: "the same shell everywhere" (Windows, macOS and Linux, on x64 and ARM), POSIX sh compliance, builtins always win over system commands, a curated package registry with checksums, and CI on all platforms. Check new work against it.

## Project agents

Subagents in `.claude/agents/`, each covering one area:

- `rshell-builtin-dev`: adds or changes builtins (one entry in `table.rs`, plus help text and tests)
- `rshell-parser-dev`: syntax, parsing, expansion, multiline detection
- `rshell-platform-reviewer`: read-only review for Windows/Linux/macOS parity
- `rshell-test-writer`: tests that follow the conventions above
- `rshell-pkg-maintainer`: `registry/registry.json` and `pkg/`
- `rshell-docs-keeper`: keeps README, `help` text, Building.md, test docs and this file in step with the code
- `rshell-release-engineer`: CI, release builds for all targets, install scripts, versioning, packaging

## Repo quirks

- `.claude/worktrees/refactor-api/` may exist locally as an older copy of the source tree (git ignores it). Exclude it when grepping or editing, or you will hit duplicate matches. Within `.claude/`, only `agents/` and `settings.json` are tracked.
- `Makefile` is listed in `.gitignore` but is tracked, so changes to it are still committed.
- Error messages use mixed prefixes (`rshell:` and the older `myshell:`).
