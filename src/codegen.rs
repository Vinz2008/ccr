use std::{fmt::Write as _, fs::File, io::Write as _, mem, path::Path};

use rustc_hash::FxHashSet;

use crate::{codegen::{context::CodegenContext, function::{codegen_func_proto, codegen_function, codegen_function_call}, memory::{get_mem_addr_from_expr, mem_addr_from_stack_off}, regs::IntReg, utils::{AsmType, asm_type_from_type, emit_binary_instr, emit_mov, emit_single_op_instr, emit_single_op_instr_write, enter_label, get_sizeof}, values::{MemAddr, Offset, Value, WriteVal}}, lexer::Operator, optimizer::optimize_expr, parser::{BinaryOp, ExprAst, PostfixOp, SizeofArg, StatementAst, TopLevelAst}, types::{FloatKind, IntegerType, Sign, Type}};

pub(crate) use crate::codegen::{utils::type_layout, context::Vars};

// TODO : add a flag to add comments like "# start of codegen [AST NODE] [INFOS]"

mod asm_buf;
mod regs;
mod context;
mod values;
mod function;
mod utils;
mod memory;

#[derive(Debug)]
pub(crate) enum CodegenError {
    VarNotFound(Box<str>),
    LabelNotFound(Box<str>),
    VarAlreadyExists(Box<str>),
    WrongPlaceContinue,
    WrongPlaceBreak,
    GlobalVarInitInvalidExpr,
    ExpectedFunctionType(Box<Type>),
    SizeIncompleteType(Box<Type>),
    NotLvalue(Box<ExprAst>),
}

#[derive(Clone, Copy)]
enum VarStorage {
    StackOff(u32),
    GlobalVar,
    Function,
}

#[derive(Clone)]
pub(crate) struct Var {
    pub var_type: Type,
    storage : VarStorage
}

struct Scope {
    vars : FxHashSet<Box<str>>,
    old_stack_off : u32,
}

impl Scope {
    fn new(old_stack_off : u32) -> Scope {
        Scope { 
            vars: FxHashSet::default(),
            old_stack_off, 
        }
    }
}


fn codegen_number(nb : i128) -> Value {
    let nb : i64 = nb.try_into().unwrap();
    Value::Constant(nb)
}

fn generate_float_const(codegen_context : &mut CodegenContext, f : f64) -> String {
    codegen_context.floats_to_emit.push(f)
}

fn codegen_float_number(codegen_context : &mut CodegenContext, f : f64) -> Value {
    let new_reg = codegen_context.next_float_reg().unwrap();
    if f == 0.0 {
        // just use xorps because it zeros the whole 128 bits register, so does the same as xorpd 
        emit_binary_instr(codegen_context, "xorps", &WriteVal::FloatReg(new_reg), &Value::FloatReg(new_reg), AsmType::Double);
    } else {
        let float_label = generate_float_const(codegen_context, f);
        
        let float_mem = MemAddr::Offset { reg: IntReg::Rip, off: Offset::Label(float_label.into_boxed_str()) };
        emit_mov(codegen_context, &WriteVal::FloatReg(new_reg), Value::Mem(float_mem), AsmType::Double);
    }
    Value::FloatReg(new_reg)
}

fn char_to_u8(c : char) -> u8 {
    let mut buf = [0; char::MAX_LEN_UTF8];
    c.encode_utf8(&mut buf);
    buf[0]
}

fn codegen_char(c : char) -> Value {
    let c = char_to_u8(c);
    Value::Constant(c as i64)
}

fn codegen_assign(codegen_context : &mut CodegenContext, lhs : &ExprAst, rhs : &ExprAst, lvalue_type : &Type) -> Result<Value, CodegenError> {
    let mem_addr = get_mem_addr_from_expr(codegen_context, lhs)?;
    let rhs_type = rhs.get_type(&codegen_context.vars);
    let mut rhs = codegen_expr(codegen_context, rhs)?;
    rhs = codegen_cast(codegen_context, rhs, &rhs_type, lvalue_type)?;

    let asm_type = asm_type_from_type(lvalue_type);
    emit_mov(codegen_context, &WriteVal::Mem(mem_addr), rhs.clone(), asm_type);

    Ok(rhs)
}


// TODO : need to add implicit casts to a lot of places (when assigning vars, in the args of functions, binops etc)

// TODO : need to add the type conversions (for ex when adding a constant that has been put in a 64 bit reg and a 32 bit add with a var)

// TODO : make it more general and move it to another file

// TODO : use emit_binary_instr instead for these ?


fn codegen_cast_int_to_int(codegen_context : &mut CodegenContext, val : Value, from_sign : Sign, from : IntegerType, to_sign : Sign, to : IntegerType) -> Result<Value, CodegenError> {
    let from_type = Type::Integer(from_sign, from);
    let from_size = type_layout(&from_type)?.size;
    let to_type = Type::Integer(to_sign, to);
    let to_size = type_layout(&to_type)?.size;
    if to_size <= from_size {
        return Ok(val);
    }
    let instruction = match (from_size, to_size, from_sign){
        (4, 8, Sign::Signed) => "movsxd", // signed int -> signed/unsigned long
        (4, 8, Sign::Unsigned) => "mov", // unsigned int -> signed/unsigned long
        (_, _, Sign::Signed) => "movsx",
        (_, _, Sign::Unsigned) => "movzx",
    };

    let from_asm_type = asm_type_from_type(&from_type);
    let to_asm_type = asm_type_from_type(&to_type);

    let write_val = val.into_write_val(codegen_context);
    write_val.to_addressing_str(&mut codegen_context.value_buf, to_asm_type);
    write!(codegen_context.asm_buf, "\t{} {}, ", instruction, codegen_context.value_buf).unwrap();
    write_val.to_addressing_str(&mut codegen_context.value_buf, from_asm_type);
    writeln!(codegen_context.asm_buf, "{}", codegen_context.value_buf).unwrap();
    Ok(write_val.into())
}

fn codegen_cast_float_to_float(codegen_context : &mut CodegenContext, val : Value, from_kind : FloatKind, to_kind : FloatKind) -> Value {
    match (from_kind, to_kind){
        (FloatKind::Float, FloatKind::Double) =>{
            let write_val = val.into_write_val(codegen_context);
            write_val.to_addressing_str(&mut codegen_context.value_buf, AsmType::Double);
            write!(codegen_context.asm_buf, "\tcvtss2sd {}, ", codegen_context.value_buf).unwrap();
            write_val.to_addressing_str(&mut codegen_context.value_buf, AsmType::Single);
            writeln!(codegen_context.asm_buf, "{}", codegen_context.value_buf).unwrap();
            write_val.into()
        },
        (FloatKind::Double, FloatKind::Float) => {
            let write_val = val.into_write_val(codegen_context);
            write_val.to_addressing_str(&mut codegen_context.value_buf, AsmType::Single);
            write!(codegen_context.asm_buf, "\tcvtsd2ss {}, ", codegen_context.value_buf).unwrap();
            write_val.to_addressing_str(&mut codegen_context.value_buf, AsmType::Double);
            writeln!(codegen_context.asm_buf, "{}", codegen_context.value_buf).unwrap();
            write_val.into()
        },
        _ => val,
    }
}

