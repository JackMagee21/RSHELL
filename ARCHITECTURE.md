# How RShell is built

A guide for working on the code. Each source file has one job, stated in its first line (`//!`). Functions and types used by other files have a `///` comment. Run `cargo doc --no-deps --document-private-items --open` to browse all of it.

## How a command runs

```
main.rs        parse the command line (cli.rs), set up the terminal (platform.rs)
  │
  ├─ interactive ─► repl.rs           read a line, keep reading while it's incomplete (`...`)
  └─ script/-c/stdin ─► shell/script.rs  cut the text into complete commands
                         │
                         ▼
               Shell::eval (shell/mod.rs)
                 ├─ function definition? ─► shell/functions.rs stores it, done
                 └─ parser::parse ─► tokenizer.rs (raw words, quotes kept)
                                    block.rs (if / for / while)
                                    ast.rs (Command tree)
                         │
                         ▼
               executor::execute (executor/mod.rs) walks the tree: ; && || | blocks
                 ├─ pipeline.rs      a | b | c
                 └─ simple.rs        one command:
                      1. NAME=value assignments
                      2. expand.rs   ~  $var  $(…)  $((…))  field splitting  globs  quote removal
                      3. alias → function.rs → builtin (builtin/table.rs) → external.rs
                      redirect.rs expands > >> < 2> targets (external.rs opens the files)
```

The exit status of every command is stored in `shell.last_exit_code` (`$?`).

## Where things live

```
src/
├── main.rs              entry point: picks the mode
├── cli.rs               command-line arguments
├── repl.rs              the interactive prompt loop
├── platform.rs          startup setup (signals, Windows ANSI)
├── glob.rs              single-name glob matching (find -name)
├── completion/          tab completion
├── readline/            the line editor (reedline wrapper)
├── shell/
│   ├── mod.rs           Shell state and eval
│   ├── script.rs        multi-line text: is_incomplete, split_commands, run_script
│   ├── functions.rs     spotting and storing function definitions
│   ├── jobs.rs          background job records
│   ├── rc.rs            ~/.myshellrc: load at startup, save aliases/functions
│   ├── history.rs       history file, !! and !n
│   └── prompt.rs        the prompt string
├── parser/
│   ├── mod.rs           parse entry point
│   ├── tokenizer.rs     words and operators
│   ├── block.rs         if / for / while
│   └── ast.rs           the Command tree
└── executor/
    ├── mod.rs           walks the Command tree
    ├── simple.rs        one simple command
    ├── expand.rs        word expansion
    │   ├── arithmetic.rs    $((…))
    │   └── command_subst.rs $(…) and backticks
    ├── function.rs      calling user functions
    ├── redirect.rs      redirect targets, echo > file
    ├── external.rs      OS processes, foreground and background
    ├── pipeline.rs      a | b | c
    ├── capture.rs       capturing stdout into a buffer
    └── builtin/
        ├── table.rs     THE list of builtins (names, help text, function); `true` and `false` live inline here
        ├── mod.rs       dispatch
        ├── nav.rs       cd pwd pushd popd dirs
        ├── vars.rs      export (also `set -e`/`set +e`) unset env
        ├── alias.rs     alias unalias functions
        ├── session.rs   history exit source clear sleep
        ├── help.rs      help which
        ├── suggest.rs   "command not found" + did you mean
        ├── ls.rs        ls
        ├── fs.rs        mkdir rm cp mv cat touch chmod ln
        ├── text.rs      echo head tail wc sort uniq
        ├── xargs.rs     xargs
        ├── grep.rs      grep
        ├── find.rs      find
        ├── test.rs      test [
        ├── jobs.rs      jobs fg bg kill
        ├── mini.rs      the editor's key loop
        │   └── mini/    buffer.rs (undo, save, cursor), render.rs, highlight.rs
        └── pkg/         package manager: mod.rs (dispatch), commands.rs (subcommands),
                         install.rs, registry.rs, meta.rs, paths.rs, progress.rs
```

## To change X, edit Y

| To change… | Edit |
|---|---|
| Add a builtin | one entry in `builtin/table.rs`, plus its function in the file for its group |
| A builtin's behaviour | the file named for it above; its help text is its `table.rs` entry |
| Command-line options (`-c`, `--help`…) | `cli.rs` |
| When the prompt shows `...` | `is_incomplete` in `shell/script.rs` |
| How scripts are split into commands | `split_commands` in `shell/script.rs` |
| New syntax (`case`, `until`, …) | `parser/` (and `is_incomplete` for multi-line forms) |
| `$var`, quoting, globbing, `~` | `executor/expand.rs` |
| `$((…))` | `executor/expand/arithmetic.rs` |
| `$(…)` | `executor/expand/command_subst.rs` |
| `NAME=value` assignments | `executor/simple.rs` |
| Redirects | `executor/redirect.rs` (targets, `echo > file`), `executor/external.rs` (programs). Other builtins ignore redirects for now (a known bug). |
| Pipes | `executor/pipeline.rs` |
| Running external programs | `executor/external.rs` |
| Functions: defining / calling | `shell/functions.rs` / `executor/function.rs` |
| The rc file | `shell/rc.rs` |
| The prompt text | `shell/prompt.rs` |
| Key bindings, tab completion | `readline/`, `completion/` |
| The `mini` editor | `builtin/mini.rs` (keys), `builtin/mini/` (drawing, highlighting, buffer) |
| Packages | `registry/registry.json` (the list) and `builtin/pkg/` |

## Conventions

- **One job per file.** If a change adds a second job to a file, give it its own file.
- **First line `//!`** says the file's job. **`///`** on every function and type another file uses.
- **Tests sit next to the code:** `foo.rs` has `#[cfg(test)] mod tests;` and the tests live in `foo/tests.rs`. Behaviour that prints is tested end to end in `tests/cli.rs` and `tests/inputs.rs`. See `test docs/README.md`.
- **Both platforms.** Anything touching processes, file descriptors or paths needs `#[cfg(unix)]` and `#[cfg(windows)]` branches.
