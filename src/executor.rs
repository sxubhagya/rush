use crate::builtins;
use crate::types::{Builtin, CommandSpec, Redirection, TopLevel};
use anyhow::{bail, Context, Result};
use nix::unistd::{close, dup2, execvp, fork, pipe, ForkResult};
use nix::sys::wait::{waitpid, WaitStatus};
use nix::fcntl::{open, OFlag};
use nix::sys::stat::Mode;
use std::ffi::CString;
use std::os::fd::{IntoRawFd, RawFd};
use which::which;

fn to_cstring_vec(argv: &[String]) -> Result<Vec<CString>> {
    argv.iter()
        .map(|s| CString::new(s.as_str()).context("nul byte in argument"))
        .collect()
}

fn apply_redirs(redirs: &[Redirection]) -> Result<()> {
    for r in redirs {
        match r {
            Redirection::In(path) => {
                let fd = open(path, OFlag::O_RDONLY, Mode::empty())?;
                dup2(fd, 0)?; // stdin
                close(fd)?;
            }
            Redirection::Out(path) => {
                let fd = open(path, OFlag::O_CREAT | OFlag::O_WRONLY | OFlag::O_TRUNC, Mode::from_bits_truncate(0o644))?;
                dup2(fd, 1)?; // stdout
                close(fd)?;
            }
        }
    }
    Ok(())
}

fn run_external(cmd: &CommandSpec) -> Result<i32> {
    if cmd.argv.is_empty() { bail!("empty argv"); }
    let cargs = to_cstring_vec(&cmd.argv)?;
    let prog = cargs[0].clone();

    match unsafe { fork()? } {
        ForkResult::Child => {
            // redirections
            if let Err(e) = apply_redirs(&cmd.redirs) { eprintln!("rush: redirection failed: {}", e); std::process::exit(1); }
            // exec
            match execvp(&prog, &cargs) {
                Ok(_) => unreachable!(),
                Err(e) => {
                    // try nicer error
                    let name = &cmd.argv[0];
                    if which(name).is_err() {
                        eprintln!("rush: command not found: {}", name);
                    } else {
                        eprintln!("rush: exec failed: {}", e);
                    }
                    std::process::exit(127);
                }
            }
            unreachable!();
        }
        ForkResult::Parent { child } => {
            if cmd.is_background {
                // don't wait
                return Ok(0);
            }
            match waitpid(child, None)? {
                WaitStatus::Exited(_, code) => Ok(code as i32),
                WaitStatus::Signaled(_, _sig, _core) => Ok(128),
                _ => Ok(0),
            }
        }
    }
}

fn run_pipeline(cmds: &[CommandSpec], background: bool) -> Result<i32> {
    if cmds.is_empty() { return Ok(0); }
    let n = cmds.len();
    let mut fds: Vec<(RawFd, RawFd)> = Vec::new();
    for _ in 0..(n-1) {
        let (r, w) = pipe()?; // returns (OwnedFd, OwnedFd)
        fds.push((r.into_raw_fd(), w.into_raw_fd()));
    }

    let mut children = Vec::new();

    for (i, cmd) in cmds.iter().enumerate() {
        let cargs = to_cstring_vec(&cmd.argv)?;
        let prog = cargs[0].clone();
        let redirs = cmd.redirs.clone();

        match unsafe { fork()? } {
            ForkResult::Child => {
                // connect pipes
                if i > 0 {
                    let (r, _) = fds[i-1];
                    dup2(r, 0)?;
                }
                if i < n-1 {
                    let (_, w) = fds[i];
                    dup2(w, 1)?;
                }
                // close all pipe fds
                for (r, w) in &fds { let _ = close(*r); let _ = close(*w); }
                // redirs
                if let Err(e) = apply_redirs(&redirs) { eprintln!("rush: redirection failed: {}", e); std::process::exit(1); }
                // exec
                match execvp(&prog, &cargs) {
                    Ok(_) => unreachable!(),
                    Err(e) => { eprintln!("rush: exec failed: {}", e); std::process::exit(127); }
                }
                unreachable!();
            }
            ForkResult::Parent { child } => {
                children.push(child);
            }
        }
    }

    // parent closes pipes
    for (r, w) in fds { let _ = close(r); let _ = close(w); }

    if background { return Ok(0); }

    let mut last_status = 0;
    for ch in children {
        match waitpid(ch, None)? {
            WaitStatus::Exited(_, code) => last_status = code as i32,
            WaitStatus::Signaled(_, _sig, _core) => last_status = 128,
            _ => {}
        }
    }
    Ok(last_status)
}

pub fn execute(top: TopLevel) -> Result<i32> {
    match top {
        TopLevel::Builtin(b) => match b {
            Builtin::Cd(arg) => builtins::cmd_cd(arg),
            Builtin::Pwd => builtins::cmd_pwd(),
            Builtin::Exit(code) => builtins::cmd_exit(code),
            Builtin::Export(k, v) => builtins::cmd_export(k, v),
        },
        TopLevel::External(cmd) => run_external(&cmd),
        TopLevel::Pipeline(cmds, bg) => run_pipeline(&cmds, bg),
    }
}
