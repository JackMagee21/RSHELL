# RShell Vision and Roadmap to 1.0

Decided 2026-12-15 in an interview with the project owner. This is the reference for what RShell is becoming. When a change conflicts with it, update this file on purpose rather than drifting from it.

## What RShell is

**The same shell everywhere.** RShell behaves the same on Windows, macOS and Linux, on x64 and ARM. The same scripts, builtins and habits work on every machine, with no WSL, Cygwin or coreutils install. It's a public product for anyone who wants that, not only a personal tool.

## Decisions

| Area | Decision | What it means in practice |
|------|----------|---------------------------|
| Audience | General public | Stability, docs and installs matter as much as features. |
| Scripting | **POSIX sh** compliance | Standard `#!/bin/sh` scripts and install scripts run unchanged. Bash extras are optional and come after POSIX. When POSIX and bash disagree, follow POSIX. |
| Platforms | Windows x64, Linux x64, macOS Apple Silicon, ARM Linux, Windows ARM | Each is a first-class target: CI, release binaries and package registry entries for all of them. |
| Builtin vs system command | **The builtin always wins** | `ls`, `grep`, `find` etc. behave the same on every OS. Use `command ls` or the full path to reach the system tool. |
| Package manager | Grow it. **Curated registry with SHA-256 checksums** | Every package is approved by PR. Every entry pins a hash that is checked before install. Entries are per OS and per chip type. |
| `mini` editor | Grow it to **nano level** | Search/replace, line numbers, multi-step undo/redo, mouse, more syntax languages. Not a full IDE. |
| Configuration | **Keep it minimal**, plus **prompt theming** and **plugins** | Settings live in the startup script, with no separate config system. Prompt segments and colours can be configured. Third-party extensions (custom builtins, completions) come through a plugin mechanism. |
| Distribution | Install scripts + GitHub Releases, OS package managers (winget, Scoop, Homebrew, apt/AUR), `cargo install` | Prebuilt binaries built by CI for every platform. |
| 1.0 quality bar | **CI on all platforms** + **stable enough to use every day** | Tests, clippy and builds on every push for Windows, Linux and macOS. Used as the main shell for weeks with no crashes or data loss. |
| Process | Solo, with Claude Code | Keep process light. No contributor infrastructure needed yet. |

## Gaps between today and 1.0

### Core shell / POSIX
- ~~No script mode.~~ Done: `rSHELL script.sh args…`, `-c`, `-s`/piped stdin, `-i`, `--help`/`--version`, and `#!` support. Left for the POSIX milestone: positional parameters stop at `$9` (`$#`/`$@` only count those), and `shift` doesn't exist yet.
- ~~`$(…)` runs through the system `sh` / `cmd`.~~ Done. `$(…)` and backticks run inside RShell as a subshell, and the tokenizer and expansion now follow POSIX word rules (quoting, `x=value` assignment, field splitting). Still open:
  - `${x:-default}` and the other parameter operators;
  - assignment prefixes inside pipelines (`X=1 cmd | …`);
  - every variable is exported (there are no unexported shell variables).
- **Commands after a block's end on the same line are dropped.** In `for …; done; echo end`, the `echo end` never runs, and `if`/`for`/`while` are only recognised at the start of a line.
- **Builtins ignore redirects.** `pwd > out.txt` prints to the screen and creates no file. Only `echo` has special redirect handling. `capture_stdout` makes the fix straightforward.
- Missing POSIX syntax: `case`, `until`, here-documents, `elif`, `break`/`continue`, `return`, `local` (not POSIX, but needed by real scripts), `$?`, `${var:-default}` and other parameter expansions, field splitting with `IFS`, backtick substitution, subshells `( … )`, `{ …; }` groups, `trap`, `set -eux`, `shift`, `read`, `printf`, `exec`, `eval`, `:`.
- Parser gaps: unterminated quotes are accepted, `if`/`for`/`while` are only recognised at the start of input, function bodies are stored as raw lines and split on `;` without respecting quotes, and arithmetic is expanded before quotes are resolved.
- Arithmetic: overflow can panic, trailing garbage is accepted, and POSIX operators (comparison, logical, bitwise, assignment) are missing.

### Same-everywhere
- ~~Builtin names are kept in five hand-maintained lists that already disagree.~~ Done: `BUILTINS` in `src/executor/builtin/table.rs` is now the one table.
- Make sure builtins win over system commands, and add `command` and `type`.
- `find_closest_command` in `suggest.rs` splits PATH on `:` even on Windows.
- Builtin behaviour and flags should be the same on every OS, with tests that run on each.
- On Windows, `reap_jobs` starts a `tasklist` process for every background job at every prompt.
- Naming: `~/.myshellrc` and the `myshell:` error prefixes should become `rshell` (move existing rc files over automatically).

### Package manager
- Add a `sha256` field to every registry entry and check it before extracting.
- The registry schema needs chip-type keys as well as OS keys (x64/arm64 for windows/linux/macos). On macOS, packages currently fall back to the Linux binaries, which can't run there.
- `install.sh` must pick the release asset for the current OS and chip type. Today it takes the first non-`.exe` asset. `install.ps1` must handle ARM.

### Release and quality
- GitHub Actions: test, clippy and fmt check on Windows, Linux and macOS, plus release builds for all five targets.
- Version numbers, a CHANGELOG, and tagged releases.
- Packaging for winget, Scoop, Homebrew, AUR/apt, and crates.io (the package name will likely need changing to lowercase `rshell`, keeping the `rSHELL` binary name).

### UX
- Prompt theming (git, exit code, time, colours).
- A plugin mechanism for custom builtins and completions.
- `mini`: search/replace, line numbers, redo, mouse, more languages.

## Suggested milestone order

1. **Foundations:** CI on 3 OSes, one builtin table, script mode (`file.sh`, `-c`), `$(…)` run inside RShell, naming cleanup.
2. **POSIX core:** missing syntax and parameter expansion, quoting correctness, and the builtins scripts rely on (`read`, `printf`, `shift`, `set`, `trap`, `exec`, `eval`, `command`, `type`).
3. **Platforms:** ARM and macOS release targets, chip-aware install scripts, chip-aware registry with checksums.
4. **Distribution:** semver releases, changelog, winget/Scoop/Homebrew/AUR/crates.io.
5. **UX:** prompt theming, `mini` at nano level, plugins.
6. **1.0:** daily-driver soak period, fix whatever it turns up.
