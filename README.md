# rush

A Unix-like command line shell written in Rust for CS-3810 (Design Practices in Computer Science).

Features:
- Prompt with current working directory (tilde-shortened)
- Built-ins: cd, pwd, exit, export
- External program execution with fork/exec
- Pipes (|) and I/O redirection (<, >)
- Command history via `rustyline`

Bonus ideas (not fully implemented):
- Tab completion for files/commands
- Background execution with `&`

## Build and run

If you have Rust installed:

```sh
cd rush
cargo run
```

If Cargo isn't available on this machine yet, you can still inspect the source. To install Rust, see https://rustup.rs.

## Notes
- Redirection for built-ins is not supported (common shell quirk but easy to extend).
- Minimal quoting support (single and double quotes) without escapes.
- Error messages aim to be clear and non-crashing.
