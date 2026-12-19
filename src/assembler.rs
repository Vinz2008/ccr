use std::{path::Path, process::Command};

pub(crate) fn assemble(path : &Path, out_path : &Path){
    let mut cmd = Command::new("as");
    cmd.arg("--64").arg(path).arg("-o").arg(out_path);
    cmd.spawn().unwrap().wait().unwrap();
}