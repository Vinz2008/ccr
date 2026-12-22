use crate::codegen::{AsmType, context::CodegenContext, emit_mov, regs::{FloatReg, IntReg}};
use std::fmt::Write as _;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Offset {
    Constant(i32),
    Label(Box<str>),
}

impl Offset {
    fn to_addressing_str(&self, s : &mut String){
        match self {
            Offset::Constant(off) => {
                let sign = if *off < 0 {
                    '-'
                } else {
                    '+'
                };
                write!(s, "{}{}", sign, off.abs()).unwrap();
            }
            Offset::Label(str) => {
                write!(s, "+{}", str).unwrap();
            }
        }
    }
}

// TODO : use a struct instead (a lot of combinations, see https://blog.yossarian.net/2020/06/13/How-x86_64-addresses-memory)
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum MemAddr {
    Offset {
        reg : IntReg,
        off : Offset,
    }
}

impl MemAddr {
    fn to_addressing_str(&self, s : &mut String, reg_type : AsmType){
        let prefix = match reg_type {
            AsmType::Byte => "byte ptr",
            AsmType::Word => "word ptr",
            AsmType::Dword | AsmType::Single => "dword ptr",
            AsmType::Qword | AsmType::Double => "qword ptr",
        };
        s.push_str(prefix);
        s.push(' ');
        match self {
            MemAddr::Offset { reg, off } => {
                write!(s, "[{}", reg.to_addressing_str(AsmType::Qword)).unwrap();
                off.to_addressing_str(s);
                write!(s, "]").unwrap();
            }
        }
    }
}

// TODO : do I need also the AsmType in the case of the regs (to differentiate returning a byte or a long from a codegen fun ?)

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum WriteVal {
    IntReg(IntReg),
    FloatReg(FloatReg),
    Mem(MemAddr),
}

impl WriteVal {
    pub(crate) fn to_addressing_str(&self, s : &mut String, reg_type : AsmType){
        s.clear();
        match self {
            WriteVal::IntReg(reg) => s.push_str(reg.to_addressing_str(reg_type)),
            WriteVal::FloatReg(reg) => s.push_str(reg.to_addressing_str()),
            WriteVal::Mem(mem_addr) => mem_addr.to_addressing_str(s, reg_type),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    IntReg(IntReg),
    FloatReg(FloatReg),
    Mem(MemAddr),
    Constant(i64),
}

impl Value {
    pub(crate) fn to_addressing_str(&self, s : &mut String, reg_type : AsmType){
        s.clear();
        match self {
            Value::Constant(nb) => write!(s, "{}", nb).unwrap(),
            Value::IntReg(reg) => WriteVal::IntReg(*reg).to_addressing_str(s, reg_type),
            Value::FloatReg(reg) => WriteVal::FloatReg(*reg).to_addressing_str(s, reg_type),
            Value::Mem(mem) => WriteVal::Mem(mem.clone()).to_addressing_str(s, reg_type),
        }
    }

    fn from_write_val(write_val : WriteVal) -> Value {
        match write_val {
            WriteVal::IntReg(reg) => Value::IntReg(reg),
            WriteVal::FloatReg(reg) => Value::FloatReg(reg),
            WriteVal::Mem(mem_addr) => Value::Mem(mem_addr),
        }
    }

    pub(crate) fn into_int_reg(self, codegen_context : &mut CodegenContext) -> Option<IntReg> {
        let reg = match self {
            Value::IntReg(reg) => reg,
            Value::FloatReg(_) => return None, // TODO : what should it do ?
            Value::Mem(_) | Value::Constant(_) => {
                let reg = codegen_context.next_int_reg()?;
                let write_val = WriteVal::IntReg(reg);
                emit_mov(codegen_context, &write_val, self, AsmType::Qword); // TODO : change the movtype ?
                reg
            }
        };
        Some(reg)
    }

    pub(crate) fn into_write_val(self, codegen_context : &mut CodegenContext) -> WriteVal {
        match self {
            Value::IntReg(reg) => WriteVal::IntReg(reg),
            Value::FloatReg(reg) => WriteVal::FloatReg(reg),
            Value::Mem(mem) => WriteVal::Mem(mem),
            Value::Constant(_) => {
                // TODO : spill to memory if no reg left
                WriteVal::IntReg(self.into_int_reg(codegen_context).unwrap())
            }
        }
    }

    pub(crate) fn as_write_val(self) -> Option<WriteVal> {
        let write_val = match self {
            Value::IntReg(reg) => WriteVal::IntReg(reg),
            Value::FloatReg(reg) => WriteVal::FloatReg(reg),
            Value::Mem(mem) => WriteVal::Mem(mem),
            Value::Constant(_) => return None,
        };
        Some(write_val)
    }
}

impl From<WriteVal> for Value {
    fn from(value: WriteVal) -> Self {
        Value::from_write_val(value)
    }
}