use crate::{codegen::{Vars, type_layout}, parser::{BinaryOp, ExprAst}};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FunctionType {
    pub ret_type: Type,
    pub args_type : Box<[Type]>,
    pub is_variadic : bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sign {
    Signed,
    Unsigned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IntegerType {
    Char,
    Short,
    Int,
    Long,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FloatKind {
    Double,
    Float,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Type {
    Integer(Sign, IntegerType),
    Float(FloatKind),
    Function(Box<FunctionType>),
    Ptr(Box<Type>), // TODO : need to add char const*
    Void,
}

impl Type {
    pub(crate) fn into_function_type(self) -> Option<FunctionType> {
        match self {
            Type::Function(func_type) => Some(*func_type),
            Type::Ptr(func_type) => func_type.into_function_type(),
            _ => None,
        }
    }

    pub(crate) fn as_integer_type(&self) -> Option<(Sign, IntegerType)> {
        match self {
            Type::Integer(sign, i_t) => Some((*sign, *i_t)),
            _ => None,
        }
    }
}

fn guess_lit_nb_type(nb : i128) -> Type {
    // TODO : improve this so I can have u64 literals work
    if nb > i64::MAX as i128 {
        panic!("too big of a number : {}", nb);
    } else if nb < i64::MIN as i128 {
        panic!("too small of a number : {}", nb);
    }
    if nb > i32::MAX as i128 || nb < i32::MIN as i128 {
        Type::Integer(Sign::Signed, IntegerType::Long)
    } else {
        Type::Integer(Sign::Signed, IntegerType::Int)
    }
}

fn get_binop_type(lhs : &ExprAst, binop : BinaryOp, rhs : &ExprAst, vars : &Vars) -> Type {
    match binop {
        BinaryOp::Cmp => Type::Integer(Sign::Signed, IntegerType::Int),
        BinaryOp::Equal => lhs.get_type(vars),
        _ => {
            let lhs_type = lhs.get_type(vars);
            let rhs_type = rhs.get_type(vars);
            // TODO : better type checking
            // TODO : fix these unwrap
            let lhs_size = type_layout(&lhs_type).unwrap().size;
            let rhs_size = type_layout(&rhs_type).unwrap().size;
            let (max_type, max_type_size) = if rhs_size > lhs_size{
                (rhs_type, rhs_size)
            } else {
                (lhs_type, lhs_size)
            };
            let int_type = Type::Integer(Sign::Signed, IntegerType::Int);
            if type_layout(&int_type).unwrap().size > max_type_size {
                int_type
            } else {
                max_type
            }
        }
    }
}

fn get_prefix_type(val : &ExprAst, vars : &Vars) -> Type {
    val.get_type(vars)
}

fn get_postfix_type(val : &ExprAst, vars : &Vars) -> Type {
    val.get_type(vars)
}

// TODO : also check types (for ex in binops or if and else of ternary res)
fn get_ternary_type(if_res : &ExprAst, vars : &Vars) -> Type {
    if_res.get_type(vars)
}

fn get_function_call_type(fun : &ExprAst, vars : &Vars) -> Type {
    fun.get_type(vars).into_function_type().unwrap().ret_type
}

impl ExprAst {
    // TODO : use the whole context for vars ? (because also global vars)
    pub(crate) fn get_type(&self, vars : &Vars) -> Type {
        // TODO : need special handling here for the unary expr - and a static number (if found u32 and then need -, then it becomes a i64 ? check this)
        match self {
            ExprAst::Number(nb) => guess_lit_nb_type(*nb),
            ExprAst::Float(_) => Type::Float(FloatKind::Double),
            ExprAst::Char(_) => Type::Integer(Sign::Signed, IntegerType::Int),
            ExprAst::Sizeof(_) => Type::Integer(Sign::Unsigned, IntegerType::Long),
            ExprAst::VarUse(ident) => {
                match ident.as_ref() {
                    "__func__" | "__PRETTY_FUNCTION__" => Type::Ptr(Box::new(Type::Integer(Sign::Signed, IntegerType::Char))),
                    _ => vars.get_var(ident).ok().or_else(|| panic!("var not found : {}", ident)).unwrap().var_type.clone(),
                }
            }, // TODO : better error handling (with a TypeError ?)
            ExprAst::BinOp { lhs, op, rhs } => get_binop_type(lhs.as_ref(), *op, rhs.as_ref(), vars),
            ExprAst::Ternary { cond: _, if_res, else_res: _ } => get_ternary_type(if_res, vars),
            ExprAst::PrefixOp { op: _, val } => get_prefix_type(val.as_ref(), vars),
            ExprAst::PostfixOp { val, op: _ } => get_postfix_type(val.as_ref(), vars),
            ExprAst::FunctionCall { fun, args: _ } => get_function_call_type(fun.as_ref(), vars),
            ExprAst::String(_) => Type::Ptr(Box::new(Type::Integer(Sign::Signed, IntegerType::Char))),
            ExprAst::Cast { cast_type, expr: _ } => cast_type.clone(),
        }
    }
}