//! The rc file (~/.myshellrc): running it at startup, and writing aliases and
//! functions back to it so they survive across sessions.

use super::Shell;
use anyhow::Result;

impl Shell {
    /// Load and execute ~/.myshellrc on startup.
    pub fn load_rc(&mut self) -> Result<()> {
        let rc_path = dirs::home_dir().unwrap_or_default().join(".myshellrc");

        if rc_path.exists() {
            let content = std::fs::read_to_string(&rc_path)?;
            self.run_script(&content, "~/.myshellrc");
        }
        Ok(())
    }

    /// Write all current aliases back to ~/.myshellrc.
    pub fn save_aliases(&self) {
        if !self.persist {
            return;
        }
        let rc_path = dirs::home_dir().unwrap_or_default().join(".myshellrc");

        let existing = std::fs::read_to_string(&rc_path).unwrap_or_default();

        // Strip old alias lines, then re-append all current aliases
        let mut lines: Vec<String> = existing
            .lines()
            .filter(|l| !l.trim_start().starts_with("alias "))
            .map(|l| l.to_string())
            .collect();

        if !self.aliases.is_empty() {
            lines.push(String::new());
            lines.push("# aliases".to_string());
            let mut sorted: Vec<(&String, &String)> = self.aliases.iter().collect();
            sorted.sort_by_key(|(k, _)| k.as_str());
            for (k, v) in sorted {
                lines.push(format!("alias {}='{}'", k, v));
            }
        }

        let content = lines.join("\n") + "\n";
        if let Err(e) = std::fs::write(&rc_path, content) {
            eprintln!("myshell: warning: could not save aliases: {}", e);
        }
    }

    /// Write all current user-defined functions back to ~/.myshellrc.
    pub fn save_functions(&self) {
        if !self.persist {
            return;
        }
        let rc_path = dirs::home_dir().unwrap_or_default().join(".myshellrc");

        let existing = std::fs::read_to_string(&rc_path).unwrap_or_default();

        // Strip old function blocks, then re-append all current functions
        let mut lines = strip_function_blocks(&existing);

        if !self.functions.is_empty() {
            lines.push(String::new());
            let mut sorted: Vec<(&String, &super::ShellFunction)> = self.functions.iter().collect();
            sorted.sort_by_key(|(k, _)| k.as_str());
            for (name, func) in sorted {
                lines.push(format!("function {}() {{", name));
                for line in &func.body {
                    lines.push(format!("    {}", line));
                }
                lines.push("}".to_string());
                lines.push(String::new());
            }
        }

        let content = lines.join("\n") + "\n";
        if let Err(e) = std::fs::write(&rc_path, content) {
            eprintln!("myshell: warning: could not save functions: {}", e);
        }
    }
}

/// The rc file's lines with every function definition removed.
fn strip_function_blocks(rc: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut in_func = false;
    for line in rc.lines() {
        if !in_func && (line.starts_with("function ") || line.contains("() {")) {
            // A one-line `name() { a; b }` closes itself; don't swallow what follows.
            in_func = !line.trim_end().ends_with('}');
            continue;
        }
        if in_func {
            if line.trim() == "}" {
                in_func = false;
            }
            continue;
        }
        lines.push(line.to_string());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::strip_function_blocks;

    #[test]
    fn strips_multi_line_and_one_line_functions_only() {
        let rc = "export A=1\ngreet() { echo hi; echo there }\nexport AFTER=1\nalias x='echo x'\nfunction old() {\n    echo old\n}\nexport LAST=1";
        assert_eq!(
            strip_function_blocks(rc),
            vec![
                "export A=1",
                "export AFTER=1",
                "alias x='echo x'",
                "export LAST=1"
            ]
        );
    }
}
