use std::mem;

use crate::{lexer::Operator, options::OptLevel, parser::{BinaryOp, ExprAst, StatementAst, TopLevelAst}};

// for statements like 1; to be removed
fn expr_has_no_side_effects(e : &ExprAst) -> bool {
    match e {
        ExprAst::BinOp { lhs, op, rhs } => {
            *op != BinaryOp::Equal && expr_has_no_side_effects(lhs) && expr_has_no_side_effects(rhs)
        },
        ExprAst::Ternary { cond, if_res, else_res } => {
            expr_has_no_side_effects(cond) && expr_has_no_side_effects(if_res) && expr_has_no_side_effects(else_res)
        }
        ExprAst::Cast { cast_type: _, expr } => expr_has_no_side_effects(expr),
        ExprAst::Number(_) | ExprAst::Float(_) | ExprAst::Char(_) | ExprAst::VarUse(_) | ExprAst::String(_) | ExprAst::Sizeof(_) => true,
        ExprAst::FunctionCall { .. } | ExprAst::PrefixOp { .. } | ExprAst::PostfixOp { .. } => false,
    }
}

// TODO : add peep hole optimizations (for ex, when knowing only the rhs of a division that would be 2, then do >> 2)

// need to really not create double side effects (other peepholes optimizations like a * 2 -> a + a need to be done in codegen)
// TODO : for this, should I check types of the other and lhs so that it is int (could it be float ?)
fn peephole_binop(lhs : &ExprAst, op : BinaryOp, rhs : &ExprAst) -> Option<ExprAst> {
    match (lhs, op, rhs){
        (other, BinaryOp::Plus, ExprAst::Number(0)) 
        | (ExprAst::Number(0), BinaryOp::Plus, other)
        | (other, BinaryOp::Minus, ExprAst::Number(0))
        | (ExprAst::Number(0), BinaryOp::Minus, other) => Some(other.clone()),
        
        (_, BinaryOp::Mult, ExprAst::Number(0))
        |  (ExprAst::Number(0), BinaryOp::Mult, _) => Some(ExprAst::Number(0)),

        (other, BinaryOp::Mult, ExprAst::Number(1))
        |  (ExprAst::Number(1), BinaryOp::Mult, other) => Some(other.clone()),

        (lhs, BinaryOp::Div, ExprAst::Number(1)) => Some(lhs.clone()),
        
        (_, BinaryOp::Rem, ExprAst::Number(1)) => Some(ExprAst::Number(0)),

        (lhs, BinaryOp::Mult, ExprAst::Number(nb)) => {
            if *nb > 0 && (*nb as u128).is_power_of_two() {
                let shift = (*nb as u128).ilog2();
                let shift = ExprAst::BinOp { 
                    lhs: Box::new(lhs.clone()), 
                    op: BinaryOp::LeftShift, 
                    rhs: Box::new(ExprAst::Number(shift as i128)), 
                };
                Some(shift)
            } else {
                None
            }
        }
        // TODO : do the same for division, do the shift (but depend on the sign ?)
        _ => None
    }
}

fn i128_to_bool(nb : i128) -> bool {
    nb != 0
}

