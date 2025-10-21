use anyhow::{bail, Context, Result};
use crate::types::{Builtin, CommandSpec, Redirection, TopLevel};

fn is_whitespace(c: char) -> bool { c.is_whitespace() }

fn tokenize(input: &str) -> Vec<String> {
    // Simple tokenizer: splits by whitespace but keeps | < > & as separate tokens
    let mut toks = Vec::new();
    let mut cur = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\'' if !in_double => {
                in_single = !in_single;
                continue;
            }
            '"' if !in_single => {
                in_double = !in_double;
                continue;
            }
            '|' | '<' | '>' | '&' if !in_single && !in_double => {
                if !cur.is_empty() { toks.push(cur.clone()); cur.clear(); }
                toks.push(ch.to_string());
            }
            c if is_whitespace(c) && !in_single && !in_double => {
                if !cur.is_empty() { toks.push(cur.clone()); cur.clear(); }
            }
            _ => cur.push(ch),
        }
    }
    if !cur.is_empty() { toks.push(cur); }
    toks
}

fn parse_redirs(argv: Vec<String>) -> Result<(Vec<String>, Vec<Redirection>)> {
    let mut out_argv = Vec::new();
    let mut redirs = Vec::new();
    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "<" => {
                let Some(path) = argv.get(i+1) else { bail!("missing filename after <"); };
                redirs.push(Redirection::In(path.into()));
                i += 2;
            }
            ">" => {
                let Some(path) = argv.get(i+1) else { bail!("missing filename after >"); };
                redirs.push(Redirection::Out(path.into()));
                i += 2;
            }
            tok => { out_argv.push(tok.to_string()); i += 1; }
        }
    }
    Ok((out_argv, redirs))
}

pub fn parse_line(line: &str) -> Result<TopLevel> {
    let tokens = tokenize(line);
    if tokens.is_empty() { bail!("empty input"); }

    // detect background '&' at end
    let mut bg = false;
    let mut toks = tokens;
    if toks.last().map(|t| t.as_str()) == Some("&") {
        bg = true;
        toks.pop();
    }

    // split by '|'
    let mut segments: Vec<Vec<String>> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    for t in toks {
        if t == "|" {
            if cur.is_empty() { bail!("syntax error near '|'"); }
            segments.push(std::mem::take(&mut cur));
        } else {
            cur.push(t);
        }
    }
    if !cur.is_empty() { segments.push(cur); }

    // if single segment, check builtins
    if segments.len() == 1 {
        let (argv, redirs) = parse_redirs(segments.remove(0))?;
        if argv.is_empty() { bail!("empty command"); }
        match argv[0].as_str() {
            "cd" => {
                if redirs.iter().any(|_| true) { bail!("redirection not supported for builtins"); }
                let arg = argv.get(1).cloned();
                if argv.len() > 2 { bail!("cd: too many arguments"); }
                return Ok(TopLevel::Builtin(Builtin::Cd(arg)));
            }
            "pwd" => {
                if redirs.iter().any(|_| true) { bail!("redirection not supported for builtins"); }
                if argv.len() > 1 { bail!("pwd: too many arguments"); }
                return Ok(TopLevel::Builtin(Builtin::Pwd));
            }
            "exit" => {
                if redirs.iter().any(|_| true) { bail!("redirection not supported for builtins"); }
                let code = if argv.len() > 1 { Some(argv[1].parse::<i32>().unwrap_or(0)) } else { None };
                if argv.len() > 2 { bail!("exit: too many arguments"); }
                return Ok(TopLevel::Builtin(Builtin::Exit(code)));
            }
            "export" => {
                if redirs.iter().any(|_| true) { bail!("redirection not supported for builtins"); }
                if argv.len() != 2 { bail!("export: usage: export VAR=value"); }
                let pair = &argv[1];
                let mut split = pair.splitn(2, '=');
                let var = split
                    .next()
                    .context("export: missing VAR")?
                    .to_string();
                let val = split.next().unwrap_or("").to_string();
                return Ok(TopLevel::Builtin(Builtin::Export(var, val)));
            }
            "ppd" => {
                if redirs.iter().any(|_| true) { bail!("redirection not supported for builtins"); }
                if argv.len() > 1 { bail!("ppd: too many arguments"); }
                return Ok(TopLevel::Builtin(Builtin::Ppd));
            }
            _ => {
                return Ok(TopLevel::External(CommandSpec { argv, redirs, is_background: bg }));
            }
        }
    }

    // pipeline
    let mut cmds = Vec::new();
    for seg in segments {
        let (argv, redirs) = parse_redirs(seg)?;
        if argv.is_empty() { bail!("empty command in pipeline"); }
        cmds.push(CommandSpec { argv, redirs, is_background: bg });
    }
    Ok(TopLevel::Pipeline(cmds, bg))
}
