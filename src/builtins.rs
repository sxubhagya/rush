use anyhow::{bail, Context, Result};
use std::{env, fs, path::{Path, PathBuf}};

pub fn cmd_cd(arg: Option<String>) -> Result<i32> {
    let target = match arg.as_deref() {
        None | Some("~") => {
            if let Some(h) = home::home_dir() { h } else { bail!("cd: cannot determine home directory"); }
        }
        Some("-") => {
            if let Ok(prev) = env::var("OLDPWD") { std::path::PathBuf::from(prev) } else { env::current_dir()? }
        }
        Some(p) => Path::new(p).to_path_buf(),
    };
    let old = env::current_dir()?;
    if let Err(e) = env::set_current_dir(&target) {
        bail!("cd: {}: {}", target.display(), e);
    }
    std::env::set_var("OLDPWD", old);
    Ok(0)
}

pub fn cmd_pwd() -> Result<i32> {
    let cwd = env::current_dir()?;
    println!("{}", cwd.display());
    Ok(0)
}

pub fn cmd_exit(code: Option<i32>) -> Result<i32> {
    let c = code.unwrap_or(0);
    std::process::exit(c);
}

pub fn cmd_export(key: String, value: String) -> Result<i32> {
    if key.is_empty() { bail!("export: empty variable name"); }
    std::env::set_var(key, value);
    Ok(0)
}

fn read_to_string_if_exists(p: &Path) -> Option<String> {
    if p.exists() { fs::read_to_string(p).ok() } else { None }
}

fn assets_path_from_exe() -> Option<PathBuf> {
    // Try to locate project assets relative to the compiled binary: target/(debug|release)/rush
    // assets should be at ../../assets/ppd.txt
    let exe = env::current_exe().ok()?;
    let parent = exe.parent()?; // ...(debug|release)
    let target = parent.parent()?; // .../target
    let root = target.parent()?; // project root
    Some(root.join("assets").join("ppd.txt"))
}

fn load_ppd_text() -> String {
    // 1) RUSH_PPD_PATH env var
    if let Ok(path) = env::var("RUSH_PPD_PATH") {
        let p = PathBuf::from(path);
        if let Some(s) = read_to_string_if_exists(&p) { return s; }
    }

    // 2) XDG config: $XDG_CONFIG_HOME/rush/ppd.txt or ~/.config/rush/ppd.txt
    if let Ok(cfg) = env::var("XDG_CONFIG_HOME") {
        let p = Path::new(&cfg).join("rush").join("ppd.txt");
        if let Some(s) = read_to_string_if_exists(&p) { return s; }
    }
    if let Some(home) = home::home_dir() {
        let p = home.join(".config").join("rush").join("ppd.txt");
        if let Some(s) = read_to_string_if_exists(&p) { return s; }
    }

    // 3) Repo assets relative to executable
    if let Some(p) = assets_path_from_exe() {
        if let Some(s) = read_to_string_if_exists(&p) { return s; }
    }

    // 4) Fallback to embedded compile-time asset
    include_str!("../assets/ppd.txt").to_string()
}

pub fn cmd_ppd() -> Result<i32> {
    let art = load_ppd_text();
    print!("{}", art);
    if !art.ends_with('\n') { println!(); }
    Ok(0)
}
