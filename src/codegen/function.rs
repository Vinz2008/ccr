use arrayvec::ArrayVec;

use crate::{codegen::{AsmType, CodegenError, RET_LABEL_PREFIX, Var, VarStorage, asm_type_from_type, codegen_cast, codegen_expr, codegen_statement, context::CodegenContext, emit_binary_instr, emit_mov, emit_single_op_instr_write, memory::mem_addr_from_stack_off, regs::{FloatReg, IntReg}, type_layout, utils::emit_single_op_instr, values::{Value, WriteVal}}, parser::{Arg, ExprAst, StatementAst}, types::{FloatKind, FunctionType, Type}};

use std::fmt::Write as _;

// TODO : omit the function prelude and epilogue if functions don't call any other functions and use no vars

const FUN_PRELUDE : &str = "    push rbp
    mov rbp, rsp
";

const FUN_EPILOGUE : &str = "\tpop rbp\n";

const ARG_INT_REGS: &[IntReg] = &[
    IntReg::Rdi,
    IntReg::Rsi,
    IntReg::Rdx,
    IntReg::Rcx,
    IntReg::R8,
    IntReg::R9,
];

const MAX_INT_ARGS : usize = ARG_INT_REGS.len();

const ARG_FLOAT_REGS : &[FloatReg] = &[
    FloatReg::Xmm0,
    FloatReg::Xmm1,
    FloatReg::Xmm2,
    FloatReg::Xmm3,
    FloatReg::Xmm4,
    FloatReg::Xmm5,
    FloatReg::Xmm6,
    FloatReg::Xmm7,
];

const MAX_FLOAT_ARGS : usize = ARG_FLOAT_REGS.len();


// TODO : do I need to add rsp ?
const CALLEE_SAVED_REGS : &[IntReg] = &[
    IntReg::Rbx, 
    IntReg::R12, 
    IntReg::R13, 
    IntReg::R14, 
    IntReg::R15
];

#[derive(Clone, Copy)]
enum ArgStorage {
    IntReg(IntReg),
    FloatReg(FloatReg),
    // TODO
    // Stack(u16), // idx in the stack
    // TODO : two int regs for 128 bits structs ?
}

struct ArgsLayout {
    arg_storages : Vec<ArgStorage>,
}

// TODO : need to also handle the ret (for after returning structs, will change int args)

impl ArgsLayout {
    fn new(arg_types : &[Type]) -> ArgsLayout {
        let mut arg_storages = Vec::new();
        let mut arg_int_idx = 0;
        let mut arg_float_idx = 0;
        for arg_type in arg_types {
            let arg_storage = match arg_type {
                Type::Integer(_, _) | Type::Ptr(_) | Type::Function(_) => {
                    let reg_arg = ARG_INT_REGS[arg_int_idx];
                    arg_int_idx += 1;
                    ArgStorage::IntReg(reg_arg)
                },
                Type::Float(_) => {
                    let reg_arg = ARG_FLOAT_REGS[arg_float_idx];
                    arg_float_idx += 1;
                    ArgStorage::FloatReg(reg_arg)
                },
                Type::Void => panic!("can't have void arg"), // TODO : better error handling (need to check before hand to have real error handling)
            };
            arg_storages.push(arg_storage);
        }

        ArgsLayout {
            arg_storages,
        }
    }
}

// TODO : after adding other types, might need to replace it with try_into
impl From<ArgStorage> for Value {
    fn from(value: ArgStorage) -> Self {
        match value {
            ArgStorage::IntReg(reg) => Value::IntReg(reg),
            ArgStorage::FloatReg(reg) => Value::FloatReg(reg),
        }
    }
}

