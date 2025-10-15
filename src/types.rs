use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Builtin {
    Cd(Option<String>),
    Pwd,
    Exit(Option<i32>),
    Export(String, String),
    Ppd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Redirection {
    In(PathBuf),
    Out(PathBuf), // overwrite
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    pub argv: Vec<String>,
    pub redirs: Vec<Redirection>,
    pub is_background: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TopLevel {
    Builtin(Builtin),
    External(CommandSpec),
    Pipeline(Vec<CommandSpec>, bool), // commands, background?
}
