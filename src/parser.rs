use std::collections::VecDeque;

use rustc_hash::FxHashMap;

use crate::{lexer::{Operator, Token}, types::{FloatKind, FunctionType, IntegerType, Sign, Type}};

#[derive(Debug)]
struct Typedef {
    type_val : Type,
    // TODO : add line infos ?
}

struct ParserContext {
    tokens : VecDeque<Token>,
    typedefs : FxHashMap<Box<str>, Typedef>,
}

#[derive(Debug)]
pub(crate) enum ParserError {
    WrongTok {
        got : Token,
        expected : Box<str>,
    },
    UnexpectedTok(Token),
    WrongUnaryOp(Operator),
    WrongBinOp(Operator),
    UnexpectedEof,
}

// TODO : refactor this ? (maybe make the lexer op a enum of these ?)

#[derive(Debug, Clone, Copy)]
pub(crate) enum PostfixOp {
    PlusPlus,
    MinusMinus,
}

impl TryFrom<Operator> for PostfixOp {
    type Error = ();

    fn try_from(value: Operator) -> Result<Self, Self::Error> {
        let postfix_op = match value {
            Operator::PlusPlus => PostfixOp::PlusPlus,
            Operator::MinusMinus => PostfixOp::MinusMinus,
            _ => return Err(()),
        };
        Ok(postfix_op)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum BinaryOp {
    Plus,
    Minus,
    Mult,
    Div,
    Rem,
    Cmp, // ==
    Equal, // =
    Lower, // <
    Upper,
    LowerEqual,
    UpperEqual,
    NotEq,
    BitwiseAnd,
    BitwiseOr,
    BitwiseXor,
    LeftShift,
    RightShift,
    LogicalAnd,
    LogicalOr,
}

impl TryFrom<Operator> for BinaryOp {
    type Error = ParserError;

    fn try_from(value: Operator) -> Result<Self, Self::Error> {
        let binary_op = match value {
            Operator::Plus => BinaryOp::Plus,
            Operator::Minus => BinaryOp::Minus,
            Operator::Mult => BinaryOp::Mult,
            Operator::Div => BinaryOp::Div,
            Operator::Rem => BinaryOp::Rem,
            Operator::Cmp => BinaryOp::Cmp,
            Operator::Equal => BinaryOp::Equal,
            Operator::Lower => BinaryOp::Lower,
            Operator::Upper => BinaryOp::Upper,
            Operator::LowerEqual => BinaryOp::LowerEqual,
            Operator::UpperEqual => BinaryOp::UpperEqual,
            Operator::NotEq => BinaryOp::NotEq,
            Operator::LogicalAnd => BinaryOp::LogicalAnd,
            Operator::LogicalOr => BinaryOp::LogicalOr,
            Operator::BitwiseAnd => BinaryOp::BitwiseAnd,
            Operator::BitwiseOr => BinaryOp::BitwiseOr,
            Operator::BitwiseXor => BinaryOp::BitwiseXor,
            Operator::LeftShift => BinaryOp::LeftShift,
            Operator::RightShift => BinaryOp::RightShift,
            _ => return Err(ParserError::WrongBinOp(value)),
        };
        Ok(binary_op)
    }
}

#[derive(Debug, Clone)]
pub(crate) enum SizeofArg {
    Type(Type),
    Expr(Box<ExprAst>),
}

// TODO : make it flat ? (is more optimized, but would make it more complicated to mutate it for peep hole opts)
#[derive(Debug, Clone)]
pub(crate) enum ExprAst {
    Number(i128),
    Float(f64),
    Char(char),
    BinOp {
        lhs : Box<ExprAst>,
        op : BinaryOp,
        rhs : Box<ExprAst>,
    },
    Ternary {
        cond : Box<ExprAst>,
        if_res : Box<ExprAst>,
        else_res : Box<ExprAst>,
    },
    PrefixOp {
        op : Operator,
        val : Box<ExprAst>,
    },
    PostfixOp {
        val : Box<ExprAst>,
        op : PostfixOp,
    },
    VarUse(Box<str>),
    String(Box<str>),
    FunctionCall {
        fun : Box<ExprAst>,
        args : Box<[ExprAst]>,
    },
    Sizeof(SizeofArg),
    Cast {
        cast_type : Type,
        expr : Box<ExprAst>,
    },
}


// TODO : separate this between real statements (the expresions that can be used here : if (a) [STATEMENT] and the block items, that include additionaly var decls, which can't be used in the if body without a block)

#[derive(Debug, Clone)]
pub(crate) enum StatementAst {
    Expr(ExprAst),
    Return(ExprAst),
    Var {
        name: Box<str>,
        var_type: Type,
        init : Option<ExprAst>,
    },
    If {
        condition : ExprAst,
        if_body : Box<StatementAst>,
        else_body : Option<Box<StatementAst>>,
    },
    While {
        condition : ExprAst,
        body : Box<StatementAst>,
    },
    DoWhile {
        condition : ExprAst,
        body : Box<StatementAst>,
    },
    For {
        init : Box<StatementAst>, // TODO : this should be either an init or expr
        condition : ExprAst,
        change : ExprAst,
        for_body : Box<StatementAst>,
    },
    Scope {
        body : Box<[StatementAst]>,
    },
    Label {
        name : Box<str>,
    },
    Goto {
        label_name : Box<str>,
    },
    Continue,
    Break,
}

#[derive(Debug)]
pub(crate) struct Arg {
    pub name : Box<str>,
    pub arg_type : Type,
}

#[derive(Debug)]
pub(crate) enum TopLevelAst {
    Function {
        name: Box<str>,
        args : Box<[Arg]>,
        body: Box<[StatementAst]>,
        return_type : Type,
        is_variadic : bool,
    },
    FuncProto {
        name: Box<str>,
        args : Box<[Arg]>,
        return_type : Type,
        is_variadic : bool,
    },
    Typedef {
        name : Box<str>,
        typedef_type : Type,
    },
    GlobalVar {
        name : Box<str>,
        var_type : Type,
        init : Option<ExprAst>, // for now use ExprAST, should I change it to a dedicated type ? (would complicate parsing code, either would make it generic or would need two versions)
    }
}

macro_rules! eat_token {
    ($expression:expr, $pattern:pat) => {
        {
            let tokens : &mut VecDeque<Token> = $expression;
            let tok = tokens.pop_front().ok_or(ParserError::UnexpectedEof)?;
            match tok {
                $pattern => tok,
                _ => return Err(ParserError::WrongTok { got : tok, expected : Box::from(stringify!($pattern))}),
            }
        }
    };
    ($expression:expr, $pattern:pat, $expr_ret:expr) => {
        {
            let tokens : &mut VecDeque<Token> = $expression;
            let tok = tokens.pop_front().ok_or(ParserError::UnexpectedEof)?;
            match tok {
                $pattern => $expr_ret,
                _ => return Err(ParserError::WrongTok { got : tok, expected : Box::from(stringify!($pattern))}),
            }
        } 
    }
}

#[inline(always)]
fn pass_token(tokens : &mut VecDeque<Token>) -> Result<Token, ParserError> {
    tokens.pop_front().ok_or(ParserError::UnexpectedEof)
}

#[derive(Debug, Clone, Copy)]
enum TypeWidth {
    Short,
    Long,
}

#[derive(Debug, Clone, Copy)]
enum BaseType {
    Char,
    Int,
}

fn parse_int_type(tokens : &mut VecDeque<Token>) -> Result<Type, ParserError>{
    let mut sign = None;
    let mut width = None;
    let mut base_type = None;
    while let Some(tok) = tokens.front() {
        match tok {
            Token::Signed => {
                pass_token(tokens)?;
                sign = Some(Sign::Signed);
            },
            Token::Unsigned => {
                pass_token(tokens)?;
                sign = Some(Sign::Unsigned);
            },
            Token::Short => {
                pass_token(tokens)?;
                width = Some(TypeWidth::Short);
            },
            Token::Long => {
                pass_token(tokens)?;
                width = Some(TypeWidth::Long);
            },
            Token::Int => {
                pass_token(tokens)?;
                base_type = Some(BaseType::Int);
            },
            Token::Char => {
                pass_token(tokens)?;
                base_type = Some(BaseType::Char);
            },
            _ => break,
        }
    }
    let default_sign = Sign::Signed;
    let parsed_type = match (width, base_type){
        (None, Some(BaseType::Int)) => Type::Integer(sign.unwrap_or(default_sign), IntegerType::Int),
        (Some(TypeWidth::Short), Some(BaseType::Int) | None) => Type::Integer(sign.unwrap_or(default_sign), IntegerType::Short),
        (Some(TypeWidth::Long), Some(BaseType::Int) | None) => Type::Integer(sign.unwrap_or(default_sign), IntegerType::Long),
        // TODO : what should be the default signedness for char ?
        (None, Some(BaseType::Char)) => Type::Integer(sign.unwrap_or(default_sign), IntegerType::Char),
        _ => panic!("invalid combination for type sign, width and type for an integer type : {:?}, {:?}, {:?}", sign, width, base_type) // TODO : do real error handling
    };
    Ok(parsed_type)
}

fn parse_type(context : &mut ParserContext) -> Result<Type, ParserError> {
    // TODO : make the const markers really work
    if let Some(Token::Const) = context.tokens.front() {
        pass_token(&mut context.tokens)?;
    }
    
    let tok = context.tokens.front().ok_or(ParserError::UnexpectedEof)?.clone();
    let mut parsed_type = match tok {
        Token::Signed | Token::Unsigned | Token::Short | Token::Long | Token::Int | Token::Char => parse_int_type(&mut context.tokens)?,
        Token::Float => {
            pass_token(&mut context.tokens)?;
            Type::Float(FloatKind::Float)
        },
        Token::Double => {
            pass_token(&mut context.tokens)?;
            Type::Float(FloatKind::Double)
        }
        Token::Void => {
            pass_token(&mut context.tokens)?;
            // TODO : should error if signedness is specified (signed or unsigned)
            Type::Void
        }
        Token::Identifier(s) => {
            pass_token(&mut context.tokens)?;
            match context.typedefs.get(&s){
                Some(t) => t.type_val.clone(),
                None => return Err(ParserError::UnexpectedTok(Token::Identifier(s))),
            }
        }
        _ => return Err(ParserError::UnexpectedTok(tok)),
    };
    while let Some(tok) = context.tokens.front() {
        match tok {
            Token::Operator(Operator::Mult) => {
                pass_token(&mut context.tokens)?;
                parsed_type = Type::Ptr(Box::new(parsed_type));
            },
            Token::Restrict => {
                pass_token(&mut context.tokens)?;
            }
            _ => break,
        }
    }
    Ok(parsed_type)
}

fn is_type_start(tok : &Token, context : &mut ParserContext) -> bool {
    match tok {
        Token::Char | Token::Const | Token::Double | Token::Float | Token::Int | Token::Long | Token::Short | Token::Signed | Token::Unsigned | Token::Void => true,
        Token::Identifier(s) if context.typedefs.contains_key(s) => true,
        _ => false,
    }
}

fn parse_sizeof(context : &mut ParserContext) -> Result<ExprAst, ParserError> {
    eat_token!(&mut context.tokens, Token::LeftParen);
    // TODO : generate a dedicated ast node instead ? (to improve error messages ? to then check the validity during codegen ? for ex sizeof(void) makes no sense)
    let tok = context.tokens.front().cloned();
    let sizeof_arg = match tok {
        Some(tok) if is_type_start(&tok, context) => {
            let t = parse_type(context)?;
            SizeofArg::Type(t)
        },
        _ => {
            let e = parse_expr(context)?;
            SizeofArg::Expr(Box::new(e))
        }
    };
    eat_token!(&mut context.tokens, Token::RightParen);
    Ok(ExprAst::Sizeof(sizeof_arg))
}

fn parse_identifier(context : &mut ParserContext, ident : Box<str>) -> Result<ExprAst, ParserError> {
    let expr = match ident.as_ref() {
        "sizeof" => parse_sizeof(context)?,
        _ => ExprAst::VarUse(ident),
    };
    Ok(expr)
}

fn parse_primary(context : &mut ParserContext) -> Result<ExprAst, ParserError> {
    let t = pass_token(&mut context.tokens)?;
    let e = match t {
        Token::Number(nb) => ExprAst::Number(nb),
        Token::FloatNb(f) => ExprAst::Float(f),
        Token::Identifier(ident) => parse_identifier(context, ident)?,
        Token::CharLit(c) => ExprAst::Char(c),
        Token::LeftParen => {
            let next_tok = context.tokens.front().ok_or(ParserError::UnexpectedEof)?.clone();
            if is_type_start(&next_tok, context){
                let cast_type = parse_type(context)?;
                eat_token!(&mut context.tokens, Token::RightParen);
                let expr = parse_expr(context)?;
                ExprAst::Cast {
                    cast_type,
                    expr: Box::new(expr),
                }
            } else {
                let expr = parse_expr(context)?;
                eat_token!(&mut context.tokens, Token::RightParen);
                expr
            }
        }
        Token::String(str) => ExprAst::String(str),
        _ => return Err(ParserError::UnexpectedTok(t)),
    };
    Ok(e)
}

fn parse_ternary(context : &mut ParserContext, condition : ExprAst) -> Result<ExprAst, ParserError> {
    eat_token!(&mut context.tokens, Token::QuestionMark);
    let if_res = parse_expr(context)?;
    eat_token!(&mut context.tokens, Token::Colon);
    let else_res = parse_expr(context)?;

    Ok(ExprAst::Ternary { 
        cond: Box::new(condition),
        if_res: Box::new(if_res), 
        else_res: Box::new(else_res),
    })
}

fn parse_postfix_inner(context : &mut ParserContext, expr : ExprAst) -> Result<ExprAst, ParserError>{
    let e = match context.tokens.front(){
        Some(Token::LeftParen) => {
            pass_token(&mut context.tokens)?;
            let mut is_first = true;
            let mut args = Vec::new();
            while let Some(t) = context.tokens.front() && !matches!(t, Token::RightParen) {
                if is_first {
                    is_first = false;
                } else {
                    eat_token!(&mut context.tokens, Token::Comma);
                }
                let arg = parse_expr(context)?;
                args.push(arg);
            }
            eat_token!(&mut context.tokens, Token::RightParen);
            ExprAst::FunctionCall { fun: Box::new(expr), args: args.into_boxed_slice() }
        }
        Some(Token::QuestionMark) => {
            parse_ternary(context, expr)?
        },
        Some(&Token::Operator(op)) => {
            let postfix_op = match op.try_into(){
                Ok(op) => op,
                Err(()) => return Ok(expr),
            };
            pass_token(&mut context.tokens)?;
            ExprAst::PostfixOp { val: Box::new(expr), op: postfix_op }
        }
        _ => expr,
    };
    Ok(e)
}

fn parse_postfix(context : &mut ParserContext) -> Result<ExprAst, ParserError> {
    let expr = parse_primary(context)?;
    parse_postfix_inner(context, expr)
}

fn parse_unary(context : &mut ParserContext) -> Result<ExprAst, ParserError> {
    if let Some(Token::Operator(op)) = context.tokens.front().cloned() {
        match op {
            Operator::Minus | Operator::BitwiseNot | Operator::PlusPlus | Operator::MinusMinus | Operator::Not => pass_token(&mut context.tokens)?,
            _ => return Err(ParserError::WrongUnaryOp(op)),
        };
        let expr = parse_postfix(context)?;
        Ok(ExprAst::PrefixOp { op, val: Box::new(expr) })
    } else {
        parse_postfix(context)
    }
}

fn get_prec(binop : BinaryOp) -> u8 {
    match binop {
        BinaryOp::Equal => 1,
        BinaryOp::LogicalOr => 2,
        BinaryOp::LogicalAnd => 3,
        BinaryOp::BitwiseOr => 4,
        BinaryOp::BitwiseXor => 5,
        BinaryOp::BitwiseAnd => 6,
        BinaryOp::Cmp | BinaryOp::NotEq => 7,
        BinaryOp::Lower | BinaryOp::Upper | BinaryOp::LowerEqual | BinaryOp::UpperEqual => 8,
        BinaryOp::LeftShift | BinaryOp::RightShift => 9,
        BinaryOp::Plus | BinaryOp::Minus => 10,
        BinaryOp::Mult | BinaryOp::Div | BinaryOp::Rem => 11,
    }
}

fn is_right_associative(binop : BinaryOp) -> bool {
    match binop {
        BinaryOp::Equal => true,
        BinaryOp::Plus | BinaryOp::Minus | BinaryOp::Mult | BinaryOp::Div 
        | BinaryOp::Rem | BinaryOp::Cmp | BinaryOp::NotEq | BinaryOp::Lower 
        | BinaryOp::Upper | BinaryOp::LowerEqual | BinaryOp::UpperEqual
        | BinaryOp::BitwiseAnd | BinaryOp::BitwiseOr | BinaryOp::BitwiseXor
        | BinaryOp::LeftShift | BinaryOp::RightShift
        | BinaryOp::LogicalAnd | BinaryOp::LogicalOr => false,
    }
}

fn parse_binop(context : &mut ParserContext, mut lhs : ExprAst, min_prec : u8) -> Result<ExprAst, ParserError> {
    let mut peek_tok = context.tokens.front().cloned();
    while let Some(Token::Operator(op)) = peek_tok {
        let binop = op.try_into()?;
        if get_prec(binop) < min_prec {
            break;
        }
        pass_token(&mut context.tokens)?;
        let op_prec = get_prec(binop);
        let mut rhs = parse_unary(context)?;
        peek_tok = context.tokens.front().cloned();

        while let Some(Token::Operator(op)) = peek_tok {
            let binop: BinaryOp = op.try_into()?;
            if get_prec(binop) <= op_prec && (!is_right_associative(binop) || get_prec(binop) != op_prec){
                break;
            }
            let increment = (get_prec(binop) > op_prec) as u8;
            rhs = parse_binop(context, rhs, op_prec + increment)?;
            peek_tok = context.tokens.front().cloned();
        }
        lhs = ExprAst::BinOp { 
            lhs: Box::new(lhs), 
            op: binop,
            rhs: Box::new(rhs) 
        };
    }
    Ok(lhs)
}

fn parse_expr(context : &mut ParserContext) -> Result<ExprAst, ParserError> {
    let lhs = parse_unary(context)?;
    parse_binop(context, lhs, 0)
}

#[derive(Default)]
struct VarDecl {
    name : Box<str>,
    arr_len : Option<u64>, // TODO : use this
    function_args_and_variadic : Option<(Vec<Type>, bool)>, // for (*a) case

}

// parse the var name that can be a, (*a), a[2], etc
fn _parse_var_name_decl(context : &mut ParserContext, var_decl : &mut VarDecl) -> Result<(), ParserError> {
    match context.tokens.pop_front() {
        Some(t) => {
            match t {
                Token::Identifier(s) => {
                    var_decl.name = s;
                },
                Token::LeftParen => {
                    // TODO : put all of this in separate function
                    eat_token!(&mut context.tokens, Token::Operator(Operator::Mult));
                    _parse_var_name_decl(context, var_decl)?;
                    eat_token!(&mut context.tokens, Token::RightParen);
                    eat_token!(&mut context.tokens, Token::LeftParen);
                    // TODO : really parse type args and get them (also need to change the var_type)
                    let mut args = Vec::new();
                    let mut is_variadic = false;
                    let mut is_first = true;
                    while let Some(t) = context.tokens.front() && !matches!(t, Token::RightParen) {
                        if is_first {
                            is_first = false;
                        } else {
                            eat_token!(&mut context.tokens, Token::Comma);
                        }
                        match context.tokens.front(){
                            Some(Token::ThreeDot) => {
                                is_variadic = true;
                                pass_token(&mut context.tokens)?;
                                break;
                            },
                            _ => {
                                let arg_type = parse_type(context)?;
                                args.push(arg_type);
                            },
                        }
                    }
                    eat_token!(&mut context.tokens, Token::RightParen);
                    var_decl.function_args_and_variadic = Some((args, is_variadic));
                }
                _ => return Err(ParserError::UnexpectedTok(t)),
            }
        },
        None => return Err(ParserError::UnexpectedEof),
    }
    Ok(())
}

fn parse_var_name_decl(context : &mut ParserContext) -> Result<VarDecl, ParserError>{
    let mut var_decl = VarDecl::default();
    _parse_var_name_decl(context, &mut var_decl)?;
    Ok(var_decl)
}

fn parse_var_decl(context : &mut ParserContext, mut var_type : Type) -> Result<StatementAst, ParserError> {
    let var_decl = parse_var_name_decl(context)?;
    let ident_str = var_decl.name;
    if let Some((args_type, is_variadic)) = var_decl.function_args_and_variadic {
        let fun_type = FunctionType { 
            ret_type: var_type,
            args_type: args_type.into_boxed_slice(),
            is_variadic,
        };
        var_type = Type::Ptr(Box::new(Type::Function(Box::new(fun_type))));
    }

    let val = match context.tokens.front().ok_or(ParserError::UnexpectedEof)? {
        Token::SemiColon => None,
        Token::Operator(Operator::Equal) => {
            pass_token(&mut context.tokens)?;
            let val = parse_expr(context)?;
            Some(val)
        }
        t => return Err(ParserError::UnexpectedTok(t.clone())),
    };
    

    Ok(StatementAst::Var { 
        name: ident_str, 
        var_type,
        init: val,
    })
}

fn parse_scope(context : &mut ParserContext) -> Result<StatementAst, ParserError> {
    eat_token!(&mut context.tokens, Token::LeftBrace);
    let mut body = Vec::new();
    while let Some(t) = context.tokens.front() && !matches!(t, Token::RightBrace) {
        body.push(parse_statement(context)?);
    }
    eat_token!(&mut context.tokens, Token::RightBrace);
    Ok(StatementAst::Scope { 
        body: body.into_boxed_slice(),
    })
}

fn parse_if(context : &mut ParserContext) -> Result<StatementAst, ParserError> {
    eat_token!(&mut context.tokens, Token::If);
    eat_token!(&mut context.tokens, Token::LeftParen);
    let condition = parse_expr(context)?;
    eat_token!(&mut context.tokens, Token::RightParen);

    let if_body = parse_statement(context)?;
    
    let mut else_body = None;
    if let Some(Token::Else) = context.tokens.front() {
        eat_token!(&mut context.tokens, Token::Else);
        let body = parse_statement(context)?;
        else_body = Some(Box::new(body));
    }
    
    Ok(StatementAst::If { 
        condition, 
        if_body: Box::new(if_body), 
        else_body, 
    })
}

fn parse_while(context : &mut ParserContext) -> Result<StatementAst, ParserError> {
    eat_token!(&mut context.tokens, Token::While);
    eat_token!(&mut context.tokens, Token::LeftParen);
    let condition = parse_expr(context)?;
    eat_token!(&mut context.tokens, Token::RightParen);

    let while_body = parse_statement(context)?;

    Ok(StatementAst::While { 
        condition, 
        body: Box::new(while_body),
    })
}

fn parse_do_while(context : &mut ParserContext) -> Result<StatementAst, ParserError> {
    eat_token!(&mut context.tokens, Token::Do);
    let do_while_body = parse_statement(context)?;
    
    eat_token!(&mut context.tokens, Token::While);
    eat_token!(&mut context.tokens, Token::LeftParen);
    let condition = parse_expr(context)?;
    eat_token!(&mut context.tokens, Token::RightParen);

    Ok(StatementAst::DoWhile { 
        condition, 
        body: Box::new(do_while_body) 
    })
}

fn parse_for(context : &mut ParserContext) -> Result<StatementAst, ParserError> {
    eat_token!(&mut context.tokens, Token::For);
    eat_token!(&mut context.tokens, Token::LeftParen);

    let init = parse_statement(context)?;
    let condition = parse_expr(context)?;
    eat_token!(&mut context.tokens, Token::SemiColon);
    let change = parse_expr(context)?;
    eat_token!(&mut context.tokens, Token::RightParen);
    let for_body = parse_statement(context)?;
    
    Ok(StatementAst::For { 
        init: Box::new(init), 
        condition,
        change ,
        for_body: Box::new(for_body),
    })
}

fn parse_goto(tokens : &mut VecDeque<Token>) -> Result<StatementAst, ParserError> {
    eat_token!(tokens, Token::Goto);
    let label_name = eat_token!(tokens, Token::Identifier(s), s);
    
    Ok(StatementAst::Goto {
        label_name,
    })
}

fn parse_statement(context : &mut ParserContext) -> Result<StatementAst, ParserError> {
    let t = context.tokens.front().ok_or(ParserError::UnexpectedEof)?.clone();
    let mut need_semicolon = true;
    let statement = match t {
        Token::Return => {
            pass_token(&mut context.tokens)?;
            StatementAst::Return(parse_expr(context)?)
        },
        tok if is_type_start(&tok, context) => {
            let t = parse_type(context)?;
            let t = t.clone();
            parse_var_decl(context, t)?
        },
        Token::If => {
            need_semicolon = false;
            parse_if(context)?
        },
        Token::While => {
            need_semicolon = false;
            parse_while(context)?
        }
        Token::For => {
            need_semicolon = false;
            parse_for(context)?
        }
        Token::Do => {
            parse_do_while(context)?
        }
        Token::LeftBrace => {
            need_semicolon = false;
            parse_scope(context)?
        }
        Token::Identifier(s) => {
            pass_token(&mut context.tokens)?;
            let e = match context.tokens.front(){
                Some(Token::Colon) => {
                    pass_token(&mut context.tokens)?;
                    return Ok(StatementAst::Label { name: s })
                },
                Some(_) => {
                    let id = parse_identifier(context, s)?;
                    let posfix = parse_postfix_inner(context, id)?;
                    parse_binop(context, posfix, 0)?
                } 
                None => parse_identifier(context, s)?,
            };
            StatementAst::Expr(e)
        }
        Token::Continue => {
            pass_token(&mut context.tokens)?;
            StatementAst::Continue
        }
        Token::Break => {
            pass_token(&mut context.tokens)?;
            StatementAst::Break
        }
        Token::Goto => {
            parse_goto(&mut context.tokens)?
        }
        _ => StatementAst::Expr(parse_expr(context)?),
    };
    if need_semicolon {
        eat_token!(&mut context.tokens, Token::SemiColon);
    }
    Ok(statement)
}

fn parse_fun_decl_inner(context : &mut ParserContext, ident_str : Box<str>, t : Type) -> Result<TopLevelAst, ParserError>{
    eat_token!(&mut context.tokens, Token::LeftParen);
    let mut args = Vec::new();
    let mut is_variadic = false;
    let mut is_first = true;
    while let Some(t) = context.tokens.front() && !matches!(t, Token::RightParen) {
        if is_first {
            is_first = false;
        } else {
            eat_token!(&mut context.tokens, Token::Comma);
        }
        match context.tokens.front(){
            Some(Token::ThreeDot) => {
                is_variadic = true;
                pass_token(&mut context.tokens)?;
                break;
            },
            _ => {
                let arg_type = parse_type(context)?;
                let arg_name = eat_token!(&mut context.tokens, Token::Identifier(s), s);
                args.push(Arg { name: arg_name, arg_type });
            },
        }
    }
    eat_token!(&mut context.tokens, Token::RightParen);
    match context.tokens.front(){
        Some(Token::SemiColon) => {
            eat_token!(&mut context.tokens, Token::SemiColon);
            return Ok(TopLevelAst::FuncProto { 
                name: ident_str,
                return_type: t, 
                args: args.into_boxed_slice(),
                is_variadic,
            });
        }
        Some(_) => {
            eat_token!(&mut context.tokens, Token::LeftBrace);
        }
        None => return Err(ParserError::UnexpectedEof),
    }

    let mut statements = Vec::new();
    while let Some(t) = context.tokens.front() && !matches!(t, Token::RightBrace) {
        statements.push(parse_statement(context)?);
    }
    eat_token!(&mut context.tokens, Token::RightBrace);
    Ok(TopLevelAst::Function { 
        name: ident_str, 
        body: statements.into_boxed_slice(),
        return_type: t,
        args: args.into_boxed_slice(),
        is_variadic,
    })
}

fn parse_global_var_inner(context : &mut ParserContext, ident_str : Box<str>, t : Type) -> Result<TopLevelAst, ParserError> {
    let tok = context.tokens.front().ok_or(ParserError::UnexpectedEof)?.clone();
    let var_init = match tok {
        Token::SemiColon => {
            pass_token(&mut context.tokens)?;
            None
        },
        Token::Operator(Operator::Equal) => {
            pass_token(&mut context.tokens)?;
            let init = parse_expr(context)?;
            eat_token!(&mut context.tokens, Token::SemiColon);
            Some(init)
        }
        _ => return Err(ParserError::UnexpectedTok(tok)), 
    };

    Ok(TopLevelAst::GlobalVar { 
        name: ident_str, 
        var_type : t,
        init: var_init,
    })
}

// TODO : add global var support
fn parse_top_level_decl(context : &mut ParserContext, t : Type) -> Result<TopLevelAst, ParserError> {
    let ident_str = eat_token!(&mut context.tokens, Token::Identifier(s), s);
    let tok = context.tokens.front().ok_or(ParserError::UnexpectedEof)?.clone();
    match tok {
        Token::LeftParen => parse_fun_decl_inner(context, ident_str, t),
        _ => parse_global_var_inner(context, ident_str, t),
    }
    
}

fn parse_typedef(context : &mut ParserContext) -> Result<TopLevelAst, ParserError> {
    // TODO : after moving type parsing to the parser stage, make the parse_type function also parse type declaration like struct { ... } to be used like typedef struct ... { ... } name;
    eat_token!(&mut context.tokens, Token::Typedef);
    let typedef_type = parse_type(context)?;
    let typedef_name = eat_token!(&mut context.tokens, Token::Identifier(s), s);
    context.typedefs.insert(typedef_name.clone(), Typedef { type_val: typedef_type.clone() });
    eat_token!(&mut context.tokens, Token::SemiColon);
    Ok(TopLevelAst::Typedef { 
        name: typedef_name, 
        typedef_type
    })
}

fn parse_top_level(context : &mut ParserContext) -> Result<TopLevelAst, ParserError> {
    let t = context.tokens.front().ok_or(ParserError::UnexpectedEof)?.clone();
    match t {
        tok if is_type_start(&tok, context) => {
            let t = parse_type(context)?;
            parse_top_level_decl(context, t)
        },
        Token::Typedef => {
            parse_typedef(context)
        }
        Token::Extern => {
            // TODO : after adding global vars, add flag to pass to specify extern
            pass_token(&mut context.tokens)?;
            parse_top_level(context)
        }
        _ => Err(ParserError::UnexpectedTok(t)),
    }
}

pub(crate) fn parse(tokens : VecDeque<Token>) -> Result<Vec<TopLevelAst>, ParserError> {
    let mut top_level = Vec::new();
    let mut context = ParserContext {
        tokens,
        typedefs: FxHashMap::default(),
    };
    while !context.tokens.is_empty(){
        top_level.push(parse_top_level(&mut context)?);
    }
    Ok(top_level)
}