fn codegen_cast(codegen_context : &mut CodegenContext, val : Value, from : &Type, to : &Type) -> Result<Value, CodegenError> {
    let val = match (from, to){
        (from, to) if from == to => val,
        (Type::Function(_), Type::Ptr(func)) if from == func.as_ref() => val,
        (Type::Integer(from_sign, from), Type::Integer(to_sign, to)) => {
            codegen_cast_int_to_int(codegen_context, val, *from_sign, *from, *to_sign, *to)?
        }
        (Type::Float(from_kind), Type::Float(to_kind)) => {
            codegen_cast_float_to_float(codegen_context, val, *from_kind, *to_kind)
        }
        (_, Type::Void) => VOID_PLACEHOLDER_VAL,
        _ => todo!("(from, to) : ({:?}, {:?})", from, to), // TODO : real error handling
    };
    Ok(val)
}

fn codegen_int_div(codegen_context : &mut CodegenContext, lhs_value : Value, rhs_value : Value, div_type : AsmType, sign : Sign, res_reg : IntReg, other_reg : IntReg) -> Value {
    // TODO : can I optimize this ?
    let should_save_other_reg = codegen_context.used_regs.used_int_regs[other_reg as usize] && !matches!(lhs_value, Value::IntReg(r) if r == other_reg) && !matches!(rhs_value, Value::IntReg(r) if r == other_reg);
    if should_save_other_reg {
        emit_single_op_instr(codegen_context, "push", Value::IntReg(other_reg), AsmType::Qword);
    }

    let should_save_res_reg = codegen_context.used_regs.used_int_regs[res_reg as usize] && !matches!(lhs_value, Value::IntReg(r) if r == res_reg) && !matches!(rhs_value, Value::IntReg(r) if r == res_reg);
    if should_save_res_reg {
        emit_single_op_instr(codegen_context, "push", Value::IntReg(res_reg), AsmType::Qword);
    }
    codegen_context.mark_int_reg_as_used(res_reg);
    codegen_context.mark_int_reg_as_used(other_reg);
    

    let is_division = res_reg == IntReg::Rax;
    match lhs_value {
        Value::IntReg(IntReg::Rax) if is_division => {},
        _ => {
            emit_mov(codegen_context, &WriteVal::IntReg(IntReg::Rax), lhs_value.clone(), div_type);
            if !matches!(lhs_value, Value::IntReg(IntReg::Rax) | Value::IntReg(IntReg::Rdx)){
                codegen_context.unused_value(lhs_value);
            }
        }
    }

    let instruction = match sign {
        Sign::Unsigned => {
            // make rdx all 0, doesn't need to do it use the qword type here, will entirely zero it with just dword, and make it a smaller instruction
            emit_binary_instr(codegen_context, "xor", &WriteVal::IntReg(IntReg::Rdx), &Value::IntReg(IntReg::Rdx), AsmType::Dword);
            "div"
        }
        Sign::Signed => {
            // sign extend to rdx
            let instr = match div_type {
                AsmType::Byte => "cbw",
                AsmType::Word => "cwd",
                AsmType::Dword => "cdq",
                AsmType::Qword => "cqo",
                AsmType::Single | AsmType::Double => unreachable!(),
            };
            writeln!(codegen_context.asm_buf, "\t{}", instr).unwrap();
            "idiv"
        }
    };
    
    let rhs_reg = rhs_value.into_int_reg(codegen_context).unwrap();
    writeln!(codegen_context.asm_buf, "\t{} {}", instruction, rhs_reg.to_addressing_str(div_type)).unwrap();
    codegen_context.unused_value(Value::IntReg(rhs_reg));

    let mut final_res_reg = res_reg;
    if should_save_res_reg {
        let new_res_reg = codegen_context.next_int_reg().unwrap();
        emit_mov(codegen_context, &WriteVal::IntReg(new_res_reg),  Value::IntReg(res_reg), div_type);
        final_res_reg = new_res_reg;
        emit_single_op_instr_write(codegen_context, "pop", &WriteVal::IntReg(res_reg), AsmType::Qword);
    }
    if should_save_other_reg{
        emit_single_op_instr_write(codegen_context, "pop", &WriteVal::IntReg(other_reg), AsmType::Qword);
    }
    codegen_context.used_regs.used_int_regs[res_reg as usize] = should_save_res_reg;
    codegen_context.used_regs.used_int_regs[other_reg as usize] = should_save_other_reg;
    codegen_context.used_regs.used_int_regs[final_res_reg as usize] = true;
    Value::IntReg(final_res_reg)
}

fn codegen_logical_and(codegen_context : &mut CodegenContext, lhs : Value, rhs : &ExprAst) -> Result<Value, CodegenError> {
    let output_reg = codegen_context.next_int_reg().unwrap();

    // TODO : add comments like in if, for, while to make the labels clear

    let after_label = codegen_context.next_label_str();
    let false_label = codegen_context.next_label_str();

    // TODO : add a function for cmp that doesn't need a write val for the left arg
    let lhs_write_val = lhs.into_write_val(codegen_context);
    emit_binary_instr(codegen_context, "cmp", &lhs_write_val, &Value::Constant(0), AsmType::Dword);  
    writeln!(codegen_context.asm_buf, "\tje {}", false_label).unwrap();

    let rhs = codegen_expr(codegen_context, rhs)?;
    let rhs_write_val = rhs.into_write_val(codegen_context);
    emit_binary_instr(codegen_context, "cmp", &rhs_write_val, &Value::Constant(0), AsmType::Dword);
    writeln!(codegen_context.asm_buf, "\tje {}", false_label).unwrap();


    emit_mov(codegen_context, &WriteVal::IntReg(output_reg), Value::Constant(1), AsmType::Dword);
    writeln!(codegen_context.asm_buf, "\tjmp {}", after_label).unwrap();

    enter_label(codegen_context, &false_label);
    emit_mov(codegen_context, &WriteVal::IntReg(output_reg), Value::Constant(0), AsmType::Dword);

    enter_label(codegen_context, &after_label);
    
    Ok(Value::IntReg(output_reg))
}

