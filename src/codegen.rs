use core::fmt;
use std::{collections::hash_map::Entry, fmt::Write as _, fs::File, io::Write as _, mem, path::Path};

use arrayvec::{ArrayString, ArrayVec};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::{codegen::Reg::Rax, lexer::Operator, optimizer::optimize_expr, parser::{Arg, BinaryOp, ExprAst, PostfixOp, SizeofArg, StatementAst, TopLevelAst}, types::{FunctionType, IntegerType, Sign, Type}};

// TODO : split this file in multiple files (maybe have a codegen/ folder)

// TODO : add a flag to add comments like "# start of codegen [AST NODE] [INFOS]"

#[derive(Debug)]
pub(crate) enum CodegenError {
    VarNotFound(Box<str>),
    LabelNotFound(Box<str>),
    VarAlreadyExists(Box<str>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(u8)]
enum Reg {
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
    fn to_addressing_str(self, reg_type : AsmType) -> &'static str {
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

const ASM_TEMPLATE : &str = "
    .intel_syntax noprefix
";

pub(crate) struct Var {
    pub var_type: Type,
    stack_offset : Option<u32>,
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

struct AsmBuf {
    asm_out : String,
    current_fun : Option<String>,
}

impl AsmBuf {
    fn new() -> AsmBuf {
        AsmBuf { 
            asm_out: String::from(ASM_TEMPLATE),
            current_fun: None,
        }
    }

    fn push_str(&mut self, s : &str){
        self.write_str(s).unwrap();
    }

