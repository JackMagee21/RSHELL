//! The parsed form of a command line (the AST) that the parser builds and the executor runs.

// Some variants are only built in certain configurations, so rustc sees them as unused.
/// A parsed command: a simple command, or commands joined by `|`, `&&`, `||`, `;`, or an if/for/while block.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum Command {
    Simple {
        args: Vec<String>,
        redirects: Vec<Redirect>,
        background: bool,
    },
    Pipeline(Vec<Command>),
    And(Box<Command>, Box<Command>),
    Or(Box<Command>, Box<Command>),
    Sequence(Box<Command>, Box<Command>),
    If {
        condition: Box<Command>,
        body: Vec<Command>,
        else_body: Option<Vec<Command>>,
    },
    For {
        var: String,
        items: Vec<String>,
        body: Vec<Command>,
    },
    While {
        condition: Box<Command>,
        body: Vec<Command>,
    },
    /// User-defined function call
    FunctionCall {
        name: String,
        args: Vec<String>,
    },
    /// Function definition
    FunctionDef {
        name: String,
        body: Vec<String>,
    },
}

/// One redirect on a command, with its raw (unexpanded) target.
#[derive(Debug, Clone)]
pub enum Redirect {
    StdoutTo(String),
    StdoutAppend(String),
    StdinFrom(String),
    StderrTo(String),
    StderrToStdout,
}
