use std::{fs, path::{Path, PathBuf}, process::{Command, ExitStatus}};

use crate::assembler::assemble;

#[derive(Debug)]
pub(crate) enum LinkerError {
    ErrorStatus(ExitStatus),
}

struct TempFile {
    path : PathBuf,
}

impl TempFile {
    fn new(extension : &'static str) -> TempFile {
        TempFile { 
            path: format!("/tmp/{:x}.{}", getrandom::u64().unwrap(), extension).into(), 
        }
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub(crate) fn link(asm_path : &Path, exe_out_path : &Path) -> Result<(), LinkerError> {
    let temp_file = TempFile::new("o");
    assemble(asm_path, &temp_file.path);
    
    let mut cmd = Command::new("ld");
    cmd.arg("-m").arg("elf_x86_64")
        .arg("-z").arg("noexecstack")
        .arg("--dynamic-linker").arg("/lib64/ld-linux-x86-64.so.2")
        .arg("/usr/lib/crt1.o")
        .arg("/usr/lib/crti.o")
        .arg(&temp_file.path)
        .arg("-lc").arg("/usr/lib/crtn.o")
        .arg("-o").arg(exe_out_path);
    let status = cmd.spawn().unwrap().wait().unwrap();
    if !status.success(){
        return Err(LinkerError::ErrorStatus(status));
    }
    Ok(())
}