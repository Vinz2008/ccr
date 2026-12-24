use core::slice;
use std::{collections::hash_map::Entry, fmt::Write as _};

use arrayvec::ArrayString;
use rustc_hash::FxHashMap;

use crate::{codegen::{CodegenError, Scope, Var, asm_buf::AsmBuf, regs::{FloatReg, IntReg}, utils::TypeLayout, values::Value}, types::{IntegerType, Sign, Type}};

pub(crate) struct UsedRegs {
    pub used_int_regs : [bool; IntReg::Count as usize],
    pub used_float_regs : [bool; FloatReg::Count as usize],
}


pub(crate) struct Vars {
    // TODO : replace the local vars map with the scopes here (because a variable can be shadowed between scopes), will need to replace the hashset with a hashmap like here for the scopes
    pub local_vars : FxHashMap<Box<str>, Var>,
    pub global_vars : FxHashMap<Box<str>, Var>,
}

impl Vars {
    fn new() -> Vars {
        Vars { 
            local_vars: FxHashMap::default(), 
            global_vars: FxHashMap::default(),
        }
    }
}

impl Vars {
    fn add_local_var(&mut self, name : Box<str>, var : Var) -> Result<Box<str>, CodegenError> {
        let name = match self.local_vars.entry(name){
            Entry::Vacant(entry) => {
                let name = entry.key().clone();
                entry.insert(var);
                name
            }
            Entry::Occupied(entry) => return Err(CodegenError::VarAlreadyExists(entry.key().clone())),
        };
        Ok(name)
    }

    fn add_global_var(&mut self, name : Box<str>, var : Var) -> Result<(), CodegenError> {
        match self.global_vars.entry(name){
            Entry::Vacant(entry) => entry.insert(var),
            Entry::Occupied(entry) => return Err(CodegenError::VarAlreadyExists(entry.key().clone())),
        };
        Ok(())
    }

    pub(crate) fn get_var(&self, var_name : &str) -> Result<&Var, CodegenError> {
        if let Some(var) = self.local_vars.get(var_name) {
            return Ok(var);
        }
        if let Some(var) = self.global_vars.get(var_name) {
            return Ok(var);
        }
        Err(CodegenError::VarNotFound(Box::from(var_name)))
    }
}

// TODO : remove this after having the real string interner ?
pub(crate) struct StrsToEmit {
    // TODO : replace the two Box with a Rc ? (benchmark it)
    strs : Vec<Box<str>>,
    hashmap : FxHashMap<Box<str>, usize>,
}

impl StrsToEmit {
    fn new() -> StrsToEmit {
        StrsToEmit { 
            strs: Vec::new(), 
            hashmap: FxHashMap::default(),
        }
    }

    pub(crate) fn push(&mut self, str : Box<str>) -> String {
        let str_idx = match self.hashmap.entry(str.clone()){
            Entry::Occupied(entry) => *entry.get(),
            Entry::Vacant(entry) => {
                let str_idx = self.strs.len();
                self.strs.push(str);
                entry.insert(str_idx);
                str_idx
            }
        };
        format!(".Lstr{}", str_idx)
    }

    fn is_empty(&self) -> bool {
        self.strs.is_empty()
    }

    fn iter(&self) -> slice::Iter<'_, Box<str>>{
        self.strs.iter()
    }
}

pub(crate) struct FloatsToEmit {
    floats : Vec<f64>,
    hashmap : FxHashMap<u64, usize>,
}

// TODO : use ArrayString for these labels like for goto label
const FLOAT_LABEL_PREFIX : &str = ".Ldouble";

impl FloatsToEmit {
    fn new() -> FloatsToEmit {
        FloatsToEmit { 
            floats: Vec::new(), 
            hashmap: FxHashMap::default(),
        }
    }

    pub(crate) fn push(&mut self, f : f64) -> String {
        let float_idx = match self.hashmap.entry(f.to_bits()){
            Entry::Occupied(entry) => *entry.get(),
            Entry::Vacant(entry) => {
                let float_idx = self.floats.len();
                self.floats.push(f);
                entry.insert(float_idx);
                float_idx
            }
        };
        
        format!("{}{}", FLOAT_LABEL_PREFIX, float_idx)
    }

    fn is_empty(&self) -> bool {
        self.floats.is_empty()
    }

    fn iter(&self) -> slice::Iter<'_, f64> {
        self.floats.iter()
    }
}