// TODO : add .type	[FUNCTION NAME], @function and add .size [FUNCTION NAME], .-[FUNCTION NAME] like in gcc
pub(crate) fn codegen_function(codegen_context : &mut CodegenContext, name : &str, body: &[StatementAst], return_type : &Type, args : &[Arg], is_variadic : bool) -> Result<(), CodegenError> {
    let args_float_count = args.iter().filter(|a| matches!(&a.arg_type, Type::Float(_))).count();
    if (args.len() - args_float_count) > MAX_INT_ARGS || args_float_count > MAX_FLOAT_ARGS {
        panic!("too much args"); // TODO : remove maximum (pass on the stack ? see amd64 c abi)
    }

    writeln!(codegen_context.asm_buf, "\t.text").unwrap(); // TODO : only do this if not already in .text (to not put them too much), also do it for other modes like data, with an enum for the current mode in the context
    writeln!(codegen_context.asm_buf, "\t.global	{}", name).unwrap();
    writeln!(codegen_context.asm_buf, "{}:", name).unwrap();
    codegen_context.asm_buf.push_str(FUN_PRELUDE);
    codegen_context.start_function(name, return_type);


    // TODO : replace this vec with a smallvec ? (after removing maximum of args)
    let mut stack_offsets = ArrayVec::<u32, 6>::new();
    for arg in args {
        let var_layout = type_layout(&arg.arg_type)?;
        let stack_offset = codegen_context.get_var_stack_offset(var_layout);
        stack_offsets.push(stack_offset);
        codegen_context.vars.local_vars.insert(arg.name.clone(), Var { 
            var_type: arg.arg_type.clone(),
            storage: VarStorage::StackOff(stack_offset),
        });
    }

    let arg_types = args.iter().map(|a| &a.arg_type).cloned().collect::<Vec<_>>();
    let args_layout = ArgsLayout::new(&arg_types);
    
    for (arg_idx, &arg_storage) in args_layout.arg_storages.iter().enumerate() {
        let arg_type = &args[arg_idx].arg_type;
        let mov_type = asm_type_from_type(arg_type);
        let reg_stack_offset = stack_offsets[arg_idx];
        let mem_addr = mem_addr_from_stack_off(reg_stack_offset);
        match arg_storage {
            ArgStorage::IntReg(_) | ArgStorage::FloatReg(_) => emit_mov(codegen_context, &WriteVal::Mem(mem_addr), arg_storage.into(), mov_type)
            // TODO : other cases
        }
    }


    codegen_context.start_scope();
    for statement in body {
        codegen_statement(codegen_context, statement)?;
    }
    codegen_context.end_scope();

    for arg in args {
        codegen_context.vars.local_vars.remove(&arg.name);
    }
    let vars_stack_size = codegen_context.get_max_stack_offset();
    let fun_buf = codegen_context.end_function();


    let callee_saved_regs_nb = CALLEE_SAVED_REGS.iter().filter(|&&r| codegen_context.this_fun_used_regs.used_int_regs[r as usize]).count();
    let callee_saved_regs_size = callee_saved_regs_nb * 8;
    let full_stack_size = callee_saved_regs_nb * 8 + vars_stack_size as usize;
    let aligned_stack_alloc  = full_stack_size.next_multiple_of(16) - callee_saved_regs_size;
    let aligned_stack_alloc = aligned_stack_alloc.try_into().unwrap();

    if aligned_stack_alloc != 0 {
        emit_binary_instr(codegen_context, "sub", &WriteVal::IntReg(IntReg::Rsp), &Value::Constant(aligned_stack_alloc), AsmType::Qword);
    }

    for &reg in CALLEE_SAVED_REGS {
        if codegen_context.this_fun_used_regs.used_int_regs[reg as usize]{
            emit_single_op_instr(codegen_context, "push", Value::IntReg(reg), AsmType::Qword);
        }
    }

    codegen_context.asm_buf.push_str(&fun_buf);

    if name == "main" {
        emit_binary_instr(codegen_context, "xor", &WriteVal::IntReg(IntReg::Rax), &Value::IntReg(IntReg::Rax), AsmType::Qword);
    }

    writeln!(codegen_context.asm_buf, "{}_{}:", RET_LABEL_PREFIX, name).unwrap();
    for &reg in CALLEE_SAVED_REGS.iter().rev() {
        if codegen_context.this_fun_used_regs.used_int_regs[reg as usize]{
            emit_single_op_instr_write(codegen_context, "pop", &WriteVal::IntReg(reg), AsmType::Qword);
        }
    }

    if aligned_stack_alloc != 0 {
        emit_binary_instr(codegen_context, "add", &WriteVal::IntReg(IntReg::Rsp), &Value::Constant(aligned_stack_alloc), AsmType::Qword);
    }

    codegen_context.asm_buf.push_str(FUN_EPILOGUE);
    
    codegen_context.asm_buf.push_str("\tret\n");

    let args_type = args.iter().map(|arg| arg.arg_type.clone()).collect::<Box<[_]>>();
    let func_type = FunctionType {
        ret_type: return_type.clone(),
        args_type,
        is_variadic
    };
    let var = Var { 
        var_type: Type::Function(Box::new(func_type)),
        storage: VarStorage::Function,
    };
    codegen_context.vars.local_vars.insert(Box::from(name), var);

    Ok(())
}

