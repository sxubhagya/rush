mod parser;
mod executor;
mod builtins;
mod types;
mod ui;

use anyhow::Result;
use rustyline::{error::ReadlineError, Editor};
use rustyline::history::DefaultHistory;
use std::env;
use std::io::{self, BufRead};

fn prompt() -> String {
    let cwd = env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("?"));
    let home = home::home_dir();
    let mut path = cwd.display().to_string();
    if let Some(h) = home {
        let hstr = h.display().to_string();
        if path.starts_with(&hstr) {
            path = path.replacen(&hstr, "~", 1);
        }
    }
    format!("{path} > ")
}

fn main() -> Result<()> {
    // Non-interactive mode: if stdin is not a TTY, read commands and run
    if !atty::is(atty::Stream::Stdin) {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let line = line?;
            let line = line.trim();
            if line.is_empty() { continue; }
            match parser::parse_line(line) {
                Ok(cmd) => { if let Err(e) = executor::execute(cmd) { eprintln!("rush: {}", e); } }
                Err(e) => eprintln!("rush: parse error: {}", e),
            }
        }
        return Ok(());
    }

    let mut rl = Editor::<ui::RushHelper, DefaultHistory>::new()?;
    rl.set_helper(Some(ui::RushHelper::new()));
    // Load history if exists
    if rl.load_history(".rush_history").is_err() {
        // no history yet
    }

    let mut last_status: i32 = 0;
    loop {
        let p = ui::make_prompt(&env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("?")), last_status);
        match rl.readline(&p) {
            Ok(line) => {
                let line = line.trim();
                if line.is_empty() { continue; }
                rl.add_history_entry(line)?;
                match parser::parse_line(line) {
                    Ok(cmd) => {
                        match executor::execute(cmd) {
                            Ok(code) => { last_status = code; }
                            Err(e) => { eprintln!("rush: {}", e); last_status = 1; }
                        }
                    }
                    Err(e) => eprintln!("rush: parse error: {}", e),
                }
            }
            Err(ReadlineError::Interrupted) => {
                // Ctrl-C: just print newline and continue
                println!();
                continue;
            }
            Err(ReadlineError::Eof) => {
                // Ctrl-D: exit
                println!();
                break;
            }
            Err(err) => {
                eprintln!("rush: readline error: {}", err);
                break;
            }
        }
    }

    // Save history
    let _ = rl.save_history(".rush_history");
    Ok(())
}