pub(crate) struct CodegenContext {
    pub asm_buf : AsmBuf,
    pub value_buf : String,
    pub used_regs : UsedRegs,
    pub this_fun_used_regs : UsedRegs,
    pub vars : Vars,

    current_stack_offset : u32,
    max_stack_offset : u32,
    pub current_fun_name : Option<Box<str>>,
    pub current_fun_return_type : Type,
    next_idx : u32,
    scopes : Vec<Scope>,
    pub strs_to_emit : StrsToEmit,
    pub floats_to_emit : FloatsToEmit,
    pub goto_labels : FxHashMap<Box<str>, u32>,

    pub need_neg_mask_double : bool,
    pub need_neg_mask_float : bool,

    pub continue_label_idx : Option<u32>,
    pub break_label_idx : Option<u32>,
}

const fn init_used_regs() -> UsedRegs {
    let mut used_int_regs = [false; IntReg::Count as usize];
    used_int_regs[IntReg::Rbp as usize] = true;
    used_int_regs[IntReg::Rsp as usize] = true;
    used_int_regs[IntReg::Rip as usize] = true;

    let used_float_regs = [false; FloatReg::Count as usize];
    UsedRegs { 
        used_int_regs, 
        used_float_regs
    }
}

const LABEL_PREFIX : &str = ".LBB";
const LABEL_MAX_SIZE : usize = LABEL_PREFIX.len() + 10;

impl CodegenContext {
    pub(crate) fn new() -> CodegenContext {
        CodegenContext { 
            asm_buf: AsmBuf::new(),
            value_buf : String::with_capacity(3),
            used_regs: init_used_regs(),
            this_fun_used_regs: init_used_regs(),
            vars: Vars::new(),
            scopes: Vec::new(),
            current_stack_offset : 0,
            max_stack_offset: 0,
            current_fun_name: None,
            current_fun_return_type: Type::Integer(Sign::Signed, IntegerType::Int), // unused value
            next_idx: 0,
            strs_to_emit: StrsToEmit::new(),
            goto_labels: FxHashMap::default(),
            floats_to_emit: FloatsToEmit::new(),
            need_neg_mask_float: false,
            need_neg_mask_double: false,
            continue_label_idx: None,
            break_label_idx: None,
        }
    }

    pub(crate) fn mark_int_reg_as_used(&mut self, reg : IntReg){
        self.used_regs.used_int_regs[reg as usize] = true;
        self.this_fun_used_regs.used_int_regs[reg as usize] = true;
    }

    pub(crate) fn mark_float_reg_as_used(&mut self, reg : FloatReg){
        self.used_regs.used_float_regs[reg as usize] = true;
        self.this_fun_used_regs.used_float_regs[reg as usize] = true;
    }

    pub(crate) fn next_int_reg(&mut self) -> Option<IntReg> {
        for i in 0..(IntReg::Count as u8) {
            if !self.used_regs.used_int_regs[i as usize] {
                let reg = unsafe {
                    std::mem::transmute::<u8, IntReg>(i)
                };
                self.mark_int_reg_as_used(reg);
                return Some(reg);
            }
        }
        None
    }

    pub(crate) fn next_float_reg(&mut self) -> Option<FloatReg> {
        for i in 0..(FloatReg::Count as u8) {
            if !self.used_regs.used_float_regs[i as usize] {
                let reg = unsafe {
                    std::mem::transmute::<u8, FloatReg>(i)
                };
                self.mark_float_reg_as_used(reg);
                return Some(reg);
            }
        }
        None
    }

    pub(crate) fn next_idx(&mut self) -> u32 {
        let next = self.next_idx;
        self.next_idx += 1;
        next
    }

    pub(crate) fn label_from_idx(label_idx : u32) -> ArrayString<LABEL_MAX_SIZE> {
        let mut label_str = ArrayString::<LABEL_MAX_SIZE>::new();
        write!(&mut label_str, "{}{}", LABEL_PREFIX, label_idx).unwrap();
        label_str
    }

    pub(crate) fn next_label_str(&mut self) -> ArrayString<LABEL_MAX_SIZE> {
        let label_idx = self.next_idx();
        Self::label_from_idx(label_idx)
    }

    pub(crate) fn unused_value(&mut self, val : Value){
        match val {
            Value::IntReg(reg) => {
                let reg_idx = reg as usize;
                self.used_regs.used_int_regs[reg_idx] = false;
            },
            Value::FloatReg(reg) => {
                let reg_idx = reg as usize;
                self.used_regs.used_float_regs[reg_idx] = false;
            }
            _ => {},
        }
    }

