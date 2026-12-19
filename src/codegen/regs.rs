use crate::codegen::utils::AsmType;

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(u8)]
pub(crate) enum Reg {
    Rax,
    Rbx,
    Rcx,
    Rdx,

    Rbp, // stack frame start
    Rsp, // return pointer
    Rip, // instruction pointer
    Rsi,
    Rdi,
    R8,
    R9,
    R10,
    R11,
    R12,
    R13,
    R14,
    R15,
    Count,
}

// TODO : maybe refactor the AsmType passed everywhere, to have the infos in the reg (need for it to become a struct)
impl Reg {
    pub(crate) fn to_addressing_str(self, reg_type : AsmType) -> &'static str {
        match self {
            Reg::Rax => match reg_type {
                AsmType::Qword => "rax",
                AsmType::Dword => "eax",
                AsmType::Word => "ax",
                AsmType::Byte => "al",
            },
            Reg::Rbx => match reg_type {
                AsmType::Qword => "rbx",
                AsmType::Dword => "ebx",
                AsmType::Word => "bx",
                AsmType::Byte => "bl",
            },
            Reg::Rcx => match reg_type {
                AsmType::Qword => "rcx",
                AsmType::Dword => "ecx",
                AsmType::Word => "cx",
                AsmType::Byte => "cl",
            },
            Reg::Rdx => match reg_type {
                AsmType::Qword => "rdx",
                AsmType::Dword => "edx",
                AsmType::Word => "dx",
                AsmType::Byte => "dl",
            },
            Reg::Rsi => match reg_type {
                AsmType::Qword => "rsi",
                AsmType::Dword => "esi",
                AsmType::Word => "si",
                AsmType::Byte => "sil",
            },
            Reg::Rdi => match reg_type {
                AsmType::Qword => "rdi",
                AsmType::Dword => "edi",
                AsmType::Word => "di",
                AsmType::Byte => "dil",
            }
            Reg::R8 => match reg_type {
                AsmType::Qword => "r8",
                AsmType::Dword => "r8d",
                AsmType::Word => "r8w",
                AsmType::Byte => "r8b",
            },
            Reg::R9 => match reg_type {
                AsmType::Qword => "r9",
                AsmType::Dword => "r9d",
                AsmType::Word => "r9w",
                AsmType::Byte => "r9b",
            },
            Reg::R10 => match reg_type {
                AsmType::Qword => "r10",
                AsmType::Dword => "r10d",
                AsmType::Word => "r10w",
                AsmType::Byte => "r10b",
            }
            Reg::R11 => match reg_type {
                AsmType::Qword => "r11",
                AsmType::Dword => "r11d",
                AsmType::Word => "r11w",
                AsmType::Byte => "r11b",
            }
            Reg::R12 => match reg_type {
                AsmType::Qword => "r12",
                AsmType::Dword => "r12d",
                AsmType::Word => "r12w",
                AsmType::Byte => "r12b",
            }
            Reg::R13 => match reg_type {
                AsmType::Qword => "r13",
                AsmType::Dword => "r13d",
                AsmType::Word => "r13w",
                AsmType::Byte => "r13b",
            }
            Reg::R14 => match reg_type {
                AsmType::Qword => "r14",
                AsmType::Dword => "r14d",
                AsmType::Word => "r14w",
                AsmType::Byte => "r14b"
            }
            Reg::R15 => match reg_type {
                AsmType::Qword => "r15",
                AsmType::Dword => "r15d",
                AsmType::Word => "r15w",
                AsmType::Byte => "r15b",
            }
            Reg::Rbp => match reg_type {
                AsmType::Qword => "rbp",
                AsmType::Dword => "ebp",
                AsmType::Word => "bp",
                AsmType::Byte => "bpl",
            }
            Reg::Rsp => match reg_type {
                AsmType::Qword => "rsp",
                AsmType::Dword => "esp",
                AsmType::Word => "sp",
                AsmType::Byte => "spl",
            }
            Reg::Rip => match reg_type {
                AsmType::Qword => "rip",
                _ => unreachable!(),
            }
            Reg::Count => unreachable!(),
        }
    }
}