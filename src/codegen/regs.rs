use crate::codegen::utils::AsmType;

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(u8)]
pub(crate) enum IntReg {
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
impl IntReg {
    pub(crate) fn to_addressing_str(self, reg_type : AsmType) -> &'static str {
        match self {
            IntReg::Rax => match reg_type {
                AsmType::Qword => "rax",
                AsmType::Dword => "eax",
                AsmType::Word => "ax",
                AsmType::Byte => "al",
                AsmType::Single | AsmType::Double => unreachable!(), // TODO : just generate eax or rax depending of these ? (if needed for movq xmm0, rax)
            },
            IntReg::Rbx => match reg_type {
                AsmType::Qword => "rbx",
                AsmType::Dword => "ebx",
                AsmType::Word => "bx",
                AsmType::Byte => "bl",
                AsmType::Single | AsmType::Double => unreachable!(),
            },
            IntReg::Rcx => match reg_type {
                AsmType::Qword => "rcx",
                AsmType::Dword => "ecx",
                AsmType::Word => "cx",
                AsmType::Byte => "cl",
                AsmType::Single | AsmType::Double => unreachable!(),
            },
            IntReg::Rdx => match reg_type {
                AsmType::Qword => "rdx",
                AsmType::Dword => "edx",
                AsmType::Word => "dx",
                AsmType::Byte => "dl",
                AsmType::Single | AsmType::Double => unreachable!(),
            },
            IntReg::Rsi => match reg_type {
                AsmType::Qword => "rsi",
                AsmType::Dword => "esi",
                AsmType::Word => "si",
                AsmType::Byte => "sil",
                AsmType::Single | AsmType::Double => unreachable!(),
            },
            IntReg::Rdi => match reg_type {
                AsmType::Qword => "rdi",
                AsmType::Dword => "edi",
                AsmType::Word => "di",
                AsmType::Byte => "dil",
                AsmType::Single | AsmType::Double => unreachable!(),
            }
            IntReg::R8 => match reg_type {
                AsmType::Qword => "r8",
                AsmType::Dword => "r8d",
                AsmType::Word => "r8w",
                AsmType::Byte => "r8b",
                AsmType::Single | AsmType::Double => unreachable!(),
            },
            IntReg::R9 => match reg_type {
                AsmType::Qword => "r9",
                AsmType::Dword => "r9d",
                AsmType::Word => "r9w",
                AsmType::Byte => "r9b",
                AsmType::Single | AsmType::Double => unreachable!(),
            },
            IntReg::R10 => match reg_type {
                AsmType::Qword => "r10",
                AsmType::Dword => "r10d",
                AsmType::Word => "r10w",
                AsmType::Byte => "r10b",
                AsmType::Single | AsmType::Double => unreachable!(),
            }
            IntReg::R11 => match reg_type {
                AsmType::Qword => "r11",
                AsmType::Dword => "r11d",
                AsmType::Word => "r11w",
                AsmType::Byte => "r11b",
                AsmType::Single | AsmType::Double => unreachable!(),
            }
            IntReg::R12 => match reg_type {
                AsmType::Qword => "r12",
                AsmType::Dword => "r12d",
                AsmType::Word => "r12w",
                AsmType::Byte => "r12b",
                AsmType::Single | AsmType::Double => unreachable!(),
            }
            IntReg::R13 => match reg_type {
                AsmType::Qword => "r13",
                AsmType::Dword => "r13d",
                AsmType::Word => "r13w",
                AsmType::Byte => "r13b",
                AsmType::Single | AsmType::Double => unreachable!(),
            }
            IntReg::R14 => match reg_type {
                AsmType::Qword => "r14",
                AsmType::Dword => "r14d",
                AsmType::Word => "r14w",
                AsmType::Byte => "r14b",
                AsmType::Single | AsmType::Double => unreachable!(),
            }
            IntReg::R15 => match reg_type {
                AsmType::Qword => "r15",
                AsmType::Dword => "r15d",
                AsmType::Word => "r15w",
                AsmType::Byte => "r15b",
                AsmType::Single | AsmType::Double => unreachable!(),
            }
            IntReg::Rbp => match reg_type {
                AsmType::Qword => "rbp",
                AsmType::Dword => "ebp",
                AsmType::Word => "bp",
                AsmType::Byte => "bpl",
                AsmType::Single | AsmType::Double => unreachable!(),
            }
            IntReg::Rsp => match reg_type {
                AsmType::Qword => "rsp",
                AsmType::Dword => "esp",
                AsmType::Word => "sp",
                AsmType::Byte => "spl",
                AsmType::Single | AsmType::Double => unreachable!(),
            }
            IntReg::Rip => match reg_type {
                AsmType::Qword => "rip",
                _ => unreachable!(),
            }
            IntReg::Count => unreachable!(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(u8)]
pub(crate) enum FloatReg {
    Xmm0,
    Xmm1,
    Xmm2,
    Xmm3,
    Xmm4,
    Xmm5,
    Xmm6,
    Xmm7,
    Xmm8,
    Xmm9,
    Xmm10,
    Xmm11,
    Xmm12,
    Xmm13,
    Xmm14,
    Xmm15,
    Count,
}

impl FloatReg {
    pub(crate) fn to_addressing_str(self) -> &'static str {
        match self {
            FloatReg::Xmm0 => "xmm0",
            FloatReg::Xmm1 => "xmm1",
            FloatReg::Xmm2 => "xmm2",
            FloatReg::Xmm3 => "xmm3",
            FloatReg::Xmm4 => "xmm4",
            FloatReg::Xmm5 => "xmm5",
            FloatReg::Xmm6 => "xmm6",
            FloatReg::Xmm7 => "xmm7",
            FloatReg::Xmm8 => "xmm8",
            FloatReg::Xmm9 => "xmm9",
            FloatReg::Xmm10 => "xmm10",
            FloatReg::Xmm11 => "xmm11",
            FloatReg::Xmm12 => "xmm12",
            FloatReg::Xmm13 => "xmm13",
            FloatReg::Xmm14 => "xmm14",
            FloatReg::Xmm15 => "xmm15",
            FloatReg::Count => unreachable!(),
        }
    }
}