fn optimize_binop(binop_expr : &mut ExprAst){
    let res = match binop_expr {
        ExprAst::BinOp { lhs, op, rhs } => {
            let op = *op;
            optimize_expr(rhs);
            if op == BinaryOp::Equal {
                return;
            }
            optimize_expr(lhs);

            // TODO : really work with signedness and types sizes for every operation
            match (lhs.as_ref(), rhs.as_ref()){
                (&ExprAst::Number(nb_lhs), &ExprAst::Number(nb_rhs)) => {
                    let res = match op {
                        BinaryOp::Plus => nb_lhs + nb_rhs, // TODO : check for wrap around when the expressions are unsigned (when ? maybe when it wouldn't be even possible to have a number this large with signed ? for ex i64::MAX < nb < u64::MAX)
                        BinaryOp::Minus => nb_lhs - nb_rhs,
                        BinaryOp::Mult => nb_lhs * nb_rhs,
                        BinaryOp::Div => nb_lhs / nb_rhs, // TODO : check for division by 0 here (should also add a check somewhere else because the warning should also be there when optimizations are disabled, but where ? parsing ? codegen ? another checker pass ?)
                        BinaryOp::Rem => nb_lhs % nb_rhs, // TODO : check for division by 0 here 
                        BinaryOp::Cmp => (nb_lhs == nb_rhs) as i128,
                        BinaryOp::NotEq => (nb_lhs != nb_rhs) as i128,
                        BinaryOp::Lower => (nb_lhs < nb_rhs) as i128,
                        BinaryOp::Upper => (nb_lhs > nb_rhs) as i128,
                        BinaryOp::LowerEqual => (nb_lhs <= nb_rhs) as i128,
                        BinaryOp::UpperEqual => (nb_lhs >= nb_rhs) as i128,
                        BinaryOp::BitwiseAnd => (nb_lhs as u128 & nb_rhs as u128) as i128,
                        BinaryOp::BitwiseOr => (nb_lhs as u128 | nb_rhs as u128) as i128,
                        BinaryOp::BitwiseXor => (nb_lhs as u128 ^ nb_rhs as u128) as i128,
                        BinaryOp::LeftShift => ((nb_lhs as u128) << nb_rhs as u128) as i128,
                        BinaryOp::RightShift => ((nb_lhs as u128) >> nb_rhs as u128) as i128,
                        BinaryOp::LogicalAnd => (i128_to_bool(nb_lhs) && i128_to_bool(nb_rhs)) as i128,
                        BinaryOp::LogicalOr => (i128_to_bool(nb_lhs) || i128_to_bool(nb_rhs)) as i128,
                        BinaryOp::Equal => unreachable!(),
                    };
                    Some(res)
                },
                _ => {
                    if let Some(expr) = peephole_binop(lhs, op, rhs) {
                        *binop_expr = expr;
                    }
                    None
                },
            }
        }
        _ => unreachable!(),
    };
    if let Some(res) = res {
        *binop_expr = ExprAst::Number(res);
    }
}

fn optimize_prefix_op(prefix_expr : &mut ExprAst){
    let res = match prefix_expr {
        ExprAst::PrefixOp { op, val } => {
            let op = *op;
            optimize_expr(val);
            match val.as_ref() {
                &ExprAst::Number(val) => {
                    let res = match op {
                        Operator::Minus => -val,
                        Operator::BitwiseNot => !val,
                        _ => unreachable!(),
                    };
                    Some(res)
                },
                _ => None,
            }
        }
        _ => unreachable!(),
    };
    if let Some(res) = res {
        *prefix_expr = ExprAst::Number(res);
    }
}

pub(crate) fn optimize_expr(expr : &mut ExprAst){
    match expr {
        ExprAst::Number(_) | ExprAst::Char(_) | ExprAst::Float(_) => {},
        ExprAst::BinOp { .. } => optimize_binop(expr),
        ExprAst::PrefixOp { .. } => optimize_prefix_op(expr),
        ExprAst::PostfixOp { val, op: _ } => {
            optimize_expr(val.as_mut());
        },
        ExprAst::VarUse(_) | ExprAst::String(_) => {},
        ExprAst::Cast { cast_type: _, expr } => {
            // TODO : should I remove the expr if cast is void ?
            optimize_expr(expr);
        }
        ExprAst::FunctionCall { fun: _, args } => {
            for arg in args {
                optimize_expr(arg);
            }
        }
        ExprAst::Ternary { cond, if_res, else_res } => {
            optimize_expr(cond);
            let b = get_const_bool(cond);
            if let Some(b) = b {
                if b {
                    optimize_expr(if_res);
                    *expr = if_res.as_ref().clone();
                } else {
                    optimize_expr(else_res);
                    *expr = else_res.as_ref().clone();
                }
            } else {
                optimize_expr(if_res);
                optimize_expr(else_res);
            }
        }
        ExprAst::Sizeof(_) => {}, // TODO : should I in optimizations also replace the sizeof to help optimize cases like 5 * sizeof(int)
    }
}


#[derive(Debug, Clone, Copy, PartialEq)]
enum StatementChange {
    DoNothing,
    Remove,
}

fn remove_statement(statement : &mut StatementAst){
    *statement = StatementAst::Scope { body: Box::new([]) }
}

fn get_const_bool(expr : &ExprAst) -> Option<bool> {
    match expr {
        ExprAst::Number(nb) => Some(i128_to_bool(*nb)),
        _ => None,
    }
}

