use crate::{codegen::{CodegenError, Var, VarStorage, context::CodegenContext, regs::IntReg, values::{MemAddr, Offset}}, parser::ExprAst};

pub(crate) fn mem_addr_from_stack_off(stack_offset : u32) -> MemAddr {
    MemAddr::Offset { reg: IntReg::Rbp, off: Offset::Constant(-(stack_offset as i32)) }
}

pub(crate) fn get_var_mem_addr(var_name : &str, var : &Var) -> MemAddr {
    match var.storage {
        VarStorage::StackOff(stack_off) => mem_addr_from_stack_off(stack_off),
        VarStorage::GlobalVar => {
            MemAddr::Offset { reg: IntReg::Rip, off: Offset::Label(Box::from(var_name)) }
        }, // TODO
        VarStorage::Function => panic!(), // TODO : better error handling ?
    }
}

pub(crate) fn get_mem_addr_from_expr(codegen_context : &CodegenContext, expr : &ExprAst) -> Result<MemAddr, CodegenError> {
    let mem_addr = match expr {
        ExprAst::VarUse(var_ident) => {
            let var = codegen_context.get_var(var_ident.as_ref())?;
            get_var_mem_addr(var_ident, var)
        },
        _ => panic!("lvalue not implemented : {:?}", expr), // TODO : better error handling
    };
    Ok(mem_addr)
}