pub(crate) fn codegen_func_proto(codegen_context : &mut CodegenContext, name : &str, return_type : &Type, args : &[Arg], is_variadic : bool){
    let args_type = args.iter().map(|arg| arg.arg_type.clone()).collect::<Box<[_]>>();
    let func_type = FunctionType {
        ret_type: return_type.clone(),
        args_type,
        is_variadic,
    };
    let var = Var { 
        var_type: Type::Function(Box::new(func_type)), 
        storage: VarStorage::Function,
    };
    // TODO : shouldn't I insert it in global_vars ? (or in a separate map for functions ?)
    codegen_context.vars.local_vars.insert(Box::from(name), var);
}

fn get_function_type(t : &Type) -> Result<FunctionType, CodegenError> {
    let fun_t = match t {
        Type::Function(f) => f.as_ref().clone(),
        Type::Ptr(p) => get_function_type(p)?,
        _ => return Err(CodegenError::ExpectedFunctionType(Box::new(t.clone()))),
    };
    Ok(fun_t)
}

fn codegen_indirect_call(codegen_context : &mut CodegenContext, fun : &ExprAst) -> Result<(), CodegenError>{
    let fun = codegen_expr(codegen_context, fun)?;
    let fun_in_reg = fun.into_int_reg(codegen_context).expect("no regs left");
    emit_single_op_instr(codegen_context, "call", Value::IntReg(fun_in_reg), AsmType::Qword);
    Ok(())
}

// TODO : improve this code

fn save_args_regs_alread_used(codegen_context : &mut CodegenContext, args_layout : &ArgsLayout, args_values : &mut [Value], args_asm_types : &[AsmType]){
    // make used the register args to not use them to store temporarily the values that are already in register args
    for arg_storage in &args_layout.arg_storages {
        match arg_storage {
            ArgStorage::IntReg(int_reg) => codegen_context.mark_int_reg_as_used(*int_reg),
            ArgStorage::FloatReg(float_reg) => codegen_context.mark_float_reg_as_used(*float_reg),
        }
    }

    for (arg_idx, &arg_storage) in args_layout.arg_storages.iter().enumerate() {
        match arg_storage {
            ArgStorage::IntReg(int_reg) => {
                if let Some(pos) = args_values.iter().position(|e| e == &Value::IntReg(int_reg)){
                    if pos == arg_idx {
                        continue;
                    }
                    let replacement_reg = codegen_context.next_int_reg().unwrap();
                    emit_mov(codegen_context, &WriteVal::IntReg(replacement_reg), Value::IntReg(int_reg), args_asm_types[pos]);
                    args_values[pos] = Value::IntReg(replacement_reg);
                    codegen_context.unused_value(Value::IntReg(int_reg));
                }
            },
            ArgStorage::FloatReg(float_reg) => {
                if let Some(pos) = args_values.iter().position(|e| e == &Value::FloatReg(float_reg)){
                    if pos == arg_idx {
                        continue;
                    }
                    let replacement_reg = codegen_context.next_float_reg().unwrap();
                    emit_mov(codegen_context, &WriteVal::FloatReg(replacement_reg), Value::FloatReg(float_reg), args_asm_types[pos]);
                    args_values[pos] = Value::FloatReg(replacement_reg);
                    codegen_context.unused_value(Value::FloatReg(float_reg));
                }
            },
        }
    }
}

fn cast_variadic_args(codegen_context : &mut CodegenContext, arg : &mut Value, arg_type : &Type, asm_type : AsmType) -> Result<AsmType, CodegenError> {
    let asm_type = match arg_type {
        Type::Float(FloatKind::Float) => {
            *arg = codegen_cast(codegen_context, arg.clone(), &Type::Float(FloatKind::Float), &Type::Float(FloatKind::Double))?;
            AsmType::Double
        }
        _ => asm_type
    };
    Ok(asm_type)
}

