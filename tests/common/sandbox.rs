use crate::common::Workspace;
use std::os::unix::process::CommandExt;
use std::process::Command;

#[allow(dead_code)]
#[path = "../../src/sandbox.rs"]
mod profile;

pub fn isolated(w: &Workspace, program: &str) -> Command {
    let mut cmd = profile::isolated(w.dir.path(), program).unwrap();
    cmd.process_group(0);
    cmd
}
