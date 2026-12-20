use arrayvec::ArrayVec;

use crate::{codegen::{AsmType, CodegenError, RET_LABEL_PREFIX, Var, VarStorage, asm_type_from_type, codegen_cast, codegen_expr, codegen_statement, context::CodegenContext, emit_binary_instr, emit_mov, emit_single_op_instr, mem_addr_from_stack_off, regs::Reg, type_size, values::{Value, WriteVal}}, parser::{Arg, ExprAst, StatementAst}, types::{FunctionType, Type}};

use std::fmt::Write as _;

// TODO : omit the function prelude and epilogue if functions don't call any other functions and use no vars

const FUN_PRELUDE : &str = "    push rbp
    mov rbp, rsp
";

const FUN_EPILOGUE : &str = "\tpop rbp\n";

const ARG_REGS: &[Reg] = &[
    Reg::Rdi,
    Reg::Rsi,
    Reg::Rdx,
    Reg::Rcx,
    Reg::R8,
    Reg::R9,
];

const MAX_ARGS : usize = ARG_REGS.len();


// TODO : do I need to add rsp ?
const CALLEE_SAVED_REGS : &[Reg] = &[
    Reg::Rbx, 
    Reg::R12, 
    Reg::R13, 
    Reg::R14, 
    Reg::R15
];

