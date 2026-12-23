use std::process::{Command, Stdio};

pub fn isolated(root: &std::path::Path, program: &str) -> std::io::Result<Command> {
    let root = root.canonicalize()?;
    let mut cmd = Command::new("/usr/bin/sandbox-exec");
    cmd.arg("-D")
        .arg(format!("ROOT={}", root.display()))
        .args([
            "-p",
            r#"(version 1)(allow default)(deny file-read* file-write* (subpath (param "ROOT")))"#,
            program,
        ])
        .env_clear()
        .stdin(Stdio::null());
    for key in ["HOME", "PATH", "USER", "TMPDIR", "LANG"] {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    Ok(cmd)
}
