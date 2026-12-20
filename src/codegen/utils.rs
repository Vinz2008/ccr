use crate::{codegen::{context::CodegenContext, regs::Reg, values::{MemAddr, Offset, Value, WriteVal}}, types::{IntegerType, Type}};

use std::fmt::Write as _;

pub(crate) fn emit_binary_instr(codegen_context : &mut CodegenContext, instruction : &str, to : &WriteVal, from : &Value, reg_type : AsmType){
    let mut instruction = instruction.to_owned();
    /*if matches!(to, WriteVal::Mem(_)) {
        instruction = match reg_type {
            AsmType::Qword => format!("{} qword ptr", instruction),
            AsmType::Dword => format!("{} dword ptr", instruction),
            AsmType::Word => format!("{} word ptr", instruction),
            AsmType::Byte => format!("{} byte ptr", instruction),
        }
    }*/
    to.to_addressing_str(&mut codegen_context.value_buf, reg_type);
    write!(codegen_context.asm_buf, "\t{} {}, ", instruction, codegen_context.value_buf).unwrap();
    from.to_addressing_str(&mut codegen_context.value_buf, reg_type);
    writeln!(codegen_context.asm_buf, "{}", codegen_context.value_buf).unwrap();
}

// for single operand instructions
pub(crate) fn emit_single_op_instr(codegen_context : &mut CodegenContext, instruction : &'static str, operand : &Value, reg_type : AsmType){
    operand.to_addressing_str(&mut codegen_context.value_buf, reg_type);
    writeln!(&mut codegen_context.asm_buf, "\t{} {}", instruction, codegen_context.value_buf).unwrap();
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum AsmType {
    Byte,
    Word,
    Dword,
    Qword,
}

pub(crate) fn emit_mov(codegen_context : &mut CodegenContext, to : &WriteVal, mut from : Value, reg_type : AsmType){
    // no need for mov from one reg to the same reg
    if let Some(write_val) = from.clone().as_write_val() && &write_val == to {
        return;
    }

    if let Value::Constant(nb) = from && nb > i32::MAX as i64 && matches!(to, WriteVal::Mem(_)) {
        from = from.into_write_val(codegen_context).into();
    }

    emit_binary_instr(codegen_context, "mov", to, &from, reg_type);
}

pub(crate) fn type_size_integer(integer_type : IntegerType) -> u32 {
    match integer_type {
        IntegerType::Char => 1,
        IntegerType::Short => 2,
        IntegerType::Int => 4,
        IntegerType::Long => 8,
    }
}

pub(crate) fn type_size(var_type : &Type) -> u32 {
    match var_type {
        Type::Integer(_, integer_type) => type_size_integer(*integer_type),
        Type::Function(_) | Type::Ptr { .. } => 8,
        Type::Void => panic!("trying to get size of incomplete type : {:?}", var_type), // TODO : better error handling
    }
}

pub(crate) fn asm_type_from_type_integer(t : IntegerType) -> AsmType{
    match t {
        IntegerType::Char => AsmType::Byte,
        IntegerType::Short => AsmType::Word,
        IntegerType::Int => AsmType::Dword,
        IntegerType::Long => AsmType::Qword
    }
}

pub(crate) fn asm_type_from_type(t : &Type) -> AsmType {
    match t {
        Type::Integer(_, i_t) => asm_type_from_type_integer(*i_t),
        Type::Function(_) | Type::Ptr { .. } => AsmType::Qword,
        Type::Void => panic!("trying to use a incomplete type : {:?}", t),
    }
}

pub(crate) fn mem_addr_from_stack_off(stack_offset : u32) -> MemAddr {
    MemAddr::Offset { reg: Reg::Rbp, off: Offset::Constant(-(stack_offset as i32)) }
}