// TODO : add .type	[FUNCTION NAME], @function and add .size [FUNCTION NAME], .-[FUNCTION NAME] like in gcc
pub(crate) fn codegen_function(codegen_context : &mut CodegenContext, name : &str, body: &[StatementAst], return_type : &Type, args : &[Arg], is_variadic : bool) -> Result<(), CodegenError> {
    if args.len() > MAX_ARGS {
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
        let var_size = type_size(&arg.arg_type);
        let stack_offset = codegen_context.get_var_stack_offset(var_size);
        stack_offsets.push(stack_offset);
        codegen_context.local_vars.insert(arg.name.clone(), Var { 
            var_type: arg.arg_type.clone(),
            storage: VarStorage::StackOff(stack_offset),
        });
    }

    for arg_idx in 0..args.len(){
        let reg_arg = ARG_REGS[arg_idx];
        let reg_stack_offset = stack_offsets[arg_idx];
        let mem_addr = mem_addr_from_stack_off(reg_stack_offset);
        let arg_type = &args[arg_idx].arg_type;
        let mov_type = asm_type_from_type(arg_type);
        emit_mov(codegen_context, &WriteVal::Mem(mem_addr), Value::Reg(reg_arg), mov_type);
    }


    codegen_context.start_scope();
    for statement in body {
        codegen_statement(codegen_context, statement)?;
    }
    codegen_context.end_scope();

    for arg in args {
        codegen_context.local_vars.remove(&arg.name);
    }
    let vars_stack_size = codegen_context.get_max_stack_offset();
    let fun_buf = codegen_context.end_function();


    let callee_saved_regs_nb = CALLEE_SAVED_REGS.iter().filter(|&&r| codegen_context.this_fun_used_regs[r as usize]).count();
    let callee_saved_regs_size = callee_saved_regs_nb * 8;
    let full_stack_size = callee_saved_regs_nb * 8 + vars_stack_size as usize;
    let aligned_stack_alloc  = full_stack_size.next_multiple_of(16) - callee_saved_regs_size;
    let aligned_stack_alloc = aligned_stack_alloc.try_into().unwrap();

    if aligned_stack_alloc != 0 {
        emit_binary_instr(codegen_context, "sub", &WriteVal::Reg(Reg::Rsp), &Value::Constant(aligned_stack_alloc), AsmType::Qword);
    }

    for &reg in CALLEE_SAVED_REGS {
        if codegen_context.this_fun_used_regs[reg as usize]{
            emit_single_op_instr(codegen_context, "push", &Value::Reg(reg), AsmType::Qword);
        }
    }

    codegen_context.asm_buf.push_str(&fun_buf);

    if name == "main" {
        emit_binary_instr(codegen_context, "xor", &WriteVal::Reg(Reg::Rax), &Value::Reg(Reg::Rax), AsmType::Qword);
    }

    writeln!(codegen_context.asm_buf, "{}_{}:", RET_LABEL_PREFIX, name).unwrap();
    for &reg in CALLEE_SAVED_REGS.iter().rev() {
        if codegen_context.this_fun_used_regs[reg as usize]{
            emit_single_op_instr(codegen_context, "pop", &Value::Reg(reg), AsmType::Qword);
        }
    }

    if aligned_stack_alloc != 0 {
        emit_binary_instr(codegen_context, "add", &WriteVal::Reg(Reg::Rsp), &Value::Constant(aligned_stack_alloc), AsmType::Qword);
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
    codegen_context.local_vars.insert(Box::from(name), var);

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
    codegen_context.local_vars.insert(Box::from(name), var);
}

fn get_function_type(t : &Type) -> Result<FunctionType, CodegenError> {
    let fun_t = match t {
        Type::Function(f) => f.as_ref().clone(),
        Type::Ptr(p) => get_function_type(p)?,
        _ => panic!("invalid type"), // TODO : better error handling
    };
    Ok(fun_t)
}

fn codegen_indirect_call(codegen_context : &mut CodegenContext, fun : &ExprAst) -> Result<(), CodegenError>{
    let fun = codegen_expr(codegen_context, fun)?;
    let fun_in_reg = fun.into_reg(codegen_context).expect("no regs left");
    emit_single_op_instr(codegen_context, "call", &Value::Reg(fun_in_reg), AsmType::Qword);
    Ok(())
}

pub(crate) fn codegen_function_call(codegen_context : &mut CodegenContext, fun : &ExprAst, args : &[ExprAst]) -> Result<Value, CodegenError> {
    let mut args_values = args.iter().map(|arg| codegen_expr(codegen_context, arg)).collect::<Result<Box<_>, _>>()?;
    let args_types = args.iter().map(|arg| arg.get_type(&codegen_context.local_vars)).collect::<Box<_>>();
    let args_asm_types = args_types.iter().map(asm_type_from_type).collect::<Box<_>>();

    let expr_type = fun.get_type(&codegen_context.local_vars);
    let proto_fun_type = get_function_type(&expr_type)?;
    let proto_args_types = proto_fun_type.args_type;
    let proto_args_asm_types = proto_args_types.iter().map(asm_type_from_type).collect::<Box<_>>();

    // TODO : make used the args regs ? to not have to move them then ?
    let regs_used = ARG_REGS.iter().take(args.len()).copied();
    for (reg_idx, reg) in regs_used.enumerate() {
        if let Some(pos) = args_values.iter().position(|e| e == &Value::Reg(reg)){
            if reg == ARG_REGS[reg_idx] {
                continue;
            }
            // TODO : shouldn't I just push them on the stack instead ? (would lower register pressure)
            let replacement_reg = codegen_context.next_reg().unwrap();
            emit_mov(codegen_context, &WriteVal::Reg(replacement_reg), Value::Reg(reg), args_asm_types[pos]);
            args_values[pos] = Value::Reg(replacement_reg);
            codegen_context.unused_value(Value::Reg(reg));
        }
    }

    if let Some(pos) = args_values.iter().position(|e| e == &Value::Reg(Reg::Rax)){
        let replacement_reg = codegen_context.next_reg().unwrap();
        emit_mov(codegen_context, &WriteVal::Reg(replacement_reg), Value::Reg(Reg::Rax), args_asm_types[pos]);
        args_values[pos] = Value::Reg(replacement_reg);
    }

    for (arg_idx, arg) in args_values.iter_mut().enumerate() {
        let arg_asm_type = if proto_fun_type.is_variadic {
            // TODO : extend types, for ex char becomes ints, etc (do the conversions necessary for the ABI/conventions)
            args_asm_types[arg_idx]
        } else {
            *arg = codegen_cast(codegen_context, arg.clone(), &args_types[arg_idx], &proto_args_types[arg_idx]);
            proto_args_asm_types[arg_idx]
        };
        emit_mov(codegen_context, &WriteVal::Reg(ARG_REGS[arg_idx]), arg.clone(), arg_asm_type);
    }

    if proto_fun_type.is_variadic {
        // TODO : put the number of SSE args in the eax
        emit_binary_instr(codegen_context, "xor", &WriteVal::Reg(Reg::Rax), &Value::Reg(Reg::Rax), AsmType::Dword);
    }

    // there is also rax, and the args reg, but they are moved if already used, so I need to save only these ones
    let caller_saved_regs = [
        Reg::R10, Reg::R11,
    ];

    for reg in caller_saved_regs {
        if codegen_context.used_regs[reg as usize] {
            emit_single_op_instr(codegen_context, "push", &Value::Reg(reg), AsmType::Qword);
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
        if codegen_context.used_regs[reg as usize] {
            emit_single_op_instr(codegen_context, "pop", &Value::Reg(reg), AsmType::Qword);
        }
    }

    codegen_context.used_regs[Reg::Rax as usize] = true;
    for arg in args_values {
        codegen_context.unused_value(arg);
    }

    Ok(Value::Reg(Reg::Rax))
}