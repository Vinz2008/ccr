use crate::{codegen::{CodegenError, context::CodegenContext, values::{Value, WriteVal}}, parser::SizeofArg, types::{FloatKind, IntegerType, Type}};

use std::fmt::Write as _;

pub(crate) fn emit_binary_instr(codegen_context : &mut CodegenContext, instruction : &str, to : &WriteVal, from : &Value, reg_type : AsmType){
    let instruction = instruction.to_owned();
    to.to_addressing_str(&mut codegen_context.value_buf, reg_type);
    write!(codegen_context.asm_buf, "\t{} {}, ", instruction, codegen_context.value_buf).unwrap();
    
    let from_reg_type = match instruction.as_ref() {
        "shl" | "sar" | "shr" => AsmType::Byte,
        _ => reg_type,
    };
    from.to_addressing_str(&mut codegen_context.value_buf, from_reg_type);
    
    writeln!(codegen_context.asm_buf, "{}", codegen_context.value_buf).unwrap();
}

pub(crate) fn emit_single_op_instr(codegen_context : &mut CodegenContext, instruction : &'static str, operand : Value, reg_type : AsmType){
    operand.to_addressing_str(&mut codegen_context.value_buf, reg_type);
    writeln!(&mut codegen_context.asm_buf, "\t{} {}", instruction, codegen_context.value_buf).unwrap();
}

// for single operand instructions
pub(crate) fn emit_single_op_instr_write(codegen_context : &mut CodegenContext, instruction : &'static str, operand : &WriteVal, reg_type : AsmType){
    operand.to_addressing_str(&mut codegen_context.value_buf, reg_type);
    writeln!(&mut codegen_context.asm_buf, "\t{} {}", instruction, codegen_context.value_buf).unwrap();
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum AsmType {
    Byte,
    Word,
    Dword,
    Qword,
    Single, // single precision : float
    Double,
}

pub(crate) fn emit_mov(codegen_context : &mut CodegenContext, to : &WriteVal, mut from : Value, reg_type : AsmType){
    // no need for mov from one reg to the same reg
    if let Some(write_val) = from.clone().as_write_val() && &write_val == to {
        return;
    }

    match (&from, to){
        (Value::Constant(0), WriteVal::IntReg(_)) => {
            let to_val = to.clone().into();
            emit_binary_instr(codegen_context, "xor", to, &to_val, reg_type);
            return;
        }
        _ => {}
    }

    if let Value::Constant(nb) = from && nb > i32::MAX as i64 && matches!(to, WriteVal::Mem(_)) {
        from = from.into_write_val(codegen_context).into();
    }
    // TODO : add case for movq depending of the from or the to ?
    let instruction = match reg_type {
        AsmType::Single => "movss",
        AsmType::Double => "movsd",
        _ => "mov",
    };
    emit_binary_instr(codegen_context, instruction, to, &from, reg_type);
}

pub(crate) struct TypeLayout {
    pub size : u32,
    pub align : u32,
}

fn type_layout_integer(integer_type : IntegerType) -> TypeLayout {
    let size = match integer_type {
        IntegerType::Char => 1,
        IntegerType::Short => 2,
        IntegerType::Int => 4,
        IntegerType::Long => 8,
    };
    TypeLayout { 
        size, 
        align: size, 
    }
}

fn type_layout_float(f : FloatKind) -> TypeLayout {
    let size = match f {
        FloatKind::Float => 4,
        FloatKind::Double => 8,
    };
    TypeLayout { 
        size, 
        align: size,
    }
}

pub(crate) fn type_layout(var_type : &Type) -> Result<TypeLayout, CodegenError> {
    let layout = match var_type {
        Type::Integer(_, integer_type) => type_layout_integer(*integer_type),
        Type::Float(f) => type_layout_float(*f),
        Type::Function(_) | Type::Ptr { .. } => TypeLayout { size: 8, align: 8 },
        Type::Void => return Err(CodegenError::SizeIncompleteType(Box::new(var_type.clone()))),
    };
    Ok(layout)
}

fn asm_type_from_type_integer(t : IntegerType) -> AsmType {
    match t {
        IntegerType::Char => AsmType::Byte,
        IntegerType::Short => AsmType::Word,
        IntegerType::Int => AsmType::Dword,
        IntegerType::Long => AsmType::Qword
    }
}

fn asm_type_from_type_float(f : FloatKind) -> AsmType {
    match f {
        FloatKind::Float => AsmType::Single,
        FloatKind::Double => AsmType::Double,
    }
}

pub(crate) fn asm_type_from_type(t : &Type) -> AsmType {
    match t {
        Type::Integer(_, i_t) => asm_type_from_type_integer(*i_t),
        Type::Float(f) => asm_type_from_type_float(*f),
        Type::Function(_) | Type::Ptr { .. } => AsmType::Qword,
        Type::Void => panic!("trying to use a incomplete type : {:?}", t),
    }
}

pub(crate) fn enter_label(codegen_context : &mut CodegenContext, label : &str){
    writeln!(codegen_context.asm_buf, "{}:", label).unwrap();
}

pub(crate) fn get_sizeof(codegen_context : &CodegenContext, sizeof_arg : &SizeofArg) -> Result<u32, CodegenError>{
    let type_size = match sizeof_arg {
        SizeofArg::Type(t) => type_layout(t)?.size,
        SizeofArg::Expr(e) => {
            type_layout(&e.get_type(&codegen_context.vars))?.size
        }
    };
    Ok(type_size)
}