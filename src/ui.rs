use rustyline::completion::{Completer, FilenameCompleter, Pair};
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::validate::Validator;
use rustyline::{Context, Helper};
use std::env;
use std::fs;
use std::path::Path;

pub struct RushHelper {
    file_comp: FilenameCompleter,
    builtins: Vec<&'static str>,
    commands: Vec<String>,
}

impl RushHelper {
    pub fn new() -> Self {
        let commands = collect_path_commands();
        Self {
            file_comp: FilenameCompleter::new(),
            builtins: vec!["cd", "pwd", "exit", "export", "ppd"],
            commands,
        }
    }
}

fn is_executable(md: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = md.permissions().mode();
        mode & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn collect_path_commands() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(path) = env::var("PATH") {
        for p in path.split(':') {
            let dir = Path::new(p);
            if let Ok(rd) = fs::read_dir(dir) {
                for e in rd.flatten() {
                    let path = e.path();
                    if path.is_file() {
                        if let Ok(md) = e.metadata() {
                            if is_executable(&md) {
                                if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                                    out.push(name.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

impl Helper for RushHelper {}

impl Completer for RushHelper {
    type Candidate = Pair;

    fn complete(&self, line: &str, pos: usize, ctx: &Context<'_>) -> rustyline::Result<(usize, Vec<Pair>)> {
        // Determine if completing first token
        let before = &line[..pos];
        let first = before.trim_start();
        let start_offset = before.len() - first.len();
        let is_first_token = !first.contains(char::is_whitespace);

        if is_first_token {
            let start = start_offset;
            let prefix = &line[start..pos];
            let mut cands: Vec<Pair> = Vec::new();
            for b in &self.builtins {
                if b.starts_with(prefix) { cands.push(Pair { display: (*b).into(), replacement: (*b).into() }); }
            }
            for c in &self.commands {
                if c.starts_with(prefix) { cands.push(Pair { display: c.clone(), replacement: c.clone() }); }
            }
            Ok((start, cands))
        } else {
            self.file_comp.complete(line, pos, ctx)
        }
    }
}

impl Hinter for RushHelper {
    type Hint = String;

    fn hint(&self, _line: &str, _pos: usize, _ctx: &Context<'_>) -> Option<String> {
        // Simple history-based hinting - for now just return None
        // In rustyline 13, HistoryHinter is not directly available
        None
    }
}

impl Highlighter for RushHelper {}
impl Validator for RushHelper {}

pub fn make_prompt(cwd: &Path, last_status: i32) -> String {
    let home = home::home_dir();
    let mut path = cwd.display().to_string();
    if let Some(h) = home {
        let hstr = h.display().to_string();
        if path.starts_with(&hstr) {
            path = path.replacen(&hstr, "~", 1);
        }
    }
    let status_color = if last_status == 0 { "\x1b[32m" } else { "\x1b[31m" }; // green/red
    format!("\x1b[1m[rush]\x1b[0m {}{}\x1b[0m > ", status_color, path)
}
