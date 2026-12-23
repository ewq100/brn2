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

// A stalled pipe or MCP socket can block the protocol loop. Supervise the
// process group independently, including Kiro's nc transport.
pub fn run<T>(
    cmd: &mut Command,
    cancel: &std::sync::atomic::AtomicBool,
    interact: impl FnOnce(&mut std::process::Child) -> Result<T, Box<dyn std::error::Error>>,
) -> Result<T, Box<dyn std::error::Error>> {
    use std::{
        os::unix::process::CommandExt,
        sync::{atomic::Ordering, mpsc},
        time::{Duration, Instant},
    };
    if cancel.load(Ordering::Acquire) {
        return Err("Turn cancelled".into());
    }
    let mut child = cmd
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let group = child.id();
    let stop_group = move || {
        let _ = Command::new("/bin/kill")
            .args(["-KILL", "--", &format!("-{group}")])
            .stderr(Stdio::null())
            .status();
    };
    std::thread::scope(|threads| {
        let (done, stop) = mpsc::channel::<()>();
        let watchdog = threads.spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(90);
            let reason = loop {
                if cancel.load(Ordering::Acquire) {
                    break Some("Turn cancelled");
                }
                if Instant::now() >= deadline {
                    break Some("Turn timed out");
                }
                if stop.recv_timeout(Duration::from_millis(25))
                    != Err(mpsc::RecvTimeoutError::Timeout)
                {
                    break None;
                }
            };
            if reason.is_some() {
                stop_group();
            }
            reason
        });
        let result = interact(&mut child);
        drop(done);
        let reason = watchdog.join().unwrap();
        if child.try_wait()?.is_none() {
            stop_group();
            child.wait()?;
        }
        match reason {
            Some(message) => Err(message.into()),
            None => result,
        }
    })
}