    fn as_bytes(&self) -> &[u8] {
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

struct CodegenContext {
    asm_buf : AsmBuf,
    value_buf : String,
    used_regs : [bool; Reg::Count as usize], // TODO : better reg allocation
    this_fun_used_regs : [bool; Reg::Count as usize],
    vars : FxHashMap<Box<str>, Var>,
    current_stack_offset : u32,
    max_stack_offset : u32,
    current_fun_name : Option<Box<str>>,
    current_fun_return_type : Type,
    next_idx : u32,
    scopes : Vec<Scope>,
    str_idx : u32,
    strs_to_emit : Vec<Box<str>>, // TODO : deduplicate the strings ? (but need to keep the order for the indexes, so either use a ordered hash map, or use a hash map with also the vec)
    goto_labels : FxHashMap<Box<str>, u32>,
}

const fn init_used_regs() -> [bool; Reg::Count as usize] {
    let mut used_regs = [false; Reg::Count as usize];
    used_regs[Reg::Rbp as usize] = true;
    used_regs[Reg::Rsp as usize] = true;
    used_regs
}

const LABEL_PREFIX : &str = ".LBB";
const LABEL_MAX_SIZE : usize = LABEL_PREFIX.len() + 10;

impl CodegenContext {
    fn new() -> CodegenContext {
        CodegenContext { 
            asm_buf: AsmBuf::new(),
            value_buf : String::with_capacity(3),
            used_regs: init_used_regs(),
            this_fun_used_regs: init_used_regs(),
            vars: FxHashMap::default(),
            scopes: Vec::new(),
            current_stack_offset : 0,
            max_stack_offset: 0,
            current_fun_name: None,
            current_fun_return_type: Type::Integer(Sign::Signed, IntegerType::Int), // unused value
            next_idx: 0,
            strs_to_emit: Vec::new(),
            str_idx: 0,
            goto_labels: FxHashMap::default(),
        }
    }

    fn mark_reg_as_used(&mut self, reg : Reg){
        self.used_regs[reg as usize] = true;
        self.this_fun_used_regs[reg as usize] = true;
    }

    fn next_reg(&mut self) -> Option<Reg> {
        for i in 0..(Reg::Count as u8) {
            if !self.used_regs[i as usize] {
                let reg = unsafe {
                    std::mem::transmute::<u8, Reg>(i)
                };
                self.mark_reg_as_used(reg);
                return Some(reg);
            }
        }
        None
    }

    fn next_idx(&mut self) -> u32 {
        let next = self.next_idx;
        self.next_idx += 1;
        next
    }

    fn next_str_idx(&mut self) -> u32 {
        let next = self.str_idx;
        self.str_idx += 1;
        next
    }

    fn label_from_idx(label_idx : u32) -> ArrayString<LABEL_MAX_SIZE> {
        let mut label_str = ArrayString::<LABEL_MAX_SIZE>::new();
        write!(&mut label_str, "{}{}", LABEL_PREFIX, label_idx).unwrap();
        label_str
    }

    fn next_label_str(&mut self) -> ArrayString<LABEL_MAX_SIZE> {
        let label_idx = self.next_idx();
        Self::label_from_idx(label_idx)
    }

    fn unused_value(&mut self, val : Value){
        let reg = match val {
            Value::Reg(reg) => reg,
            _ => return,
        };
        let reg_idx = reg as usize;
        self.used_regs[reg_idx] = false;
    }

    // TODO : align the stack offset to the alignement of the type
    fn get_var_stack_offset(&mut self, size : u32) -> u32 {
        self.current_stack_offset += size;
        if self.current_stack_offset > self.max_stack_offset {
            self.max_stack_offset = self.current_stack_offset;
        }
        // TODO : add to rsp (then need to remove from it when ending the scope ?) ?
        self.current_stack_offset
    }

    fn add_var(&mut self, name : Box<str>, var : Var) -> Result<(), CodegenError> {
        let name = match self.vars.entry(name){
            Entry::Vacant(entry) => {
                let name = entry.key().clone();
                entry.insert(var);
                name
            }
            Entry::Occupied(entry) => return Err(CodegenError::VarAlreadyExists(entry.key().clone())),
        };
        self.last_scope().vars.insert(name);
        Ok(())
    }

    fn get_var(&self, var_name : &str) -> Result<&Var, CodegenError> {
        self.vars.get(var_name).ok_or_else(|| CodegenError::VarNotFound(Box::from(var_name)))
    }

    fn start_scope(&mut self){
        self.scopes.push(Scope::new(self.current_stack_offset));
    }

    fn end_scope(&mut self){
        let removed_scope = self.scopes.pop().expect("missing scope");
        for var in removed_scope.vars {
            self.vars.remove(&var).unwrap();
        }
        self.current_stack_offset = removed_scope.old_stack_off;
    }

    fn start_function(&mut self, name : &str, return_type : &Type){
        self.current_fun_name = Some(Box::from(name));
        self.current_fun_return_type = return_type.clone();
        self.used_regs = init_used_regs();
        self.this_fun_used_regs = init_used_regs();
        self.asm_buf.current_fun = Some(String::new());
        self.goto_labels.clear();
    }

    fn end_function(&mut self) -> String {
        self.current_fun_name = None;
        self.current_stack_offset = 0;
        self.asm_buf.current_fun.take().unwrap()
    }

    fn last_scope(&mut self) -> &mut Scope {
        self.scopes.last_mut().unwrap()
    }

    fn finish(&mut self){
        if !self.strs_to_emit.is_empty() {
            writeln!(self.asm_buf, ".section .rodata").unwrap();
            for (idx, str) in self.strs_to_emit.iter().enumerate() {
                writeln!(self.asm_buf, ".Lstr{}:", idx).unwrap();
                writeln!(self.asm_buf, "\t.asciz \"{}\"", str).unwrap();
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Offset {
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
enum MemAddr {
    Offset {
        reg : Reg,
        off : Offset,
    }
}

impl MemAddr {
    fn to_addressing_str(&self, s : &mut String){
        match self {
            MemAddr::Offset { reg, off } => {
                write!(s, "[{}", reg.to_addressing_str(AsmType::Qword)).unwrap();
                off.to_addressing_str(s);
                write!(s, "]").unwrap();
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum WriteVal {
    Reg(Reg),
    Mem(MemAddr),
}

impl WriteVal {
    fn to_addressing_str(&self, s : &mut String, reg_type : AsmType){
        s.clear();
        match self {
            WriteVal::Reg(reg) => s.push_str(reg.to_addressing_str(reg_type)),
            WriteVal::Mem(mem_addr) => mem_addr.to_addressing_str(s),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Reg(Reg),
    Mem(MemAddr),
    Constant(i64),
}

impl Value {
    fn to_addressing_str(&self, s : &mut String, reg_type : AsmType){
        s.clear();
        match self {
            Value::Constant(nb) => write!(s, "{}", nb).unwrap(),
            Value::Reg(reg) => WriteVal::Reg(*reg).to_addressing_str(s, reg_type),
            Value::Mem(mem) => WriteVal::Mem(mem.clone()).to_addressing_str(s, reg_type),
        }
    }

    fn from_write_val(write_val : WriteVal) -> Value {
        match write_val {
            WriteVal::Reg(reg) => Value::Reg(reg),
            WriteVal::Mem(mem_addr) => Value::Mem(mem_addr),
        }
    }

    fn into_reg(self, codegen_context : &mut CodegenContext) -> Option<Reg> {
        let reg = match self {
            Value::Reg(reg) => reg,
            Value::Mem(_) | Value::Constant(_) => {
                let reg = codegen_context.next_reg()?;
                let write_val = WriteVal::Reg(reg);
                emit_mov(codegen_context, &write_val, self, AsmType::Qword); // TODO : change the movtype ?
                reg
            }
        };
        Some(reg)
    }

    fn into_write_val(self, codegen_context : &mut CodegenContext) -> WriteVal {
        match self {
            Value::Reg(reg) => WriteVal::Reg(reg),
            Value::Mem(mem) => WriteVal::Mem(mem),
            Value::Constant(_) => {
                // TODO : spill to memory if no reg left
                WriteVal::Reg(self.into_reg(codegen_context).unwrap())
            }
        }
    }

    fn as_write_val(self) -> Option<WriteVal> {
        let write_val = match self {
            Value::Reg(reg) => WriteVal::Reg(reg),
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

fn emit_binary_instr(codegen_context : &mut CodegenContext, instruction : &str, to : &WriteVal, from : &Value, reg_type : AsmType){
    let mut instruction = instruction.to_owned();
    if matches!(to, WriteVal::Mem(_)){
        instruction = match reg_type {
            AsmType::Qword => format!("{} qword ptr", instruction),
            AsmType::Dword => format!("{} dword ptr", instruction),
            AsmType::Word => format!("{} word ptr", instruction),
            AsmType::Byte => format!("{} byte ptr", instruction),
        }
    }
    to.to_addressing_str(&mut codegen_context.value_buf, reg_type);
    write!(codegen_context.asm_buf, "\t{} {}, ", instruction, codegen_context.value_buf).unwrap();
    from.to_addressing_str(&mut codegen_context.value_buf, reg_type);
    writeln!(codegen_context.asm_buf, "{}", codegen_context.value_buf).unwrap();
}

// for single operand instructions
fn emit_single_op_instr(codegen_context : &mut CodegenContext, instruction : &'static str, operand : &Value, reg_type : AsmType){
    operand.to_addressing_str(&mut codegen_context.value_buf, reg_type);
    writeln!(&mut codegen_context.asm_buf, "\t{} {}", instruction, codegen_context.value_buf).unwrap();
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum AsmType {
    Byte,
    Word,
    Dword,
    Qword,
}

fn emit_mov(codegen_context : &mut CodegenContext, to : &WriteVal, mut from : Value, reg_type : AsmType){
    // no need for mov from one reg to the same reg
    if let Some(write_val) = from.clone().as_write_val() && &write_val == to {
        return;
    }

    if let Value::Constant(nb) = from && nb > i32::MAX as i64 && matches!(to, WriteVal::Mem(_)) {
        from = from.into_write_val(codegen_context).into();
    }

    emit_binary_instr(codegen_context, "mov", to, &from, reg_type);
}


fn codegen_number(nb : i128) -> Value {
    let nb : i64 = nb.try_into().unwrap();
    Value::Constant(nb)
}

fn char_to_u8(c : char) -> u8 {
    let mut buf = [0; char::MAX_LEN_UTF8];
    c.encode_utf8(&mut buf);
    let c = buf[0];
    return c;
}

fn codegen_char(c : char) -> Value {
    let c = char_to_u8(c);
    Value::Constant(c as i64)
}

fn codegen_assign(codegen_context : &mut CodegenContext, lhs : &ExprAst, rhs : &ExprAst, assign_type : &Type) -> Result<Value, CodegenError> {
    // TODO : instead of this, just use a function that will be used for & to get the addr of an expr ?
    let mem_addr = match lhs {
        ExprAst::VarUse(var_ident) => {
            let var = codegen_context.get_var(var_ident.as_ref())?;
            let stack_offset = var.stack_offset.unwrap();
            mem_addr_from_stack_off(stack_offset)
        },
        _ => panic!("lvalue not implemented : {:?}", lhs),
    };
    let rhs = codegen_expr(codegen_context, rhs)?;

    let asm_type = asm_type_from_type(assign_type);
    emit_mov(codegen_context, &WriteVal::Mem(mem_addr), rhs.clone(), asm_type);

    Ok(rhs)
}

// TODO : need to add the type conversions (for ex when adding a constant that has been put in a 64 bit reg and a 32 bit add with a var)

// TODO : make it more general

fn codegen_cast_integer(codegen_context : &mut CodegenContext, val : Value, from_sign : Sign, from : &IntegerType, to_sign : Sign, to : &IntegerType) -> Value {
    // TODO : handle the sign
    match (from, to) {
        (IntegerType::Char, IntegerType::Int) => {
            let write_val = val.into_write_val(codegen_context);
            write_val.to_addressing_str(&mut codegen_context.value_buf, AsmType::Dword);
            write!(codegen_context.asm_buf, "\tmovzx {}, ", codegen_context.value_buf).unwrap();
            write_val.to_addressing_str(&mut codegen_context.value_buf, AsmType::Byte);
            writeln!(codegen_context.asm_buf, "{}", codegen_context.value_buf).unwrap();
            write_val.into()
        }
        _ => todo!(),
    }
}

fn codegen_cast(codegen_context : &mut CodegenContext, val : Value, from : &Type, to : &Type) -> Value {
    if from == to {
        return val;
    }
    match (from, to){
        (Type::Integer(from_sign, from), Type::Integer(to_sign, to)) => {
            codegen_cast_integer(codegen_context, val, *from_sign, from, *to_sign, to)
        }
        _ => todo!()
    }
}

fn codegen_div(codegen_context : &mut CodegenContext, lhs_value : Value, rhs_value : Value, div_type : AsmType, sign : Sign, res_reg : Reg, other_reg : Reg) -> Value {
    // TODO : can I optimize this ?
    let should_save_other_reg = codegen_context.used_regs[other_reg as usize] && !matches!(lhs_value, Value::Reg(r) if r == other_reg) && !matches!(rhs_value, Value::Reg(r) if r == other_reg);
    if should_save_other_reg {
        emit_single_op_instr(codegen_context, "push", &Value::Reg(other_reg), AsmType::Qword);
    }

    let should_save_res_reg = codegen_context.used_regs[res_reg as usize] && !matches!(lhs_value, Value::Reg(r) if r == res_reg) && !matches!(rhs_value, Value::Reg(r) if r == res_reg);
    if should_save_res_reg {
        emit_single_op_instr(codegen_context, "push", &Value::Reg(res_reg), AsmType::Qword);
    }
    codegen_context.mark_reg_as_used(res_reg);
    codegen_context.mark_reg_as_used(other_reg);
    

    let is_division = res_reg == Reg::Rax;
    match lhs_value {
        Value::Reg(Reg::Rax) if is_division => {},
        _ => {
            emit_mov(codegen_context, &WriteVal::Reg(Reg::Rax), lhs_value.clone(), div_type);
            if !matches!(lhs_value, Value::Reg(Reg::Rax) | Value::Reg(Reg::Rdx)){
                codegen_context.unused_value(lhs_value);
            }
        }
    }

    let instruction = match sign {
        Sign::Unsigned => {
            // make rdx all 0, doesn't need to do it use the qword type here, will entirely zero it with just dword, and make it a smaller instruction
            emit_binary_instr(codegen_context, "xor", &WriteVal::Reg(Reg::Rdx), &Value::Reg(Reg::Rdx), AsmType::Dword);
            "div"
        }
        Sign::Signed => {
            // sign extend to rdx
            let instr = match div_type {
                AsmType::Byte => "cbw",
                AsmType::Word => "cwd",
                AsmType::Dword => "cdq",
                AsmType::Qword => "cqo",
            };
            writeln!(codegen_context.asm_buf, "\t{}", instr).unwrap();
            "idiv"
        }
    };
    
    let rhs_reg = rhs_value.into_reg(codegen_context).unwrap();
    writeln!(codegen_context.asm_buf, "\t{} {}", instruction, rhs_reg.to_addressing_str(div_type)).unwrap();
    codegen_context.unused_value(Value::Reg(rhs_reg));

    let mut final_res_reg = res_reg;
    if should_save_other_reg {
        let new_res_reg = codegen_context.next_reg().unwrap();
        emit_mov(codegen_context, &WriteVal::Reg(new_res_reg),  Value::Reg(res_reg), div_type);
        final_res_reg = new_res_reg;
        emit_single_op_instr(codegen_context, "pop", &Value::Reg(res_reg), AsmType::Qword);
    }
    if should_save_other_reg{
        emit_single_op_instr(codegen_context, "pop", &Value::Reg(other_reg), AsmType::Qword);
    }
    codegen_context.used_regs[res_reg as usize] = should_save_res_reg;
    codegen_context.used_regs[other_reg as usize] = should_save_other_reg;
    codegen_context.used_regs[final_res_reg as usize] = true;
    Value::Reg(final_res_reg)
}

fn codegen_binop(codegen_context : &mut CodegenContext, lhs : &ExprAst, op : BinaryOp, rhs : &ExprAst, expr_type : &Type) -> Result<Value, CodegenError> {
    if op == BinaryOp::Equal {
        return codegen_assign(codegen_context, lhs, rhs, expr_type);
    }

    let mut lhs_val = codegen_expr(codegen_context, lhs)?;
    let mut rhs_val = codegen_expr(codegen_context, rhs)?;
    match (&lhs_val, &rhs_val){
        // TODO : add also mem
        (Value::Constant(_), Value::Reg(_)) => {
            mem::swap(&mut lhs_val, &mut rhs_val);
        }
        _ => {}
    }

    if let Value::Constant(nb) = rhs_val && nb > i32::MAX as i64 {
        // need this for if the immediate is bigger than 32 bits
        rhs_val = rhs_val.into_write_val(codegen_context).into();
    }

    // TODO : if types smaller than int (short or char), add a cast on the value to make them bigger (with movsx or movzx depending of signed or not)

    let reg_type = asm_type_from_type(expr_type);

    if op == BinaryOp::Div || op == BinaryOp::Rem {
        let (sign, _) = expr_type.as_integer_type().expect("expected an integer type"); // TODO : better error handling
        let (res_reg, other_reg) = match op {
            BinaryOp::Div => (Reg::Rax, Reg::Rdx),
            BinaryOp::Rem => (Reg::Rdx, Reg::Rax), 
            _ => unreachable!(),
        };
        return Ok(codegen_div(codegen_context, lhs_val, rhs_val, reg_type, sign, res_reg, other_reg));
    }

    let mut res_write_val = lhs_val.into_write_val(codegen_context);
    let instruction = match op {
        BinaryOp::Plus => "add",
        BinaryOp::Minus => "sub",
        BinaryOp::Mult => "imul",
        BinaryOp::Cmp | BinaryOp::NotEq | BinaryOp::Lower | BinaryOp::Upper | BinaryOp::LowerEqual | BinaryOp::UpperEqual => "cmp",
        BinaryOp::Equal | BinaryOp::Div | BinaryOp::Rem  => unreachable!(),
    };

    emit_binary_instr(codegen_context, instruction, &res_write_val, &rhs_val, reg_type);
    
    // TODO : need to change the comparisons depending if signed or not (currently is signed)
    // TODO : improve this code, so that when it is directly in a if condition, directly produce the jump
    let char_type = Type::Integer(Sign::Signed, IntegerType::Char);
    let int_type = Type::Integer(Sign::Signed, IntegerType::Int);
    match op {
        BinaryOp::Cmp => {
            emit_single_op_instr(codegen_context, "sete", &res_write_val.clone().into(), AsmType::Byte);
            res_write_val = codegen_cast(codegen_context, res_write_val.into(), &char_type, &int_type).into_write_val(codegen_context);
        },
        BinaryOp::Lower => {
            emit_single_op_instr(codegen_context, "setl", &res_write_val.clone().into(), AsmType::Byte);
            res_write_val = codegen_cast(codegen_context, res_write_val.into(), &char_type, &int_type).into_write_val(codegen_context);
        }
        BinaryOp::Upper => {
            emit_single_op_instr(codegen_context, "setg", &res_write_val.clone().into(), AsmType::Byte);
            res_write_val = codegen_cast(codegen_context, res_write_val.into(), &char_type, &int_type).into_write_val(codegen_context);
        }
        BinaryOp::LowerEqual => {
            emit_single_op_instr(codegen_context, "setle", &res_write_val.clone().into(), AsmType::Byte);
            res_write_val = codegen_cast(codegen_context, res_write_val.into(), &char_type, &int_type).into_write_val(codegen_context);
        }
        BinaryOp::UpperEqual => {
            emit_single_op_instr(codegen_context, "setge", &res_write_val.clone().into(), AsmType::Byte);
            res_write_val = codegen_cast(codegen_context, res_write_val.into(), &char_type, &int_type).into_write_val(codegen_context);
        }
        _ => {},
    }

    codegen_context.unused_value(rhs_val);

    Ok(res_write_val.into())
}

fn codegen_infix(codegen_context : &mut CodegenContext, op : Operator, val : &ExprAst, expr_type : &Type) -> Result<Value, CodegenError> {
    match (op, val){
        (Operator::Minus, &ExprAst::Number(nb)) => {
            let nb : i64 = (-nb).try_into().unwrap();
            return Ok(Value::Constant(nb));
        }
        _ => {}
    }

    let val = codegen_expr(codegen_context, val)?;

    let reg_type = asm_type_from_type(expr_type);

    match op {
        Operator::Minus => {
            emit_single_op_instr(codegen_context, "neg", &val, reg_type);
        }
        _ => unreachable!(), 
    }

    Ok(val)
}

fn codegen_postfix(codegen_context : &mut CodegenContext, val : &ExprAst, op : PostfixOp, expr_type : &Type) -> Result<Value, CodegenError> {
    // TODO : refactor this with the equal version of the code ?
    let mem_addr = match val {
        ExprAst::VarUse(var_ident) => {
            let var = codegen_context.get_var(var_ident.as_ref())?;
            let stack_offset = var.stack_offset.unwrap();
            mem_addr_from_stack_off(stack_offset)
        },
        _ => panic!("lvalue not implemented : {:?}", val),
    };
    let asm_type = asm_type_from_type(expr_type);

    let val = match op {
        PostfixOp::PlusPlus => {
            let reg = codegen_context.next_reg().unwrap();
            emit_mov(codegen_context, &WriteVal::Reg(reg), Value::Mem(mem_addr.clone()), asm_type);
            emit_binary_instr(codegen_context, "add", &WriteVal::Mem(mem_addr), &Value::Constant(1), asm_type);
            Value::Reg(reg)
        }
        PostfixOp::MinusMinus => {
            let reg = codegen_context.next_reg().unwrap();
            emit_mov(codegen_context, &WriteVal::Reg(reg), Value::Mem(mem_addr.clone()), asm_type);
            emit_binary_instr(codegen_context, "sub", &WriteVal::Mem(mem_addr), &Value::Constant(1), asm_type);
            Value::Reg(reg)
        }
    };
    Ok(val)
}

fn codegen_var_use(codegen_context : &mut CodegenContext, var_name : &str) -> Result<Value, CodegenError> {
    match var_name {
        "__func__" => {
            let str = codegen_context.current_fun_name.as_ref().unwrap().clone();
            return Ok(codegen_string(codegen_context, str.as_ref()));
        },
        _ => {},
    }
    
    let reg = codegen_context.next_reg().unwrap();
    let var = codegen_context.get_var(var_name)?;
    match var.stack_offset{
        Some(stack_offset) => {
            let var_type = &var.var_type;
            let mov_type = asm_type_from_type(var_type);
            emit_mov(codegen_context, &WriteVal::Reg(reg), Value::Mem(mem_addr_from_stack_off(stack_offset)), mov_type);
        },
        None => {
            // static functions
            writeln!(codegen_context.asm_buf, "\tlea {}, [rip+{}]", reg.to_addressing_str(AsmType::Qword), var_name).unwrap();
        }
    }
    
    Ok(Value::Reg(reg))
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

fn codegen_function_call(codegen_context : &mut CodegenContext, fun : &ExprAst, args : &[ExprAst]) -> Result<Value, CodegenError> {
    let mut args_values = args.iter().map(|arg| codegen_expr(codegen_context, arg)).collect::<Result<Box<_>, _>>()?;
    let args_types = args.iter().map(|arg| arg.get_type(&codegen_context.vars)).collect::<Box<_>>();
    let args_asm_types = args_types.iter().map(asm_type_from_type).collect::<Box<_>>();

    let expr_type = fun.get_type(&codegen_context.vars);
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
            let is_indirect_call = codegen_context.get_var(fun_name)?.stack_offset.is_some();
            if is_indirect_call{
                codegen_indirect_call(codegen_context, fun)?;
            } else {
                writeln!(codegen_context.asm_buf, "\tcall {}", fun_name).unwrap();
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
    codegen_context.strs_to_emit.push(Box::from(unescaped_str.as_str()));
    let label_str = format!(".Lstr{}", codegen_context.next_str_idx());
    label_str
}

fn codegen_string(codegen_context : &mut CodegenContext, str : &str) -> Value {
    let label_str = generate_string_const(codegen_context, str);
    let new_reg = codegen_context.next_reg().unwrap();
    let str_mem = MemAddr::Offset { reg: Reg::Rip, off: Offset::Label(label_str.into_boxed_str()) };
    emit_binary_instr(codegen_context, "lea", &WriteVal::Reg(new_reg), &Value::Mem(str_mem), AsmType::Qword);
    Value::Reg(new_reg)
}

fn codegen_sizeof(codegen_context : &CodegenContext, sizeof_arg : &SizeofArg) -> Value {
    let type_size = match sizeof_arg {
        SizeofArg::Type(t) => type_size(t),
        SizeofArg::Expr(e) => {
            type_size(&e.get_type(&codegen_context.vars))
        }
    };
    Value::Constant(type_size as i64)
}

fn codegen_expr(codegen_context : &mut CodegenContext, ast : &ExprAst) -> Result<Value, CodegenError> {
    let v = match ast {
        ExprAst::Number(nb) => codegen_number(*nb),
        ExprAst::Char(c) => codegen_char(*c),
        ExprAst::Sizeof(sizeof_arg) => codegen_sizeof(codegen_context, sizeof_arg),
        ExprAst::VarUse(var_name) => codegen_var_use(codegen_context, var_name)?,
        ExprAst::BinOp { lhs, op, rhs } => {
            let expr_type = ast.get_type(&codegen_context.vars);
            codegen_binop(codegen_context, lhs.as_ref(), *op, rhs.as_ref(), &expr_type)?
        },
        ExprAst::InfixOp { op, val } => {
            let expr_type = ast.get_type(&codegen_context.vars);
            codegen_infix(codegen_context, *op, val.as_ref(), &expr_type)?
        }
        ExprAst::PostfixOp { val, op } => {
            let expr_type = ast.get_type(&codegen_context.vars);
            codegen_postfix(codegen_context, val, *op, &expr_type)?
        }
        ExprAst::FunctionCall { fun, args } => {
            codegen_function_call(codegen_context, fun.as_ref(), args)?
        }
        ExprAst::String(str) => codegen_string(codegen_context, str),
        //_ => panic!("Unknown ast node : {:?}", ast),
    };
    Ok(v)
}

// TODO : should I add auto insert of return 0 for main

const RET_LABEL_PREFIX : &str = ".Lret";

fn codegen_return(codegen_context : &mut CodegenContext, val : &ExprAst) -> Result<(), CodegenError> {
    let val = codegen_expr(codegen_context, val)?;
    let mov_type = asm_type_from_type(&codegen_context.current_fun_return_type);
    emit_mov(codegen_context, &WriteVal::Reg(Reg::Rax), val.clone(), mov_type);
    writeln!(codegen_context.asm_buf, "\tjmp {}_{}", RET_LABEL_PREFIX, codegen_context.current_fun_name.as_ref().unwrap()).unwrap();
    codegen_context.unused_value(val);
    Ok(())
}

fn type_size_integer(integer_type : IntegerType) -> u32 {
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

fn asm_type_from_type_integer(t : IntegerType) -> AsmType{
    match t {
        IntegerType::Char => AsmType::Byte,
        IntegerType::Short => AsmType::Word,
        IntegerType::Int => AsmType::Dword,
        IntegerType::Long => AsmType::Qword
    }
}

fn asm_type_from_type(t : &Type) -> AsmType {
    match t {
        Type::Integer(_, i_t) => asm_type_from_type_integer(*i_t),
        Type::Function(_) | Type::Ptr { .. } => AsmType::Qword,
        Type::Void => panic!("trying to use a incomplete type : {:?}", t),
    }
}

fn mem_addr_from_stack_off(stack_offset : u32) -> MemAddr {
    MemAddr::Offset { reg: Reg::Rbp, off: Offset::Constant(-(stack_offset as i32)) }
}

fn codegen_var_decl(codegen_context : &mut CodegenContext, name : &str, var_type : &Type, val : &ExprAst) -> Result<(), CodegenError> {
    // TODO : add real scopes support (to reuse stack vars)

    let val = codegen_expr(codegen_context, val)?;
    let type_size = type_size(var_type);
    let stack_offset = codegen_context.get_var_stack_offset(type_size);
    codegen_context.add_var(Box::from(name), Var { 
        var_type: var_type.clone(), 
        stack_offset: Some(stack_offset),
    })?;
    

    let var_mem = WriteVal::Mem(mem_addr_from_stack_off(stack_offset));
    let mov_type = asm_type_from_type(var_type);
    emit_mov(codegen_context, &var_mem, val.clone(), mov_type);
    codegen_context.unused_value(val);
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
            writeln!(codegen_context.asm_buf, "{}:", else_label).unwrap();

            codegen_statement(codegen_context, else_body)?;

            end_label
        }
        None => if_false_label,
    };
    writeln!(codegen_context.asm_buf, "# after if {}", if_idx).unwrap();
    writeln!(codegen_context.asm_buf, "{}:", end_label).unwrap();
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
    let cond_label = codegen_context.next_label_str();
    writeln!(codegen_context.asm_buf, "# while condition {}", while_idx).unwrap();
    writeln!(codegen_context.asm_buf, "{}:", cond_label).unwrap();
    
    let condition_val = codegen_expr(codegen_context, condition)?;
    let condition_write_val = condition_val.clone().into_write_val(codegen_context);
    emit_binary_instr(codegen_context, "test", &condition_write_val, &condition_val, AsmType::Dword);
    let end_label = codegen_context.next_label_str();
    writeln!(codegen_context.asm_buf, "\tjz {}", end_label).unwrap(); // TODO : replace the test and jz these with more ergonomic like jump_if_false

    writeln!(codegen_context.asm_buf, "# while body {}", while_idx).unwrap();
    codegen_statement(codegen_context, while_body)?;

    writeln!(codegen_context.asm_buf, "\tjmp {}", cond_label).unwrap();

    writeln!(codegen_context.asm_buf, "# end while {}", while_idx).unwrap();
    writeln!(codegen_context.asm_buf, "{}:", end_label).unwrap();
    codegen_context.unused_value(condition_val);
    Ok(())
}

fn codegen_do_while(codegen_context : &mut CodegenContext, condition : &ExprAst, while_body : &StatementAst) -> Result<(), CodegenError> {
    let do_while_idx = codegen_context.next_idx();
    writeln!(codegen_context.asm_buf, "# do while body {}", do_while_idx).unwrap();
    let body_label = codegen_context.next_label_str();
    writeln!(codegen_context.asm_buf, "{}:", body_label).unwrap();
    codegen_statement(codegen_context, while_body)?;
    writeln!(codegen_context.asm_buf, "# do while condition {}", do_while_idx).unwrap();
    let condition_val = codegen_expr(codegen_context, condition)?;
    let condition_write_val = condition_val.clone().into_write_val(codegen_context);
    emit_binary_instr(codegen_context, "test", &condition_write_val, &condition_val, AsmType::Dword);
    writeln!(codegen_context.asm_buf, "\tjne {}", body_label).unwrap();
    writeln!(codegen_context.asm_buf, "# end do while {}", do_while_idx).unwrap();
    // TODO
    Ok(())
}

fn codegen_for(codegen_context : &mut CodegenContext, init : &StatementAst, condition : &ExprAst, change : &ExprAst, for_body : &StatementAst) -> Result<(), CodegenError> {
    let for_idx = codegen_context.next_idx();
    writeln!(codegen_context.asm_buf, "# for init {}", for_idx).unwrap();
    codegen_statement(codegen_context, init)?;

    let cond_label = codegen_context.next_label_str();
    writeln!(codegen_context.asm_buf, "# for condition {}", for_idx).unwrap();
    writeln!(codegen_context.asm_buf, "{}:", cond_label).unwrap();
    
    let condition_val = codegen_expr(codegen_context, condition)?;
    let condition_write_val = condition_val.clone().into_write_val(codegen_context);
    emit_binary_instr(codegen_context, "test", &condition_write_val, &condition_val, AsmType::Dword);
    let end_label = codegen_context.next_label_str();
    writeln!(codegen_context.asm_buf, "\tjz {}", end_label).unwrap();

    writeln!(codegen_context.asm_buf, "# for body {}", for_idx).unwrap();
    codegen_statement(codegen_context, for_body)?;

    writeln!(codegen_context.asm_buf, "# for change {}", for_idx).unwrap();

    let change_val = codegen_expr(codegen_context, change)?;

    writeln!(codegen_context.asm_buf, "\tjmp {}", cond_label).unwrap();

    writeln!(codegen_context.asm_buf, "# end for {}", for_idx).unwrap();
    writeln!(codegen_context.asm_buf, "{}:", end_label).unwrap();
    codegen_context.unused_value(change_val);
    codegen_context.unused_value(condition_val);
    Ok(())
}

fn codegen_label(codegen_context : &mut CodegenContext, name : &str){
    let label_idx = codegen_context.next_idx();
    let label_str = CodegenContext::label_from_idx(label_idx);
    codegen_context.goto_labels.insert(Box::from(name), label_idx);
    writeln!(codegen_context.asm_buf, "{}:", label_str).unwrap();
}

fn codegen_goto(codegen_context : &mut CodegenContext, name : &str) -> Result<(), CodegenError> {
    let label_idx = *codegen_context.goto_labels.get(name).ok_or_else(|| CodegenError::LabelNotFound(Box::from(name)))?;
    let label_str = CodegenContext::label_from_idx(label_idx);
    writeln!(codegen_context.asm_buf, "\tjmp {}", label_str).unwrap();
    Ok(())
}

fn codegen_statement(codegen_context : &mut CodegenContext, ast : &StatementAst) -> Result<(), CodegenError> {
    match ast {
        StatementAst::Return(val) => codegen_return(codegen_context, val),
        StatementAst::Var { name, var_type, val } => codegen_var_decl(codegen_context, name, var_type, val),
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
        StatementAst::Goto { label_name } => {
            codegen_goto(codegen_context, label_name)?;
            Ok(())
        }
    }
}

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
fn codegen_function(codegen_context : &mut CodegenContext, name : &str, body: &[StatementAst], return_type : &Type, args : &[Arg], is_variadic : bool) -> Result<(), CodegenError> {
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
        codegen_context.vars.insert(arg.name.clone(), Var { 
            var_type: arg.arg_type.clone(), 
            stack_offset: Some(stack_offset),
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
        codegen_context.vars.remove(&arg.name);
    }
    let vars_stack_size = codegen_context.max_stack_offset;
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
    if name == "main" {
        emit_binary_instr(codegen_context, "xor", &WriteVal::Reg(Reg::Rax), &Value::Reg(Rax), AsmType::Qword);
    }
    codegen_context.asm_buf.push_str("\tret\n");

    let args_type = args.iter().map(|arg| arg.arg_type.clone()).collect::<Box<[_]>>();
    codegen_context.vars.insert(Box::from(name), Var { var_type: Type::Function(Box::new(FunctionType {
        ret_type: return_type.clone(),
        args_type,
        is_variadic
    })), stack_offset: None });

    Ok(())
}

fn codegen_func_proto(codegen_context : &mut CodegenContext, name : &str, return_type : &Type, args : &[Arg], is_variadic : bool){
    let args_type = args.iter().map(|arg| arg.arg_type.clone()).collect::<Box<[_]>>();
    codegen_context.vars.insert(Box::from(name), Var { var_type: Type::Function(Box::new(FunctionType {
        ret_type: return_type.clone(),
        args_type,
        is_variadic,
    })), stack_offset: None });
}

fn codegen_global_var_init(codegen_context : &mut CodegenContext, cloned_init : ExprAst, var_type : &Type){
    match cloned_init {
        ExprAst::Number(nb) => {
            let integer_type = match var_type {
                Type::Integer(_, integer_type) => *integer_type,
                _ => panic!("invalid type {:?} for init : {:?}", var_type, cloned_init), // TODO : better error handling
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
        }, // TODO
        ExprAst::Char(c) => {
            let char_val = char_to_u8(c);
            writeln!(codegen_context.asm_buf, "\t.byte {}", char_val).unwrap();
        }, // TODO
        ExprAst::String(s) => {
            let label_str = generate_string_const(codegen_context, &s);
            writeln!(codegen_context.asm_buf, "\t.quad {}", label_str).unwrap();
        }, // TODO
        ExprAst::Sizeof(arg) => todo!(), // TODO
        _ => panic!("init not supported : {:?}", cloned_init), // TODO : better error handling
    }
}

fn codegen_global_var(codegen_context : &mut CodegenContext, name : &str, var_type : &Type, init : Option<&ExprAst>) -> Result<(), CodegenError> {
    writeln!(codegen_context.asm_buf, "\t.data").unwrap();
    writeln!(codegen_context.asm_buf, "\t.global {}", name).unwrap();
    writeln!(codegen_context.asm_buf, "{}:", name).unwrap();
    let init = match init {
        Some(init) => init,
        None => {
            // TODO : just zero
            let var_size = type_size(var_type);
            writeln!(codegen_context.asm_buf, "\t.zero {}", var_size).unwrap();
            return Ok(());
        }
    };
    let mut cloned_init = init.clone();
    optimize_expr(&mut cloned_init); // binop, infix, etc will be handled here
    codegen_global_var_init(codegen_context, cloned_init, var_type);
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