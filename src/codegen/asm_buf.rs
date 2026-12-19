use std::fmt::{self, Write as _};

pub(crate) struct AsmBuf {
    pub asm_out : String,
    pub current_fun : Option<String>,
}

const ASM_TEMPLATE : &str = "
    .intel_syntax noprefix
";


impl AsmBuf {
    pub(crate) fn new() -> AsmBuf {
        AsmBuf { 
            asm_out: String::from(ASM_TEMPLATE),
            current_fun: None,
        }
    }

    pub(crate) fn push_str(&mut self, s : &str){
        self.write_str(s).unwrap();
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        match self.current_fun.as_ref(){
            Some(current_fun) => current_fun.as_bytes(),
            None => self.asm_out.as_bytes(),
        }
    }
}

impl fmt::Write for AsmBuf {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        match self.current_fun.as_mut(){
            Some(current_fun) => current_fun.push_str(s),
            None => self.asm_out.push_str(s),
        }
        fmt::Result::Ok(())
    }
}