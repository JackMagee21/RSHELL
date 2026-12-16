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

Input flow: `main.rs` REPL → `Shell::eval` (`src/shell/mod.rs`) → `parser::parse` → `executor::execute`.

- **Multiline input** is decided in `main.rs::is_incomplete` (trailing `|`/`&&`/`||`/`\`, open quotes, `do`/`then`/`{` vs `done`/`fi` counts). The REPL keeps prompting with `...` until it returns false.
- **`Shell::eval` does work before the parser runs.** Function definitions (`name() {…}`, `function name`) are detected by `parse_function_start` and stored directly, bypassing the parser. `$((…))` arithmetic is expanded over the whole input string before parsing. `load_rc` has its own separate line-based parser for multi-line functions in `~/.myshellrc`.
- **Parser** (`src/parser/`): `if`/`for`/`while` are recognized only at the very start of the input and handed to `block.rs` as raw text (before tokenizing). Everything else goes through `tokenizer.rs` → recursive descent `parse_sequence` → `parse_and_or` → `parse_pipeline` → `parse_simple`. AST is in `ast.rs`.
- **Functions** are stored as `Vec<String>` of raw lines (`ShellFunction`), and each line is re-`eval`ed on call, with `$1..$9` saved and restored around it.
- **`run_simple`** (`src/executor/mod.rs`) order: expand arithmetic and vars per arg → glob expand → alias substitution → user function → builtin → external process.
- **Environment is kept in two places**: `shell.env` and the real process env (`std::env::set_var`). Code that sets variables updates both; keep that in step.
- **Command substitution `$(…)`** (`expand.rs`) runs through the system `sh -c` / `cmd /C`, not through RShell, so RShell builtins, aliases and functions are not available inside it.

### Builtins and pipelines

- Dispatch table: `run_builtin` in `src/executor/builtin/mod.rs` returns `Option<i32>` (`None` = not a builtin). Builtins return exit codes and print their own errors.
- **Builtin names are duplicated in several hand-maintained lists**, which drift: `run_builtin` (builtin/mod.rs), `is_builtin_cmd` (executor/pipeline.rs), `which` (builtin/core.rs), command-not-found suggestions (builtin/util.rs), and tab completion (completion/mod.rs). When adding a builtin, update all of them; a builtin missing from `is_builtin_cmd` is treated as an external command inside pipelines.
- **How builtins get piped input**: `pipeline.rs` writes the previous stage's output to a temp file (`rshell_pipe_<pid>.tmp` in the temp dir) and **appends that path as the last argument**. So a builtin works in a pipeline only if it accepts a trailing file path argument. Builtin stdout is captured by swapping fd 1 with `dup2` on Unix, or `SetStdHandle` on Windows.

### Cross-platform

Platform differences use `#[cfg(unix)]` / `#[cfg(windows)]` throughout (job reaping, stdout capture, PATH separator, ANSI setup, `chmod`). `windows-sys` is a Windows-only dependency. Any change that touches processes, fds or paths needs both branches.

### Package manager

`src/executor/builtin/pkg/` downloads prebuilt binaries listed in `registry/registry.json` and creates shims in `~/.rshell/bin`, which `Shell::new` adds to the front of `PATH`. The registry is fetched from the `main` branch on GitHub (raw.githubusercontent.com), not read from the local file, and cached on disk for 1 hour. So edits to `registry/registry.json` reach users only after they are pushed to `main`. Each package has separate `windows` and `linux` entries (`url` + `bins` with archive `path` and `shim` name).

### User state

`~/.myshellrc` is sourced at startup. Aliases and functions defined during a session are written back to it automatically (`src/shell/persist.rs`). History is kept by `src/shell/history.rs`, which also handles `!!` / `!n` expansion before eval.

## Tests

Unit tests sit next to the code: `foo.rs` declares `#[cfg(test)] mod tests;`, and the tests live in `foo/tests.rs`. Conventions (from `test docs/README.md`):

- Happy-path and failure-case tests sit side by side; failure cases go under a `// ── Failure cases` divider.
- Failure means `Err` for parser/expansion functions and a non-zero exit code for builtins. Tests assert which one.
- Filesystem tests use their own scratch dir under `std::env::temp_dir()`, named after the test, and remove it at the end. They never write inside the repo.
- Unix-only behaviour (e.g. `chmod` parsing) is gated with `#[cfg(unix)]`.

`test docs/README.md` lists known untested or questionable behaviour (unterminated quotes accepted, trailing garbage in arithmetic, possible `i64` overflow panic, untested `pkg/`, `executor/mod.rs`, `shell/`). `test docs/failure-cases.md` documents the failure-case tests.

## Direction

`VISION.md` holds the agreed goals for 1.0 and the roadmap. In short: "the same shell everywhere" (Windows, macOS and Linux, on x64 and ARM), POSIX sh compliance, builtins always win over system commands, a curated package registry with checksums, and CI on all platforms. Check new work against it.

## Project agents

Subagents in `.claude/agents/`, each covering one area:

- `rshell-builtin-dev`: adds or changes builtins (keeps the five name lists in step)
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