    // TODO : align the stack offset to the alignement of the type
    pub(crate) fn get_var_stack_offset(&mut self, layout : TypeLayout) -> u32 {
        self.current_stack_offset += layout.size;
        self.current_stack_offset = self.current_stack_offset.next_multiple_of(layout.align);

        if self.current_stack_offset > self.max_stack_offset {
            self.max_stack_offset = self.current_stack_offset;
        }

        self.current_stack_offset
    }

    pub(crate) fn get_max_stack_offset(&self) -> u32 {
        self.max_stack_offset
    }

    pub(crate) fn add_local_var(&mut self, name : Box<str>, var : Var) -> Result<(), CodegenError> {
        let name = self.vars.add_local_var(name, var)?;
        self.last_scope().vars.insert(name);
        Ok(())
    }

    pub(crate) fn add_global_var(&mut self, name : Box<str>, var : Var) -> Result<(), CodegenError> {
        self.vars.add_global_var(name, var)
    }

    pub(crate) fn get_var(&self, var_name : &str) -> Result<&Var, CodegenError> {
        self.vars.get_var(var_name)
    }

    pub(crate) fn start_scope(&mut self){
        self.scopes.push(Scope::new(self.current_stack_offset));
    }

    pub(crate) fn end_scope(&mut self){
        let removed_scope = self.scopes.pop().expect("missing scope");
        for var in removed_scope.vars {
            self.vars.local_vars.remove(&var).unwrap();
        }
        self.current_stack_offset = removed_scope.old_stack_off;
    }

    pub(crate) fn start_function(&mut self, name : &str, return_type : &Type){
        self.current_fun_name = Some(Box::from(name));
        self.current_fun_return_type = return_type.clone();
        self.used_regs = init_used_regs();
        self.this_fun_used_regs = init_used_regs();
        self.asm_buf.current_fun = Some(String::new());
        self.goto_labels.clear();
    }

    pub(crate) fn end_function(&mut self) -> String {
        self.current_fun_name = None;
        self.current_stack_offset = 0;
        self.asm_buf.current_fun.take().unwrap()
    }

    pub(crate) fn last_scope(&mut self) -> &mut Scope {
        self.scopes.last_mut().unwrap()
    }

    pub(crate) const NEG_MASK_FLOAT_NAME : &str = ".Lneg_mask_float";
    pub(crate) const NEG_MASK_DOUBLE_NAME : &str = ".Lneg_mask_double";

    pub(crate) fn finish(&mut self){
        if !self.strs_to_emit.is_empty() {
            writeln!(self.asm_buf, ".section .rodata").unwrap();
            for (idx, str) in self.strs_to_emit.iter().enumerate() {
                writeln!(self.asm_buf, ".Lstr{}:", idx).unwrap();
                writeln!(self.asm_buf, "\t.asciz \"{}\"", str).unwrap();
            }
        }

        // TODO : deduplicate these (need to check it when adding it to the vec)
        // TODO : should I align these
        if !self.floats_to_emit.is_empty(){
            writeln!(self.asm_buf, ".section .rodata").unwrap();
            for (idx, &float) in self.floats_to_emit.iter().enumerate(){
                writeln!(self.asm_buf, "{}{}:", FLOAT_LABEL_PREFIX, idx).unwrap();
                writeln!(self.asm_buf, "\t.double {}", float).unwrap();
            }
        }

        if self.need_neg_mask_float || self.need_neg_mask_double {
            writeln!(self.asm_buf, ".section .rodata").unwrap();
            writeln!(self.asm_buf, ".align 16").unwrap();
            if self.need_neg_mask_float {
                writeln!(self.asm_buf, "{}:", CodegenContext::NEG_MASK_FLOAT_NAME).unwrap();
                let numbers = [-2147483648, 0, 0, 0];
                for nb in numbers {
                    writeln!(self.asm_buf, "\t.long {}", nb).unwrap();
                }
            }

            if self.need_neg_mask_double {
                writeln!(self.asm_buf, "{}:", CodegenContext::NEG_MASK_DOUBLE_NAME).unwrap();
                let numbers = [0, -2147483648, 0, 0];
                for nb in numbers {
                    writeln!(self.asm_buf, "\t.long {}", nb).unwrap();
                }
            }
        }
    }
}