fn codegen_logical_or(codegen_context : &mut CodegenContext, lhs : Value, rhs : &ExprAst) -> Result<Value, CodegenError> {
    let output_reg = codegen_context.next_int_reg().unwrap();

    // TODO : add comments like in if, for, while to make the labels clear

    let after_label = codegen_context.next_label_str();
    let true_label = codegen_context.next_label_str();
    let false_label = codegen_context.next_label_str();

    // TODO : add a function for cmp that doesn't need a write val for the left arg
    let lhs_write_val = lhs.into_write_val(codegen_context);
    emit_binary_instr(codegen_context, "cmp", &lhs_write_val, &Value::Constant(0), AsmType::Dword);  
    writeln!(codegen_context.asm_buf, "\tjne {}", true_label).unwrap();

    let rhs = codegen_expr(codegen_context, rhs)?;
    let rhs_write_val = rhs.into_write_val(codegen_context);
    emit_binary_instr(codegen_context, "cmp", &rhs_write_val, &Value::Constant(0), AsmType::Dword);
    writeln!(codegen_context.asm_buf, "\tje {}", false_label).unwrap();

    enter_label(codegen_context, &true_label);
    emit_mov(codegen_context, &WriteVal::IntReg(output_reg), Value::Constant(1), AsmType::Dword);
    writeln!(codegen_context.asm_buf, "\tjmp {}", after_label).unwrap();

    enter_label(codegen_context, &false_label);
    emit_mov(codegen_context, &WriteVal::IntReg(output_reg), Value::Constant(0), AsmType::Dword);

    enter_label(codegen_context, &after_label);
    
    Ok(Value::IntReg(output_reg))
}

fn codegen_logical_op(codegen_context : &mut CodegenContext, lhs : &ExprAst, op : BinaryOp, rhs : &ExprAst) -> Result<Value, CodegenError>{
    let lhs = codegen_expr(codegen_context, lhs)?;
    match op {
        BinaryOp::LogicalAnd => codegen_logical_and(codegen_context, lhs, rhs),
        BinaryOp::LogicalOr => codegen_logical_or(codegen_context, lhs, rhs),
        _ => unreachable!(),
    }
}

fn is_op_commutative(op : BinaryOp) -> bool {
    match op {
        BinaryOp::Plus | BinaryOp::Mult | BinaryOp::Cmp | BinaryOp::NotEq | 
        BinaryOp::BitwiseAnd | BinaryOp::BitwiseOr | BinaryOp::BitwiseXor 
        | BinaryOp::LogicalAnd | BinaryOp::LogicalOr => true,
        BinaryOp::Minus | BinaryOp::Div | BinaryOp::Rem | BinaryOp::Equal 
        | BinaryOp::Lower | BinaryOp::LowerEqual | BinaryOp::Upper | BinaryOp::UpperEqual
        | BinaryOp::LeftShift | BinaryOp::RightShift => false,
    }
}

fn codegen_float_cmp(codegen_context : &mut CodegenContext, lhs_value : Value, op : BinaryOp, rhs_value : Value, reg_type : AsmType) -> Result<Value, CodegenError>{
    let cmp_instr = match reg_type {
        AsmType::Double => "ucomisd",
        AsmType::Single => "ucomiss",
        _ => unreachable!()
    };
    // TODO : make this to not need to make write the lhs
    let zero_reg = codegen_context.next_int_reg().unwrap();
    emit_mov(codegen_context, &WriteVal::IntReg(zero_reg), Value::Constant(0), AsmType::Dword);

    let res_reg = codegen_context.next_int_reg().unwrap();
    emit_mov(codegen_context, &WriteVal::IntReg(res_reg), Value::Constant(0), AsmType::Dword);

    let lhs_write = lhs_value.into_write_val(codegen_context);
    emit_binary_instr(codegen_context, cmp_instr, &lhs_write, &rhs_value, reg_type);

    // checks if Nan with the setnp, which makes the res 1 only if neither args are NaN
    emit_single_op_instr_write(codegen_context, "setnp", &WriteVal::IntReg(res_reg), AsmType::Byte);


    // TODO : handle !=, <, >, <=, >=
    match op {
        BinaryOp::Cmp => {}
        _ => todo!()
    }
    
    // if not equal, put zero into the res
    emit_binary_instr(codegen_context, "cmovne", &WriteVal::IntReg(res_reg), &Value::IntReg(zero_reg), AsmType::Dword);

    codegen_context.unused_value(Value::IntReg(zero_reg));
    Ok(Value::IntReg(res_reg))
}

