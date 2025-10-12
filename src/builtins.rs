use anyhow::{bail, Result};
use std::{env, path::Path};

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
