//! The single list of builtin commands. Dispatch, pipelines, `which`,
//! "did you mean?" suggestions, tab completion and `help` all read from
//! BUILTINS, so adding a builtin means adding one entry here.

use super::{
    alias, find, fs, grep, help, jobs, ls, mini, nav, pkg, session, test, text, vars, xargs,
};
use crate::shell::Shell;

/// Groups builtins into the topics shown by `help <topic>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Nav,
    Files,
    Search,
    Text,
    Shell,
    Editor,
    Jobs,
    Pkg,
}

impl Category {
    /// In the order `help` lists them.
    pub const ALL: [Category; 8] = [
        Category::Nav,
        Category::Files,
        Category::Search,
        Category::Text,
        Category::Shell,
        Category::Editor,
        Category::Jobs,
        Category::Pkg,
    ];

    /// Names accepted by `help <topic>`; the first is the one shown.
    pub fn topics(self) -> &'static [&'static str] {
        match self {
            Category::Nav => &["nav", "navigation"],
            Category::Files => &["files", "file"],
            Category::Search => &["search"],
            Category::Text => &["text"],
            Category::Shell => &["shell"],
            Category::Editor => &["editor", "mini"],
            Category::Jobs => &["jobs", "job"],
            Category::Pkg => &["pkg", "packages", "package"],
        }
    }

    /// Heading used for this category in `help`.
    pub fn title(self) -> &'static str {
        match self {
            Category::Nav => "Navigation",
            Category::Files => "Files",
            Category::Search => "Search",
            Category::Text => "Text",
            Category::Shell => "Shell",
            Category::Editor => "Editor",
            Category::Jobs => "Job Control",
            Category::Pkg => "Packages",
        }
    }

    /// Extra lines printed after the command list of `help <topic>`.
    pub fn notes(self) -> &'static str {
        match self {
            Category::Search => {
                "    grep flags: -r recursive  -n line numbers  -i ignore case\n\
                 \x20               -v invert     -c count matches\n"
            }
            Category::Editor => {
                "    Keybindings:\n\
                 \x20     Ctrl+S           Save\n\
                 \x20     Ctrl+Z           Undo\n\
                 \x20     Ctrl+Q           Quit\n\
                 \x20     Arrow keys       Move cursor\n\
                 \x20     Home / End       Start / end of line\n\n\
                 \x20   Syntax highlighting is applied automatically based on\n\
                 \x20   file extension: .rs  .py  .js  .ts  .sh\n"
            }
            Category::Jobs => {
                "    cmd &              Run command in background\n\
                 \x20   Ctrl+Z             Suspend foreground job\n"
            }
            _ => "",
        }
    }
}

/// One builtin command: its names, help text and the function that runs it.
pub struct Builtin {
    /// Every name the builtin answers to; the first is the main one.
    pub names: &'static [&'static str],
    pub category: Category,
    /// Synopsis shown by `help`, e.g. `ls [-la] [dir]`.
    pub usage: &'static str,
    /// One-line description shown by `help`.
    pub summary: &'static str,
    pub run: fn(&mut Shell, &[String]) -> i32,
}