// TODO : split those big functions into smaller functions
fn codegen_binop(codegen_context : &mut CodegenContext, lhs : &ExprAst, op : BinaryOp, rhs : &ExprAst, expr_type : &Type) -> Result<Value, CodegenError> {
    if op == BinaryOp::Equal {
        return codegen_assign(codegen_context, lhs, rhs, expr_type);
    }

    if matches!(op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr){
        return codegen_logical_op(codegen_context, lhs, op, rhs);
    }

    let lhs_type = lhs.get_type(&codegen_context.vars);
    let rhs_type = rhs.get_type(&codegen_context.vars);
    let mut lhs_val = codegen_expr(codegen_context, lhs)?;
    let mut rhs_val = codegen_expr(codegen_context, rhs)?;
    match (&lhs_val, &rhs_val){
        // TODO : add also mem
        (Value::Constant(_), Value::IntReg(_)) if is_op_commutative(op) => {
            mem::swap(&mut lhs_val, &mut rhs_val);
        }
        _ => {}
    }

    if let Value::Constant(nb) = rhs_val && nb > i32::MAX as i64 {
        // need this for if the immediate is bigger than 32 bits
        rhs_val = rhs_val.into_write_val(codegen_context).into();
    }

    match (op, expr_type) {
        (BinaryOp::Plus | BinaryOp::Minus | BinaryOp::Mult | BinaryOp::Div, &Type::Integer(_, _)) => {
            // TODO : instead of using just the lhs, use the biggest size of the two
            let lhs_integer_type = match lhs_type {
                Type::Integer(_, int_type) => int_type,
                _ => unreachable!(),
            };
            if matches!(lhs_integer_type, IntegerType::Char | IntegerType::Short) {
                let int_type = Type::Integer(Sign::Signed, IntegerType::Int);
                lhs_val = codegen_cast(codegen_context, lhs_val, &lhs_type, &int_type)?;
                rhs_val = codegen_cast(codegen_context, rhs_val, &rhs_type, &int_type)?;
            }
        }
        _ => {}
    }

    // TODO : if types smaller than int (short or char), add a cast on the value to make them bigger (with movsx or movzx depending of signed or not)

    let mut reg_type = asm_type_from_type(expr_type);
    match op {
        BinaryOp::Cmp | BinaryOp::NotEq | BinaryOp::Lower
        | BinaryOp::LowerEqual | BinaryOp::Upper | BinaryOp::UpperEqual => {
            reg_type = asm_type_from_type(&lhs_type)
        },
        _ => {}
    }

    if matches!(reg_type, AsmType::Single | AsmType::Double) {
        match (lhs_type, &mut lhs_val, rhs_type, &mut rhs_val) {
            (Type::Float(FloatKind::Float), float_val, Type::Float(FloatKind::Double), _)
            | (Type::Float(FloatKind::Double), _, Type::Float(FloatKind::Float), float_val) => {
                *float_val = codegen_cast(codegen_context, float_val.clone(), &Type::Float(FloatKind::Float), &Type::Float(FloatKind::Double))?;
                reg_type = AsmType::Double;
            },
            (lhs_type, _, rhs_type, _) if lhs_type == rhs_type => {},
            _ => unreachable!(),
        }
        if matches!(op, BinaryOp::Cmp | BinaryOp::NotEq | BinaryOp::Lower | BinaryOp::Upper | BinaryOp::LowerEqual | BinaryOp::UpperEqual){
            return codegen_float_cmp(codegen_context, lhs_val, op, rhs_val, reg_type);
        }
    }

    if matches!(op, BinaryOp::Div | BinaryOp::Rem) && !matches!(reg_type, AsmType::Single | AsmType::Double) {
        let (sign, _) = expr_type.as_integer_type().expect("expected an integer type"); // TODO : better error handling
        let (res_reg, other_reg) = match op {
            BinaryOp::Div => (IntReg::Rax, IntReg::Rdx),
            BinaryOp::Rem => (IntReg::Rdx, IntReg::Rax), 
            _ => unreachable!(),
        };
        return Ok(codegen_int_div(codegen_context, lhs_val, rhs_val, reg_type, sign, res_reg, other_reg));
    }

    if matches!(op, BinaryOp::LeftShift | BinaryOp::RightShift) && !matches!(rhs_val, Value::Constant(_)) {
        emit_mov(codegen_context, &WriteVal::IntReg(IntReg::Rcx), rhs_val.clone(), AsmType::Dword);
        rhs_val = Value::IntReg(IntReg::Rcx);
    }

    let mut res_write_val = lhs_val.into_write_val(codegen_context);
    let instruction = match (op, reg_type) {
        (BinaryOp::Plus, AsmType::Single) => "addss",
        (BinaryOp::Plus, AsmType::Double) => "addsd",
        (BinaryOp::Plus, _) => "add",
        (BinaryOp::Minus, AsmType::Single) => "subss",
        (BinaryOp::Minus, AsmType::Double) => "subsd",
        (BinaryOp::Minus, _) => "sub",
        (BinaryOp::Mult, AsmType::Single) => "mulss",
        (BinaryOp::Mult, AsmType::Double) => "mulsd",
        (BinaryOp::Mult, _) => {
            let sign = match expr_type {
                Type::Integer(sign, _) => *sign,
                _ => unreachable!(),
            };
            match sign {
                Sign::Signed => "imul",
                Sign::Unsigned => "mul",
            }
        },
        (BinaryOp::Div, AsmType::Single) => "divss",
        (BinaryOp::Div, AsmType::Double) => "divsd",
        (BinaryOp::Cmp | BinaryOp::NotEq | BinaryOp::Lower | BinaryOp::Upper | BinaryOp::LowerEqual | BinaryOp::UpperEqual, _) => "cmp",
        (BinaryOp::BitwiseAnd, _) => "and",
        (BinaryOp::BitwiseOr, _) => "or",
        (BinaryOp::BitwiseXor, _) => "xor",
        (BinaryOp::LeftShift, _) => "shl",
        (BinaryOp::RightShift, _) => {
            let sign = match expr_type {
                Type::Integer(sign, _) => *sign,
                _ => unreachable!(),
            };
            match sign {
                Sign::Signed => "sar",
                Sign::Unsigned => "shr",
            }
            
        },
        (BinaryOp::Equal | BinaryOp::Div | BinaryOp::Rem | BinaryOp::LogicalAnd | BinaryOp::LogicalOr, _) => unreachable!(),
    };

    emit_binary_instr(codegen_context, instruction, &res_write_val, &rhs_val, reg_type);
    
    // TODO : need to change the comparisons depending if signed or not (currently is signed)
    // TODO : improve this code, so that when it is directly in a if condition, directly produce the jump (have a codegen_cond to call in if, while, etc)
    let char_type = Type::Integer(Sign::Signed, IntegerType::Char);
    let int_type = Type::Integer(Sign::Signed, IntegerType::Int);
    match op {
        BinaryOp::Cmp => {
            emit_single_op_instr_write(codegen_context, "sete", &res_write_val, AsmType::Byte);
            res_write_val = codegen_cast(codegen_context, res_write_val.into(), &char_type, &int_type)?.into_write_val(codegen_context);
        },
        BinaryOp::Lower => {
            emit_single_op_instr_write(codegen_context, "setl", &res_write_val, AsmType::Byte);
            res_write_val = codegen_cast(codegen_context, res_write_val.into(), &char_type, &int_type)?.into_write_val(codegen_context);
        }
        BinaryOp::Upper => {
            emit_single_op_instr_write(codegen_context, "setg", &res_write_val, AsmType::Byte);
            res_write_val = codegen_cast(codegen_context, res_write_val.into(), &char_type, &int_type)?.into_write_val(codegen_context);
        }
        BinaryOp::LowerEqual => {
            emit_single_op_instr_write(codegen_context, "setle", &res_write_val, AsmType::Byte);
            res_write_val = codegen_cast(codegen_context, res_write_val.into(), &char_type, &int_type)?.into_write_val(codegen_context);
        }
        BinaryOp::UpperEqual => {
            emit_single_op_instr_write(codegen_context, "setge", &res_write_val, AsmType::Byte);
            res_write_val = codegen_cast(codegen_context, res_write_val.into(), &char_type, &int_type)?.into_write_val(codegen_context);
        }
        _ => {},
    }

    codegen_context.unused_value(rhs_val);

    Ok(res_write_val.into())
}

fn codegen_neg_float(codegen_context : &mut CodegenContext, val : WriteVal, reg_type : AsmType) -> Value {
    let mask_reg = codegen_context.next_float_reg().unwrap();
    let (instruction, mask_name) = match reg_type {
        AsmType::Single => {
            codegen_context.need_neg_mask_float = true;
            ("xorps", CodegenContext::NEG_MASK_FLOAT_NAME)
        },
        AsmType::Double => {
            codegen_context.need_neg_mask_double = true;
            ("xorpd", CodegenContext::NEG_MASK_DOUBLE_NAME)
        },
        _ => unreachable!()
    };
    let mask_mem = MemAddr::Offset { reg: IntReg::Rip, off: Offset::Label(Box::from(mask_name)) };
    emit_mov(codegen_context, &WriteVal::FloatReg(mask_reg), Value::Mem(mask_mem), reg_type);
    emit_binary_instr(codegen_context, instruction, &val, &Value::FloatReg(mask_reg), reg_type);
    val.into()
}