fn optimize_statement(statement : &mut StatementAst) -> StatementChange {
    match statement {
        StatementAst::Expr(e) => {
            if expr_has_no_side_effects(e){
                return StatementChange::Remove;
            }
        }
        StatementAst::Return(e) => optimize_expr(e),
        StatementAst::Var { name: _, var_type: _, init: val } => {
            if let Some(val) = val {
                optimize_expr(val);
            }
        },
        StatementAst::If { condition, if_body, else_body } => {
            optimize_expr(condition);
            let if_change = optimize_statement(if_body);
            let else_change = match else_body {
                Some(else_body) => optimize_statement(else_body),
                None => StatementChange::DoNothing,
            };
            if else_change == StatementChange::Remove {
                *else_body = None;
            }
            if if_change == StatementChange::Remove && else_body.is_none() && expr_has_no_side_effects(condition){
                return StatementChange::Remove;
            }
            if if_change == StatementChange::Remove {
                remove_statement(if_body);
            }
            // TODO : move the evaluation of the bool before the optimization of each branch to not do additional work for nothing
            let b = get_const_bool(condition);
            if let Some(b) = b {
                let new_statement = if b {
                    if_body.as_ref().clone() // TODO : optimize this ?
                } else {
                    match else_body.take(){
                        Some(else_body) => *else_body,
                        None => return StatementChange::Remove,
                    }
                };
                *statement = new_statement;
            }
        }
        StatementAst::While { condition, body } | StatementAst::DoWhile { condition, body } => {
            optimize_expr(condition);
            let b = get_const_bool(condition);
            if let Some(b) = b && !b && expr_has_no_side_effects(condition) {
                return StatementChange::Remove;
            }
            
            let body_change = optimize_statement(body);
            if body_change == StatementChange::Remove && expr_has_no_side_effects(condition){
                return StatementChange::Remove;
            }
            if body_change == StatementChange::Remove {
                remove_statement(body);
            }
        }
        StatementAst::For { init, condition, change, for_body } => {
            let init_change = optimize_statement(init);
            optimize_expr(condition);
            optimize_expr(change);
            let for_change = optimize_statement(for_body);
            if init_change == StatementChange::Remove && expr_has_no_side_effects(condition) && expr_has_no_side_effects(change) && for_change == StatementChange::Remove {
                return StatementChange::Remove;
            }
            if init_change == StatementChange::Remove {
                remove_statement(init);
            }
            if for_change == StatementChange::Remove {
                remove_statement(for_body);
            }
        }
        StatementAst::Scope { body } => {
            let mut is_all_removed = true;
            let mut idx_to_remove = Vec::new();
            for (idx, s) in body.iter_mut().enumerate() {
                let statement_change = optimize_statement(s);

                if statement_change != StatementChange::Remove {
                    is_all_removed = false;
                } else {
                    idx_to_remove.push(idx);
                }
            }
            if is_all_removed {
                return StatementChange::Remove;
            }
            let mut body_vec = mem::take(body).into_vec();
            for &idx in idx_to_remove.iter().rev() {
                body_vec.remove(idx);
            }
            *body = body_vec.into_boxed_slice();
        }
        StatementAst::Label { .. } | StatementAst::Goto { .. } | StatementAst::Continue | StatementAst::Break => {}
    }
    StatementChange::DoNothing
}


fn optimize_function(statements : &mut Box<[StatementAst]>){
    let mut idx_to_remove = Vec::new();
    for (idx, statement) in statements.iter_mut().enumerate() {
        let statement_change = optimize_statement(statement);
        if statement_change == StatementChange::Remove {
            idx_to_remove.push(idx);
        }
    }
    
    if !idx_to_remove.is_empty(){
        let mut statements_vec = mem::take(statements).into_vec();
        for &idx in idx_to_remove.iter().rev(){
            statements_vec.remove(idx);
        }
        *statements = statements_vec.into_boxed_slice();
    }
    
}

pub(crate) fn optimize(ast : &mut Vec<TopLevelAst>, opt_level : OptLevel){
    if opt_level == OptLevel::O0 {
        return;
    }
    for a in ast {
        match a {
            TopLevelAst::Function { name: _, args: _, body, return_type: _, is_variadic: _ } => {
                optimize_function(body);
            }
            TopLevelAst::FuncProto { .. } | TopLevelAst::Typedef { .. } | TopLevelAst::GlobalVar { .. } => {},
        }
    }
}