/// Every builtin. Add a builtin by adding an entry here; nothing else needs to change.
pub static BUILTINS: &[Builtin] = &[
    // ── Navigation ────────────────────────────────────────────
    Builtin {
        names: &["cd"],
        category: Category::Nav,
        usage: "cd [dir]",
        summary: "Change directory (- for previous, ~ for home)",
        run: nav::builtin_cd,
    },
    Builtin {
        names: &["pwd"],
        category: Category::Nav,
        usage: "pwd",
        summary: "Print working directory",
        run: |sh, _| nav::builtin_pwd(sh),
    },
    Builtin {
        names: &["pushd"],
        category: Category::Nav,
        usage: "pushd [dir]",
        summary: "Push directory onto stack and cd",
        run: nav::builtin_pushd,
    },
    Builtin {
        names: &["popd"],
        category: Category::Nav,
        usage: "popd",
        summary: "Pop directory stack and cd back",
        run: |sh, _| nav::builtin_popd(sh),
    },
    Builtin {
        names: &["dirs"],
        category: Category::Nav,
        usage: "dirs",
        summary: "Show directory stack",
        run: |sh, _| nav::builtin_dirs(sh),
    },
    // ── Files ─────────────────────────────────────────────────
    Builtin {
        names: &["ls"],
        category: Category::Files,
        usage: "ls [-la] [dir]",
        summary: "List directory contents",
        run: |sh, a| ls::builtin_ls(sh, a),
    },
    Builtin {
        names: &["mkdir"],
        category: Category::Files,
        usage: "mkdir [-p] DIR",
        summary: "Create directory",
        run: |_, a| fs::builtin_mkdir(a),
    },
    Builtin {
        names: &["rm"],
        category: Category::Files,
        usage: "rm [-rf] FILE",
        summary: "Remove file or directory",
        run: |_, a| fs::builtin_rm(a),
    },
    Builtin {
        names: &["cp"],
        category: Category::Files,
        usage: "cp [-r] SRC DEST",
        summary: "Copy file or directory",
        run: |_, a| fs::builtin_cp(a),
    },
    Builtin {
        names: &["mv"],
        category: Category::Files,
        usage: "mv SRC DEST",
        summary: "Move or rename file",
        run: |_, a| fs::builtin_mv(a),
    },
    Builtin {
        names: &["cat"],
        category: Category::Files,
        usage: "cat FILE",
        summary: "Print file contents",
        run: |_, a| fs::builtin_cat(a),
    },
    Builtin {
        names: &["touch"],
        category: Category::Files,
        usage: "touch FILE",
        summary: "Create or update file timestamp",
        run: |_, a| fs::builtin_touch(a),
    },
    Builtin {
        names: &["chmod"],
        category: Category::Files,
        usage: "chmod MODE FILE",
        summary: "Change file permissions",
        run: |_, a| fs::builtin_chmod(a),
    },
    Builtin {
        names: &["ln"],
        category: Category::Files,
        usage: "ln [-s] SRC DEST",
        summary: "Create hard or symbolic link",
        run: |_, a| fs::builtin_ln(a),
    },
    // ── Search ────────────────────────────────────────────────
    Builtin {
        names: &["grep"],
        category: Category::Search,
        usage: "grep [-rnivc] PAT [FILE]",
        summary: "Search for pattern in files",
        run: |_, a| grep::builtin_grep(a),
    },
    Builtin {
        names: &["find"],
        category: Category::Search,
        usage: "find [DIR] [-name PAT]",
        summary: "Search for files by name",
        run: |_, a| find::builtin_find(a),
    },
    // ── Text ──────────────────────────────────────────────────
    Builtin {
        names: &["head"],
        category: Category::Text,
        usage: "head [-n N] FILE",
        summary: "Show first N lines (default 10)",
        run: |_, a| text::builtin_head(a),
    },
    Builtin {
        names: &["tail"],
        category: Category::Text,
        usage: "tail [-n N] FILE",
        summary: "Show last N lines (default 10)",
        run: |_, a| text::builtin_tail(a),
    },
    Builtin {
        names: &["wc"],
        category: Category::Text,
        usage: "wc [-lwc] FILE",
        summary: "Count lines (-l), words (-w), chars (-c)",
        run: |_, a| text::builtin_wc(a),
    },
    Builtin {
        names: &["sort"],
        category: Category::Text,
        usage: "sort [-rn] FILE",
        summary: "Sort lines (-r reverse, -n numeric)",
        run: |_, a| text::builtin_sort(a),
    },
    Builtin {
        names: &["uniq"],
        category: Category::Text,
        usage: "uniq [-c] FILE",
        summary: "Remove duplicate lines (-c count)",
        run: |_, a| text::builtin_uniq(a),
    },
    Builtin {
        names: &["xargs"],
        category: Category::Text,
        usage: "xargs CMD",
        summary: "Build and run commands from stdin",
        run: |_, a| xargs::builtin_xargs(a),
    },
    Builtin {
        names: &["env"],
        category: Category::Text,
        usage: "env",
        summary: "Show all environment variables",
        run: |_, a| vars::builtin_env(a),
    },
    // ── Shell ─────────────────────────────────────────────────
    Builtin {
        names: &["echo"],
        category: Category::Shell,
        usage: "echo [-n] [args]",
        summary: "Print text (-n no newline)",
        run: |_, a| text::builtin_echo(a),
    },
    Builtin {
        names: &["export", "set"],
        category: Category::Shell,
        usage: "export [VAR=VAL]",
        summary: "Set or show environment variables",
        run: vars::builtin_export,
    },
    Builtin {
        names: &["unset"],
        category: Category::Shell,
        usage: "unset VAR",
        summary: "Remove environment variable",
        run: vars::builtin_unset,
    },
    Builtin {
        names: &["alias"],
        category: Category::Shell,
        usage: "alias [k=v]",
        summary: "Set or show aliases",
        run: alias::builtin_alias,
    },
    Builtin {
        names: &["unalias"],
        category: Category::Shell,
        usage: "unalias NAME",
        summary: "Remove alias",
        run: alias::builtin_unalias,
    },
    Builtin {
        names: &["history"],
        category: Category::Shell,
        usage: "history",
        summary: "Show command history",
        run: |sh, _| session::builtin_history(sh),
    },
    Builtin {
        names: &["source", "."],
        category: Category::Shell,
        usage: "source FILE",
        summary: "Execute commands from a file",
        run: session::builtin_source,
    },
    Builtin {
        names: &["functions"],
        category: Category::Shell,
        usage: "functions",
        summary: "List defined shell functions",
        run: |sh, _| alias::builtin_functions(sh),
    },
    Builtin {
        names: &["which"],
        category: Category::Shell,
        usage: "which CMD",
        summary: "Show path to a command",
        run: |_, a| help::builtin_which(a),
    },
    Builtin {
        names: &["test", "["],
        category: Category::Shell,
        usage: "test EXPR / [ EXPR ]",
        summary: "Evaluate a condition (-f, -d, -z, -eq ...)",
        run: |_, a| test::builtin_test(a),
    },
    Builtin {
        names: &["true"],
        category: Category::Shell,
        usage: "true",
        summary: "Do nothing, successfully",
        run: |_, _| 0,
    },
    Builtin {
        names: &["false"],
        category: Category::Shell,
        usage: "false",
        summary: "Do nothing, unsuccessfully",
        run: |_, _| 1,
    },
    Builtin {
        names: &["clear", "cls"],
        category: Category::Shell,
        usage: "clear / cls",
        summary: "Clear the screen",
        run: |_, _| session::builtin_clear(),
    },
    Builtin {
        names: &["sleep"],
        category: Category::Shell,
        usage: "sleep SECS",
        summary: "Wait for N seconds",
        run: |_, a| session::builtin_sleep(a),
    },
    Builtin {
        names: &["help"],
        category: Category::Shell,
        usage: "help [topic]",
        summary: "Show this help",
        run: |_, a| help::builtin_help_topic(a),
    },
    Builtin {
        names: &["exit", "quit"],
        category: Category::Shell,
        usage: "exit [N]",
        summary: "Exit rshell with status N (default: last status)",
        run: session::builtin_exit,
    },
    // ── Editor ────────────────────────────────────────────────
    Builtin {
        names: &["mini"],
        category: Category::Editor,
        usage: "mini FILE",
        summary: "Open file in built-in text editor",
        run: |_, a| mini::builtin_mini(a),
    },
    // ── Jobs ──────────────────────────────────────────────────
    Builtin {
        names: &["jobs"],
        category: Category::Jobs,
        usage: "jobs",
        summary: "List background jobs",
        run: |sh, _| jobs::builtin_jobs(sh),
    },
    Builtin {
        names: &["fg"],
        category: Category::Jobs,
        usage: "fg [%id]",
        summary: "Bring job to foreground",
        run: jobs::builtin_fg,
    },
    Builtin {
        names: &["bg"],
        category: Category::Jobs,
        usage: "bg [%id]",
        summary: "Resume stopped job in background",
        run: jobs::builtin_bg,
    },
    Builtin {
        names: &["kill"],
        category: Category::Jobs,
        usage: "kill [%id|pid]",
        summary: "Kill a job or process",
        run: jobs::builtin_kill,
    },
    // ── Packages ──────────────────────────────────────────────
    Builtin {
        names: &["pkg"],
        category: Category::Pkg,
        usage: "pkg SUBCOMMAND",
        summary: "list, search, install, uninstall, update, upgrade",
        run: |_, a| pkg::builtin_pkg(a),
    },
    Builtin {
        names: &["install"],
        category: Category::Pkg,
        usage: "install PKG",
        summary: "Download and install a package",
        run: |_, a| pkg::builtin_install(a),
    },
    Builtin {
        names: &["uninstall"],
        category: Category::Pkg,
        usage: "uninstall PKG",
        summary: "Remove an installed package",
        run: |_, a| pkg::builtin_uninstall(a),
    },
];

/// The builtin called `name`, if there is one.
pub fn lookup(name: &str) -> Option<&'static Builtin> {
    BUILTINS.iter().find(|b| b.names.contains(&name))
}

/// Whether `name` (or one of its aliases) is a builtin.
pub fn is_builtin(name: &str) -> bool {
    lookup(name).is_some()
}

/// Every name any builtin answers to, aliases included.
pub fn all_names() -> impl Iterator<Item = &'static str> {
    BUILTINS.iter().flat_map(|b| b.names.iter().copied())
}

/// The builtins listed under `category`, in table order.
pub fn in_category(category: Category) -> impl Iterator<Item = &'static Builtin> {
    BUILTINS.iter().filter(move |b| b.category == category)
}

#[cfg(test)]
mod tests;