fn codegen_prefix(codegen_context : &mut CodegenContext, op : Operator, val : &ExprAst, expr_type : &Type) -> Result<Value, CodegenError> {
    match (op, val){
        (Operator::Minus, &ExprAst::Number(nb)) => {
            let nb : i64 = (-nb).try_into().unwrap();
            return Ok(Value::Constant(nb));
        }
        _ => {}
    }

    let reg_type = asm_type_from_type(expr_type);

    let val = match op {
        Operator::Minus => {
            let write_val = codegen_expr(codegen_context, val)?.into_write_val(codegen_context);
            let instruction = match reg_type {
                AsmType::Single | AsmType::Double => return Ok(codegen_neg_float(codegen_context, write_val, reg_type)),
                _ => "neg",
            };
            emit_single_op_instr_write(codegen_context, instruction, &write_val, reg_type);
            write_val.into()
        }
        Operator::BitwiseNot => {
            let write_val = codegen_expr(codegen_context, val)?.into_write_val(codegen_context);
            emit_single_op_instr_write(codegen_context, "not", &write_val, reg_type);
            write_val.into()
        }
        Operator::Not => {
            let res_reg = codegen_context.next_int_reg().unwrap();
            emit_mov(codegen_context, &WriteVal::IntReg(res_reg), Value::Constant(0), AsmType::Dword);
            let val = codegen_expr(codegen_context, val)?;
            let write_val = val.clone().into_write_val(codegen_context);
            // compare to 0
            emit_binary_instr(codegen_context, "test", &write_val, &val, reg_type);
            emit_single_op_instr_write(codegen_context, "sete", &WriteVal::IntReg(res_reg), AsmType::Byte);
            Value::IntReg(res_reg)
        }
        Operator::PlusPlus => {
            let mem_addr = get_mem_addr_from_expr(codegen_context, val)?;
            let reg = codegen_context.next_int_reg().unwrap();
            emit_mov(codegen_context, &WriteVal::IntReg(reg), Value::Mem(mem_addr.clone()), reg_type);
            emit_binary_instr(codegen_context, "add", &WriteVal::IntReg(reg), &Value::Constant(1), reg_type);
            emit_mov(codegen_context, &WriteVal::Mem(mem_addr), Value::IntReg(reg), reg_type);
            Value::IntReg(reg)
        }
        Operator::MinusMinus => {
            let mem_addr = get_mem_addr_from_expr(codegen_context, val)?;
            let reg = codegen_context.next_int_reg().unwrap();
            emit_mov(codegen_context, &WriteVal::IntReg(reg), Value::Mem(mem_addr.clone()), reg_type);
            emit_binary_instr(codegen_context, "sub", &WriteVal::IntReg(reg), &Value::Constant(1), reg_type);
            emit_mov(codegen_context, &WriteVal::Mem(mem_addr), Value::IntReg(reg), reg_type);
            Value::IntReg(reg)
        }
        _ => unreachable!(), 
    };
    Ok(val)
}

fn codegen_postfix(codegen_context : &mut CodegenContext, val : &ExprAst, op : PostfixOp, expr_type : &Type) -> Result<Value, CodegenError> {
    let mem_addr = get_mem_addr_from_expr(codegen_context, val)?;
    let asm_type = asm_type_from_type(expr_type);

    let val = match op {
        PostfixOp::PlusPlus => {
            let reg = codegen_context.next_int_reg().unwrap();
            emit_mov(codegen_context, &WriteVal::IntReg(reg), Value::Mem(mem_addr.clone()), asm_type);
            emit_binary_instr(codegen_context, "add", &WriteVal::Mem(mem_addr), &Value::Constant(1), asm_type);
            Value::IntReg(reg)
        }
        PostfixOp::MinusMinus => {
            let reg = codegen_context.next_int_reg().unwrap();
            emit_mov(codegen_context, &WriteVal::IntReg(reg), Value::Mem(mem_addr.clone()), asm_type);
            emit_binary_instr(codegen_context, "sub", &WriteVal::Mem(mem_addr), &Value::Constant(1), asm_type);
            Value::IntReg(reg)
        }
    };
    Ok(val)
}

fn codegen_var_use(codegen_context : &mut CodegenContext, var_name : &str) -> Result<Value, CodegenError> {
    match var_name {
        "__func__" | "__PRETTY_FUNCTION__" => {
            let str = codegen_context.current_fun_name.as_ref().unwrap().clone();
            return Ok(codegen_string(codegen_context, str.as_ref()));
        },
        _ => {},
    }
    
    
    
    let var = codegen_context.get_var(var_name)?.clone();
    let var_type = &var.var_type;
    let write_val = match var_type {
        Type::Integer(_, _) | Type::Ptr(_) | Type::Function(_) => {
            let reg = codegen_context.next_int_reg().unwrap();
            WriteVal::IntReg(reg)
        },
        Type::Float(_) => {
            let reg = codegen_context.next_float_reg().unwrap();
            WriteVal::FloatReg(reg)
        },
        Type::Void => unreachable!(),
    };
    let mov_type = asm_type_from_type(var_type);
    match var.storage {
        VarStorage::StackOff(stack_offset) => {
            emit_mov(codegen_context, &write_val, Value::Mem(mem_addr_from_stack_off(stack_offset)), mov_type);
        },
        VarStorage::GlobalVar => {
            let mem_addr = MemAddr::Offset { 
                reg: IntReg::Rip, 
                off: Offset::Label(Box::from(var_name)) 
            };
            emit_mov(codegen_context, &write_val, Value::Mem(mem_addr), mov_type);
        }
        VarStorage::Function => {
            // static functions
            write_val.to_addressing_str(&mut codegen_context.value_buf, AsmType::Qword);
            writeln!(codegen_context.asm_buf, "\tlea {}, [rip+{}]", codegen_context.value_buf, var_name).unwrap();
        }
    }
    
    Ok(write_val.into())
}

// returns label str
fn generate_string_const(codegen_context : &mut CodegenContext, str : &str) -> String {
    let mut unescaped_str = String::with_capacity(str.len());
    for c in str.chars(){
        match c {
            '\n' => unescaped_str.push_str("\\n"),
            '\t' => unescaped_str.push_str("\\t"),
            '\r' => unescaped_str.push_str("\\r"),
            // TODO escape others, see lex_char_inner
            _ => unescaped_str.push(c),
        }
    }

    codegen_context.strs_to_emit.push(Box::from(unescaped_str.as_str()))
}

fn codegen_string(codegen_context : &mut CodegenContext, str : &str) -> Value {
    let label_str = generate_string_const(codegen_context, str);
    let new_reg = codegen_context.next_int_reg().unwrap();
    let str_mem = MemAddr::Offset { reg: IntReg::Rip, off: Offset::Label(label_str.into_boxed_str()) };
    emit_binary_instr(codegen_context, "lea", &WriteVal::IntReg(new_reg), &Value::Mem(str_mem), AsmType::Qword);
    Value::IntReg(new_reg)
}

fn codegen_sizeof(codegen_context : &CodegenContext, sizeof_arg : &SizeofArg) -> Result<Value, CodegenError> {
    let type_size = get_sizeof(codegen_context, sizeof_arg)?;
    Ok(Value::Constant(type_size as i64))
}

const VOID_PLACEHOLDER_VAL : Value = Value::Constant(0); // if return void, return placeholder val, and it will never be used, so it can be anything