fn move_args_into_regs(codegen_context : &mut CodegenContext, args_layout : &ArgsLayout, args_values : &mut [Value], proto_args_types : &[Type], args_types : &[Type], args_asm_types : &[AsmType], is_variadic : bool) -> Result<(), CodegenError> {
    //let arg_reg_iter = ArgRegIter::new(args_types.to_vec());
    for (arg_idx, (arg, &arg_storage)) in args_values.iter_mut().zip(&args_layout.arg_storages).enumerate() {
        let arg_asm_type = if is_variadic && arg_idx >= proto_args_types.len() {
            // TODO : extend types, for ex char becomes ints, etc (do the conversions necessary for the ABI/conventions)
            cast_variadic_args(codegen_context, arg, &args_types[arg_idx], args_asm_types[arg_idx])?
        } else {
            *arg = codegen_cast(codegen_context, arg.clone(), &args_types[arg_idx], &proto_args_types[arg_idx])?;
            asm_type_from_type(&proto_args_types[arg_idx])
        };
        match arg_storage {
            ArgStorage::IntReg(_) | ArgStorage::FloatReg(_) => {
                let arg_reg_val : Value = arg_storage.into();
                let arg_reg_write_val = arg_reg_val.as_write_val().unwrap();
                emit_mov(codegen_context, &arg_reg_write_val, arg.clone(), arg_asm_type);
            }
            // TODO : others
        }
        
    }
    Ok(())
}

pub(crate) fn codegen_function_call(codegen_context : &mut CodegenContext, fun : &ExprAst, args : &[ExprAst]) -> Result<Value, CodegenError> {
    let mut args_values = args.iter().map(|arg| codegen_expr(codegen_context, arg)).collect::<Result<Box<_>, _>>()?;
    let args_types = args.iter().map(|arg| arg.get_type(&codegen_context.vars)).collect::<Box<_>>();
    let args_asm_types = args_types.iter().map(asm_type_from_type).collect::<Box<_>>();

    let args_float_count = args_types.iter().filter(|t| matches!(t, Type::Float(_))).count();
    if (args.len() - args_float_count) > MAX_INT_ARGS || args_float_count > MAX_FLOAT_ARGS {
        panic!("too much args"); // TODO : remove maximum (pass on the stack ? see amd64 c abi)
    }

    let expr_type = fun.get_type(&codegen_context.vars);
    let proto_fun_type = get_function_type(&expr_type)?;
    let is_variadic = proto_fun_type.is_variadic;
    let proto_args_types = proto_fun_type.args_type;

    let args_layout = ArgsLayout::new(&args_types);
    
    save_args_regs_alread_used(codegen_context, &args_layout, &mut args_values, &args_asm_types);

    // TODO : do something like this about reg for return in float (xmm0 ?)
    if let Some(pos) = args_values.iter().position(|e| e == &Value::IntReg(IntReg::Rax)){
        let replacement_reg = codegen_context.next_int_reg().unwrap();
        emit_mov(codegen_context, &WriteVal::IntReg(replacement_reg), Value::IntReg(IntReg::Rax), args_asm_types[pos]);
        args_values[pos] = Value::IntReg(replacement_reg);
    }

    move_args_into_regs(codegen_context, &args_layout, &mut args_values, &proto_args_types, &args_types, &args_asm_types, is_variadic)?;

    if proto_fun_type.is_variadic {
        emit_mov(codegen_context, &WriteVal::IntReg(IntReg::Rax), Value::Constant(args_float_count as i64), AsmType::Dword);
    }

    // there is also rax, and the args reg, but they are moved if already used, so I need to save only these ones
    let caller_saved_regs = [
        IntReg::R10, IntReg::R11,
    ];

    for reg in caller_saved_regs {
        if codegen_context.used_regs.used_int_regs[reg as usize] {
            emit_single_op_instr(codegen_context, "push", Value::IntReg(reg), AsmType::Qword);
        }
    }

    match fun {
        ExprAst::VarUse(fun_name) => {
            let is_direct_call = matches!(codegen_context.get_var(fun_name)?.storage, VarStorage::Function);
            if is_direct_call {
                writeln!(codegen_context.asm_buf, "\tcall {}", fun_name).unwrap();
            } else {
                codegen_indirect_call(codegen_context, fun)?;
            }
        }
        _ => {
            codegen_indirect_call(codegen_context, fun)?;
        },
    }
    for &reg in caller_saved_regs.iter().rev() {
        if codegen_context.used_regs.used_int_regs[reg as usize] {
            emit_single_op_instr_write(codegen_context, "pop", &WriteVal::IntReg(reg), AsmType::Qword);
        }
    }

    codegen_context.used_regs.used_int_regs[IntReg::Rax as usize] = true;
    for arg in args_values {
        codegen_context.unused_value(arg);
    }

    Ok(Value::IntReg(IntReg::Rax))
}