fn codegen_ternary(codegen_context : &mut CodegenContext, cond : &ExprAst, if_res : &ExprAst, else_res : &ExprAst, ret_type : &Type) -> Result<Value, CodegenError> {
    
    // TODO : improve this after adding other types (structs, etc)
    let res_write_val_and_type = match ret_type {
        Type::Float(_) => {
            let float_reg = WriteVal::FloatReg(codegen_context.next_float_reg().unwrap());
            let ret_asm_type = asm_type_from_type(ret_type);
            Some((float_reg, ret_asm_type))
        },
        // TODO : with patterns like this, do "t if t.is_int_like()" do instead
        Type::Integer(_, _) | Type::Ptr(_) | Type::Function(_) => {
            let int_reg = WriteVal::IntReg(codegen_context.next_int_reg().unwrap());
            let ret_asm_type = asm_type_from_type(ret_type);
            Some((int_reg, ret_asm_type))
        },
        Type::Void => None,
    };

    let condition_val = codegen_expr(codegen_context, cond)?;

    let condition_write_val = condition_val.clone().into_write_val(codegen_context);
    emit_binary_instr(codegen_context, "test", &condition_write_val, &condition_val, AsmType::Dword);
    
    let ternary_idx = codegen_context.next_idx();
    let else_label = codegen_context.next_label_str();
    writeln!(codegen_context.asm_buf, "\tjz {}", else_label).unwrap();
    writeln!(codegen_context.asm_buf, "# ternary body {}", ternary_idx).unwrap();
    let if_res = codegen_expr(codegen_context, if_res)?;

    if let Some((res_write_val, ret_asm_type)) = &res_write_val_and_type {
        emit_mov(codegen_context, res_write_val, if_res, *ret_asm_type);
    }
            
    let end_label = codegen_context.next_label_str();
    writeln!(codegen_context.asm_buf, "\tjmp {}", end_label).unwrap();
            
    writeln!(codegen_context.asm_buf, "# ternary else body {}", ternary_idx).unwrap();
    enter_label(codegen_context, &else_label);

    let else_res = codegen_expr(codegen_context, else_res)?;

    if let Some((res_write_val, ret_asm_type)) = &res_write_val_and_type {
        emit_mov(codegen_context, res_write_val, else_res, *ret_asm_type);
    }

    writeln!(codegen_context.asm_buf, "# after ternary {}", ternary_idx).unwrap();
    enter_label(codegen_context, &end_label);
    codegen_context.unused_value(condition_val);

    let res_val = match res_write_val_and_type {
        Some((res_write_val, _)) => res_write_val.into(),
        None => VOID_PLACEHOLDER_VAL,
    };
    Ok(res_val)
}

fn codegen_expr(codegen_context : &mut CodegenContext, ast : &ExprAst) -> Result<Value, CodegenError> {
    let v = match ast {
        ExprAst::Number(nb) => codegen_number(*nb),
        ExprAst::Float(f) => codegen_float_number(codegen_context, *f),
        ExprAst::Char(c) => codegen_char(*c),
        ExprAst::Sizeof(sizeof_arg) => codegen_sizeof(codegen_context, sizeof_arg)?,
        ExprAst::VarUse(var_name) => codegen_var_use(codegen_context, var_name)?,
        ExprAst::BinOp { lhs, op, rhs } => {
            let expr_type = ast.get_type(&codegen_context.vars);
            codegen_binop(codegen_context, lhs.as_ref(), *op, rhs.as_ref(), &expr_type)?
        },
        ExprAst::PrefixOp { op, val } => {
            let expr_type = ast.get_type(&codegen_context.vars);
            codegen_prefix(codegen_context, *op, val.as_ref(), &expr_type)?
        }
        ExprAst::PostfixOp { val, op } => {
            let expr_type = ast.get_type(&codegen_context.vars);
            codegen_postfix(codegen_context, val, *op, &expr_type)?
        }
        ExprAst::Ternary { cond, if_res, else_res } => {
            let expr_type = ast.get_type(&codegen_context.vars);
            codegen_ternary(codegen_context, cond, if_res, else_res, &expr_type)?
        }
        ExprAst::Cast { cast_type, expr } => {
            let from_type = expr.get_type(&codegen_context.vars);
            let val = codegen_expr(codegen_context, expr)?;
            codegen_cast(codegen_context, val, &from_type, cast_type)?
        }
        ExprAst::FunctionCall { fun, args } => {
            codegen_function_call(codegen_context, fun.as_ref(), args)?
        }
        ExprAst::String(str) => codegen_string(codegen_context, str),
    };
    Ok(v)
}

const RET_LABEL_PREFIX : &str = ".Lret";

fn codegen_return(codegen_context : &mut CodegenContext, val : &ExprAst) -> Result<(), CodegenError> {
    let val = codegen_expr(codegen_context, val)?;
    let mov_type = asm_type_from_type(&codegen_context.current_fun_return_type);
    emit_mov(codegen_context, &WriteVal::IntReg(IntReg::Rax), val.clone(), mov_type);
    writeln!(codegen_context.asm_buf, "\tjmp {}_{}", RET_LABEL_PREFIX, codegen_context.current_fun_name.as_ref().unwrap()).unwrap();
    codegen_context.unused_value(val);
    Ok(())
}

fn codegen_var_decl(codegen_context : &mut CodegenContext, name : &str, var_type : &Type, init : Option<&ExprAst>) -> Result<(), CodegenError> {
    // TODO : add real scopes support (to reuse stack vars)
    
    let type_layout = type_layout(var_type)?;
    let stack_offset = codegen_context.get_var_stack_offset(type_layout);
    codegen_context.add_local_var(Box::from(name), Var { 
        var_type: var_type.clone(),
        storage: VarStorage::StackOff(stack_offset),
    })?;

    if let Some(init) = init {
        let init_type = init.get_type(&codegen_context.vars);
        let mut val = codegen_expr(codegen_context, init)?;
        val = codegen_cast(codegen_context, val, &init_type, var_type)?;

        let mov_type = asm_type_from_type(var_type);
        let var_mem = WriteVal::Mem(mem_addr_from_stack_off(stack_offset));
        emit_mov(codegen_context, &var_mem, val.clone(), mov_type);
        codegen_context.unused_value(val);
    }
    
    Ok(())
}

fn codegen_if(codegen_context : &mut CodegenContext, condition : &ExprAst, if_body : &StatementAst, else_body : Option<&StatementAst>) -> Result<(), CodegenError> {
    let condition_val = codegen_expr(codegen_context, condition)?;

    
    let condition_write_val = condition_val.clone().into_write_val(codegen_context);
    emit_binary_instr(codegen_context, "test", &condition_write_val, &condition_val, AsmType::Dword);
    
    let if_idx = codegen_context.next_idx();
    let if_false_label = codegen_context.next_label_str();
    writeln!(codegen_context.asm_buf, "\tjz {}", if_false_label).unwrap();
    writeln!(codegen_context.asm_buf, "# if body {}", if_idx).unwrap();
    codegen_statement(codegen_context, if_body)?;

    let end_label = match else_body {
        Some(else_body)=> {
            let else_label = if_false_label;
            let end_label = codegen_context.next_label_str();
            writeln!(codegen_context.asm_buf, "\tjmp {}", end_label).unwrap();
            
            writeln!(codegen_context.asm_buf, "# else body {}", if_idx).unwrap();
            enter_label(codegen_context, &else_label);

            codegen_statement(codegen_context, else_body)?;

            end_label
        }
        None => if_false_label,
    };
    writeln!(codegen_context.asm_buf, "# after if {}", if_idx).unwrap();
    enter_label(codegen_context, &end_label);
    codegen_context.unused_value(condition_val);
    Ok(())
}

fn codegen_scope(codegen_context : &mut CodegenContext, body : &[StatementAst]) -> Result<(), CodegenError> {
    codegen_context.start_scope();
    for statement in body {
        codegen_statement(codegen_context, statement)?;
    }
    codegen_context.end_scope();
    Ok(())
}

fn codegen_while(codegen_context : &mut CodegenContext, condition : &ExprAst, while_body : &StatementAst) -> Result<(), CodegenError> {
    let while_idx = codegen_context.next_idx();
    let cond_idx = codegen_context.next_idx();
    let cond_label = CodegenContext::label_from_idx(cond_idx);
    writeln!(codegen_context.asm_buf, "# while condition {}", while_idx).unwrap();
    enter_label(codegen_context, &cond_label);
    
    let condition_val = codegen_expr(codegen_context, condition)?;
    let condition_write_val = condition_val.clone().into_write_val(codegen_context);
    emit_binary_instr(codegen_context, "test", &condition_write_val, &condition_val, AsmType::Dword);
    
    let end_idx = codegen_context.next_idx();
    let end_label = CodegenContext::label_from_idx(end_idx);
    writeln!(codegen_context.asm_buf, "\tjz {}", end_label).unwrap(); // TODO : replace the test and jz these with more ergonomic like jump_if_false

    writeln!(codegen_context.asm_buf, "# while body {}", while_idx).unwrap();

    codegen_context.break_label_idx = Some(end_idx);
    codegen_context.continue_label_idx = Some(cond_idx);
    codegen_statement(codegen_context, while_body)?;
    codegen_context.continue_label_idx = None;
    codegen_context.break_label_idx = None;

    writeln!(codegen_context.asm_buf, "\tjmp {}", cond_label).unwrap();

    writeln!(codegen_context.asm_buf, "# end while {}", while_idx).unwrap();
    enter_label(codegen_context, &end_label);
    codegen_context.unused_value(condition_val);
    Ok(())
}

fn codegen_do_while(codegen_context : &mut CodegenContext, condition : &ExprAst, while_body : &StatementAst) -> Result<(), CodegenError> {
    let do_while_idx = codegen_context.next_idx();

    let body_label = codegen_context.next_label_str();
    let condition_idx = codegen_context.next_idx();
    let condition_label = CodegenContext::label_from_idx(condition_idx);

    let end_idx = codegen_context.next_idx();
    let end_label = CodegenContext::label_from_idx(end_idx);

    writeln!(codegen_context.asm_buf, "# do while body {}", do_while_idx).unwrap();
    
    enter_label(codegen_context, &body_label);

    codegen_context.break_label_idx = Some(end_idx);
    codegen_context.continue_label_idx = Some(condition_idx);
    codegen_statement(codegen_context, while_body)?;
    codegen_context.continue_label_idx = None;
    codegen_context.break_label_idx = None;
    
    
    enter_label(codegen_context, &condition_label);
    writeln!(codegen_context.asm_buf, "# do while condition {}", do_while_idx).unwrap();
    let condition_val = codegen_expr(codegen_context, condition)?;
    let condition_write_val = condition_val.clone().into_write_val(codegen_context);
    
    emit_binary_instr(codegen_context, "test", &condition_write_val, &condition_val, AsmType::Dword);
    writeln!(codegen_context.asm_buf, "\tjne {}", body_label).unwrap();

    enter_label(codegen_context, &end_label);
    writeln!(codegen_context.asm_buf, "# end do while {}", do_while_idx).unwrap();
    codegen_context.unused_value(condition_val);
    Ok(())
}

fn codegen_for(codegen_context : &mut CodegenContext, init : &StatementAst, condition : &ExprAst, change : &ExprAst, for_body : &StatementAst) -> Result<(), CodegenError> {
    let for_idx = codegen_context.next_idx();
    writeln!(codegen_context.asm_buf, "# for init {}", for_idx).unwrap();
    codegen_statement(codegen_context, init)?;

    let cond_label = codegen_context.next_label_str();
    writeln!(codegen_context.asm_buf, "# for condition {}", for_idx).unwrap();
    enter_label(codegen_context, &cond_label);
    
    let condition_val = codegen_expr(codegen_context, condition)?;
    let condition_write_val = condition_val.clone().into_write_val(codegen_context);
    emit_binary_instr(codegen_context, "test", &condition_write_val, &condition_val, AsmType::Dword);
    
    let end_idx = codegen_context.next_idx();
    let end_label = CodegenContext::label_from_idx(end_idx);
    writeln!(codegen_context.asm_buf, "\tjz {}", end_label).unwrap();

    let change_idx = codegen_context.next_idx();
    let change_label = CodegenContext::label_from_idx(change_idx);

    writeln!(codegen_context.asm_buf, "# for body {}", for_idx).unwrap();

    codegen_context.break_label_idx = Some(end_idx);
    codegen_context.continue_label_idx = Some(change_idx);
    codegen_statement(codegen_context, for_body)?;
    codegen_context.continue_label_idx = None;
    codegen_context.break_label_idx = None;

    enter_label(codegen_context, &change_label);

    writeln!(codegen_context.asm_buf, "# for change {}", for_idx).unwrap();

    let change_val = codegen_expr(codegen_context, change)?;

    writeln!(codegen_context.asm_buf, "\tjmp {}", cond_label).unwrap();

    writeln!(codegen_context.asm_buf, "# end for {}", for_idx).unwrap();
    enter_label(codegen_context, &end_label);
    codegen_context.unused_value(change_val);
    codegen_context.unused_value(condition_val);
    Ok(())
}

fn codegen_label(codegen_context : &mut CodegenContext, name : &str){
    let label_idx = codegen_context.next_idx();
    let label_str = CodegenContext::label_from_idx(label_idx);
    codegen_context.goto_labels.insert(Box::from(name), label_idx);
    enter_label(codegen_context, &label_str);
}

fn codegen_goto(codegen_context : &mut CodegenContext, name : &str) -> Result<(), CodegenError> {
    let label_idx = *codegen_context.goto_labels.get(name).ok_or_else(|| CodegenError::LabelNotFound(Box::from(name)))?;
    let label_str = CodegenContext::label_from_idx(label_idx);
    writeln!(codegen_context.asm_buf, "\tjmp {}", label_str).unwrap();
    Ok(())
}

fn codegen_continue(codegen_context : &mut CodegenContext) -> Result<(), CodegenError> {
    let label_idx = match codegen_context.continue_label_idx {
        Some(idx) => idx,
        None => return Err(CodegenError::WrongPlaceContinue),
    };
    let label_str = CodegenContext::label_from_idx(label_idx);
    writeln!(codegen_context.asm_buf, "\tjmp {}", label_str).unwrap();
    Ok(())
}

fn codegen_break(codegen_context : &mut CodegenContext) -> Result<(), CodegenError> {
    let label_idx = match codegen_context.break_label_idx {
        Some(idx) => idx,
        None => return Err(CodegenError::WrongPlaceBreak),
    };
    let label_str = CodegenContext::label_from_idx(label_idx);
    writeln!(codegen_context.asm_buf, "\tjmp {}", label_str).unwrap();
    Ok(())
}

fn codegen_statement(codegen_context : &mut CodegenContext, ast : &StatementAst) -> Result<(), CodegenError> {
    match ast {
        StatementAst::Return(val) => codegen_return(codegen_context, val),
        StatementAst::Var { name, var_type, init } => codegen_var_decl(codegen_context, name, var_type, init.as_ref()),
        StatementAst::If { condition, if_body, else_body } => codegen_if(codegen_context, condition, if_body.as_ref(), else_body.as_deref()),
        StatementAst::While { condition, body } => codegen_while(codegen_context, condition, body),
        StatementAst::DoWhile { condition, body } => codegen_do_while(codegen_context, condition, body),
        StatementAst::For { init, condition, change, for_body } => codegen_for(codegen_context, init, condition, change, for_body),
        StatementAst::Scope { body } => {
            codegen_scope(codegen_context, body)
        },
        StatementAst::Expr(e) => {
            let val = codegen_expr(codegen_context, e)?;
            codegen_context.unused_value(val);
            Ok(())
        },
        StatementAst::Label { name } => {
            codegen_label(codegen_context, name);
            Ok(())
        }
        StatementAst::Goto { label_name } => codegen_goto(codegen_context, label_name),
        StatementAst::Continue => codegen_continue(codegen_context),
        StatementAst::Break => codegen_break(codegen_context),
    }
}

fn codegen_global_var_init_int(codegen_context : &mut CodegenContext, init : &ExprAst, nb : i128, var_type : &Type){
    let integer_type = match var_type {
        Type::Integer(_, integer_type) => *integer_type,
        _ => panic!("invalid type {:?} for init : {:?}", var_type, init), // TODO : better error handling
    };
    write!(codegen_context.asm_buf, "\t").unwrap();
    match integer_type {
        IntegerType::Char => write!(codegen_context.asm_buf, ".byte "),
        IntegerType::Short => write!(codegen_context.asm_buf, ".short "),
        IntegerType::Int => write!(codegen_context.asm_buf, ".long "),
        IntegerType::Long => write!(codegen_context.asm_buf, ".quad "),
    }.unwrap();
    // TODO : validate the nb for its data type
    writeln!(codegen_context.asm_buf, "{}", nb).unwrap();
}

fn codegen_global_var_init(codegen_context : &mut CodegenContext, init : &ExprAst, var_type : &Type) -> Result<(), CodegenError> {
    match init {
        ExprAst::Number(nb) => {
            codegen_global_var_init_int(codegen_context, &init, *nb, var_type);
        },
        ExprAst::Char(c) => {
            let char_val = char_to_u8(*c);
            writeln!(codegen_context.asm_buf, "\t.byte {}", char_val).unwrap();
        },
        ExprAst::String(s) => {
            let label_str = generate_string_const(codegen_context, &s);
            writeln!(codegen_context.asm_buf, "\t.quad {}", label_str).unwrap();
        },
        ExprAst::Sizeof(arg) => {
            let type_size = get_sizeof(codegen_context, arg)?;
            codegen_global_var_init_int(codegen_context, &init, type_size as i128, var_type);
        },
        _ => return Err(CodegenError::GlobalVarInitInvalidExpr),
    }
    Ok(())
}

fn codegen_global_var(codegen_context : &mut CodegenContext, name : &str, var_type : &Type, init : Option<&ExprAst>) -> Result<(), CodegenError> {
    writeln!(codegen_context.asm_buf, "\t.global {}", name).unwrap();
    

    let var = Var { 
        var_type: var_type.clone(), 
        storage: VarStorage::GlobalVar,
    };
    codegen_context.add_global_var(Box::from(name), var)?;
    let var_layout = type_layout(var_type)?;

    let init = match init {
        Some(init) => init,
        None => {
            writeln!(codegen_context.asm_buf, "\t.bss").unwrap();
            writeln!(codegen_context.asm_buf, ".align {}", var_layout.align).unwrap();
            writeln!(codegen_context.asm_buf, "{}:", name).unwrap();
            
            writeln!(codegen_context.asm_buf, "\t.zero {}", var_layout.size).unwrap();
            return Ok(());
        }
    };
    writeln!(codegen_context.asm_buf, "\t.data").unwrap();
    writeln!(codegen_context.asm_buf, ".align {}", var_layout.align).unwrap();
    writeln!(codegen_context.asm_buf, "{}:", name).unwrap();
    let mut cloned_init = init.clone();
    optimize_expr(&mut cloned_init); // binop, prefix, etc will be handled here
    codegen_global_var_init(codegen_context, &cloned_init, var_type)?;

    Ok(())
}

fn codegen_toplevel(codegen_context : &mut CodegenContext, top_level_ast : &TopLevelAst) -> Result<(), CodegenError> {
    match top_level_ast {
        TopLevelAst::Function { name, body, return_type, args, is_variadic } => codegen_function(codegen_context, name, body, return_type, args, *is_variadic),
        TopLevelAst::FuncProto { name, args, return_type, is_variadic } => {
            codegen_func_proto(codegen_context, name, return_type, args, *is_variadic);
            Ok(())
        },
        TopLevelAst::GlobalVar { name, var_type, init } => codegen_global_var(codegen_context, name, var_type, init.as_ref()),
        TopLevelAst::Typedef { .. } => Ok(()),
    }
}

pub(crate) fn codegen(ast : Vec<TopLevelAst>, out_path : &Path) -> Result<(), CodegenError> {
    let mut codegen_context = CodegenContext::new();
    codegen_context.start_scope(); // start global scope
    for a in ast {
        codegen_toplevel(&mut codegen_context, &a)?;
    }
    codegen_context.finish();
    let mut f = File::create(out_path).unwrap();
    f.write_all(codegen_context.asm_buf.as_bytes()).unwrap();
    Ok(())
}