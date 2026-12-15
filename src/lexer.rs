use std::{collections::VecDeque, iter::Peekable, str::Chars};

use arrayvec::ArrayString;

use crate::types::{IntegerType, Sign, Type};

#[derive(Debug)]
pub(crate) enum LexerErrData {
    UnexpectedEof,
    WrongChar {
        expected : char,
        got : char,
    },
    UnexpectedChar(char),
    TooLongNumber {
        nb : Box<str>,
    },
    UnknownOp(Box<str>),
    WrongType(Box<str>),
}

#[derive(Debug)]
pub(crate) struct LexerError {
    pub err_data : LexerErrData, // TODO : box this ?
    pub line_nb : u32,
    pub filename : Box<str>,
}

impl LexerError {
    fn new(err_data : LexerErrData, context : &LexerContext) -> LexerError {
        LexerError { 
            err_data, 
            line_nb: context.line_nb,
            filename: context.filename.clone().into_boxed_str(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Operator {
    Plus,
    Minus,
    Mult,
    Div,
    Rem,
    Cmp, // ==
    NotEq, // !=
    Equal, // =
    Lower, // <
    Upper,
    LowerEqual,
    UpperEqual,
    PlusPlus, // ++
    MinusMinus, // --
}


#[derive(Debug, Clone)]
pub(crate) enum Token {
    Number(i128),
    Operator(Operator),
    Char(char),
    LeftParen, // ( 
    RightParen, // )
    LeftBrace, // {
    RightBrace, // }
    SemiColon, // ;
    Comma, // ,
    Colon, // :
    ThreeDot, // ...
    Return,
    If,
    Else,
    While,
    Do,
    For,
    Goto,
    Type(Type),
    Identifier(Box<str>), // TODO : replace by identifier using a string interner (use FxHashMap, https://github.com/Vinz2008/rustaml/blob/main/src/string_intern.rs or https://matklad.github.io/2020/03/22/fast-simple-rust-interner.html)
    String(Box<str>),
}

// TODO : add digraphs ? (<:, :>, <%, %>, etc)

fn pass_char(context : &mut LexerContext) -> Result<char, LexerError>{
    context.chars.next().ok_or(LexerError::new(LexerErrData::UnexpectedEof, context))
}

fn eat_char(context : &mut LexerContext, expected_c : char) -> Result<(), LexerError> {
    // TODO : improve simple usage of no data errors (or also with data) with for ex LexerError::unexpected_eof()
    let c = pass_char(context)?;
    if c != expected_c {
        return Err(LexerError::new(LexerErrData::WrongChar { expected: expected_c, got: c }, context));
    }
    Ok(())
}

fn lex_nb_inner(context : &mut LexerContext) -> Result<i128, LexerError>{
    let mut numbers = ArrayString::<19>::new();
    let mut c = context.chars.peek().copied();
    while let Some('0'..='9') = c {
        let c_u = c.unwrap();
        pass_char(context)?;
        numbers.try_push(c_u).map_err(|_| LexerError::new(LexerErrData::TooLongNumber { nb: format!("{}{}", numbers, c_u).into_boxed_str() }, context))?;
        c = context.chars.peek().copied();
    }

    // TODO : optimize this by transforming to a smaller number like i64, i32, etc, if small (will it really optimize it ? test it)
    let nb = numbers.as_str().parse::<i128>().unwrap();
    Ok(nb)
}

fn lex_nb(context : &mut LexerContext) -> Result<(), LexerError> {
    let nb = lex_nb_inner(context)?;
    context.tokens.push_back(Token::Number(nb));
    Ok(())
}

const BINOP_CHARS : &[char] = &[
    '+', '-', '*', '/', '=', '<', '%', '.', '!'
];

const MAX_OP_LEN : usize = 3;

fn lex_single_line_comment(context : &mut LexerContext) -> Result<(), LexerError>{
    while let Some(c) = context.chars.peek() && *c != '\n' {
        pass_char(context)?;
    }
    if let Some(c) = context.chars.peek() && *c == '\n' {
        pass_char(context)?;
    }
    Ok(())
}

fn lex_multi_line_comment(context : &mut LexerContext) -> Result<(), LexerError> {
    loop {
        if let Some('*') = context.chars.peek(){
            pass_char(context)?;
            if let Some('/') = context.chars.peek(){
                break;
            }
        } else {
            pass_char(context)?;
        }
    }
    Ok(())
}

fn lex_op(context : &mut LexerContext) -> Result<(), LexerError> {
    let mut binop : ArrayString<MAX_OP_LEN> = ArrayString::new();
    while let Some(&c) = context.chars.peek() && BINOP_CHARS.contains(&c){
        pass_char(context)?;
        binop.try_push(c).map_err(|_| LexerError::new(LexerErrData::UnknownOp(format!("{}{}", binop, c).into_boxed_str()), context))?;
    }
    let binop = match binop.as_ref() {
        "+" => Operator::Plus,
        "-" => Operator::Minus,
        "*" => Operator::Mult,
        "/" => Operator::Div,
        "%" => Operator::Rem,
        "==" => Operator::Cmp,
        "=" => Operator::Equal,
        "<" => Operator::Lower,
        ">" => Operator::Upper,
        "<=" => Operator::LowerEqual,
        ">=" => Operator::UpperEqual,
        "!=" => Operator::NotEq,
        "++" => Operator::PlusPlus,
        "--" => Operator::MinusMinus,
        "//" => {
            lex_single_line_comment(context)?;
            // context.line_nb += 1;
            return Ok(());
        }
        "/*" => {
            return lex_multi_line_comment(context);
        }
        "..." => {
            context.tokens.push_back(Token::ThreeDot);
            return Ok(());
        }
        // TODO : '.' operator
        op => return Err(LexerError::new(LexerErrData::UnknownOp(Box::from(op)), context)),
    };
    
    context.tokens.push_back(Token::Operator(binop));
    Ok(())
}

fn lex_identifier_inner(context : &mut LexerContext) -> Result<String, LexerError> {
    let mut identifier = String::new();
    let mut c = context.chars.peek().copied();
    while let Some('a'..='z' | 'A'..='Z' | '_' | '0'..='9') = c {
        pass_char(context)?;
        identifier.push(c.unwrap());
        c = context.chars.peek().copied();
    }
    Ok(identifier)
}

fn pass_space(context : &mut LexerContext) -> Result<(), LexerError> {
    while let Some(c) = context.chars.peek().copied() && c.is_whitespace() {
        pass_char(context)?;
    }
    Ok(())
}

// TODO : move the parsing of types to the parsing part

fn lex_identifier_for_type(context : &mut LexerContext) -> Result<String, LexerError> {
    pass_space(context)?;
    lex_identifier_inner(context)
}

// TODO : add const in the type (need to make Type a struct with a is_const bool and a type inner enum)
fn lex_type_inner(context : &mut LexerContext, ident : &str, is_const : bool, is_unsigned : bool) -> Result<Type, LexerError> {
    let sign = if is_unsigned {
        Sign::Unsigned
    } else {
        Sign::Signed
    };
    let mut res_type = match ident {
        "char" => Type::Integer(sign, IntegerType::Char),
        "short" => Type::Integer(sign, IntegerType::Short),
        "int" => Type::Integer(sign, IntegerType::Int),
        "long" => Type::Integer(sign, IntegerType::Long),
        "void" => Type::Void,
        _ => return Err(LexerError::new(LexerErrData::WrongType(Box::from(ident)), context)), // TODO : also support having just unsigned for the type
    };
    pass_space(context)?;
    while let Some('*') = context.chars.peek().copied(){
        res_type = Type::Ptr(Box::new(res_type));
        pass_char(context)?;
    }
    Ok(res_type)
}

fn _lex_type(context : &mut LexerContext, ident : &str, is_const : bool, is_unsigned : bool) -> Result<Type, LexerError> {
    match ident {
        "const" if !is_const => {
            let next_ident = lex_identifier_for_type(context)?;
            _lex_type(context, &next_ident, true, is_unsigned)
        },
        "unsigned" if !is_unsigned => {
            let next_ident = lex_identifier_for_type(context)?;
            _lex_type(context, &next_ident, is_const, true)
        }
        _ => {
            lex_type_inner(context, ident, is_const, is_unsigned)
        }
    }
}

fn lex_type(context : &mut LexerContext, ident : &str) -> Result<Type, LexerError> {
    _lex_type(context, ident, false, false)
}

fn lex_identifier(context : &mut LexerContext) -> Result<(), LexerError>{
    let identifier = lex_identifier_inner(context)?;
    let tok = match identifier.as_str() {
        "char" | "short" | "int" | "long" | "const" | "unsigned" | "void"  => Token::Type(lex_type(context, identifier.as_str())?), // TODO : add more types
        "return" => Token::Return,
        "if" => Token::If,
        "else" => Token::Else,
        "while" => Token::While,
        "do" => Token::Do,
        "for" => Token::For,
        "goto" => Token::Goto,
        _ => Token::Identifier(identifier.into_boxed_str()),
    };
    context.tokens.push_back(tok);
    Ok(())
}

fn single_char_tok(context : &mut LexerContext, tok : Token) -> Result<(), LexerError>{
    context.tokens.push_back(tok);
    pass_char(context)?;
    Ok(())
}

fn lex_cpp_metadata(context : &mut LexerContext) -> Result<(), LexerError>{
    // TODO : better parsing of this
    
    eat_char(context, '#')?;
    eat_char(context, ' ')?;
    let nb = lex_nb_inner(context)?;
    eat_char(context, ' ')?;
    eat_char(context, '\"')?;
    let mut filename = String::new();
    while let Some(c) = context.chars.peek() && *c != '\"' {
        let c = pass_char(context)?;
        filename.push(c);
    }
    eat_char(context, '\"')?;
    while let Some(c) = context.chars.peek() && *c != '\n' {
        pass_char(context)?;
    }
    eat_char(context, '\n')?;
    dbg!((&filename, nb));
    context.filename = filename;
    context.line_nb = nb.try_into().unwrap();
    Ok(())
}

// TODO : for the string case, could even search for the backlash in a quicker way (simd ? simd in 64 bits reg ?) to find quickly if there is \, and if not to have a fast path

fn lex_char_inner(context : &mut LexerContext) -> Result<char, LexerError> {
    let mut c = pass_char(context)?;
    if c == '\\' {
        let escape_c = pass_char(context)?;
        // TODO : could use a big table instead (would need to make mandatory chars here ascii, but then why not make the lexing be on bytes to not have decoding overhead)
        // TODO : \x and \o
        c = match escape_c {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            '0' => '\0',
            'a' => '\x07',
            'b' => '\x08',
            'f' => '\x0C',
            'v' => '\x0B',
            _ => escape_c,
        };
    }
    Ok(c)
}

fn lex_char_lit(context : &mut LexerContext) -> Result<(), LexerError>{
    eat_char(context, '\'')?;
    let c = lex_char_inner(context)?;
    context.tokens.push_back(Token::Char(c));
    eat_char(context, '\'')?;
    Ok(())
}

fn lex_string(context : &mut LexerContext) -> Result<(), LexerError>{
    eat_char(context, '\"')?;
    let mut str = String::new();
    let mut c = context.chars.peek().copied();
    while let Some(c_) = c && c_ != '"' {
        let lexed_char = lex_char_inner(context)?;
        str.push(lexed_char);
        c = context.chars.peek().copied();
    }
    eat_char(context, '\"')?;
    context.tokens.push_back(Token::String(str.into_boxed_str()));
    Ok(())
}

// TODO : add line infos to the tokens (should I make a token a struct ? should I have a separate VecDequeue for line infos ?)

struct LexerContext<'a> {
    chars : Peekable<Chars<'a>>,
    tokens : VecDeque<Token>,
    line_nb : u32,
    filename : String,
}

pub(crate) fn lex(s : &str) -> Result<VecDeque<Token>, LexerError> {
    let mut lexer_context = LexerContext {
        tokens: VecDeque::new(),
        line_nb: 1,
        chars: s.chars().peekable(),
        filename: String::new(),
    };
    while let Some(&c) = lexer_context.chars.peek() {
        if c.is_whitespace() {
            if c == '\n' {
                lexer_context.line_nb += 1;
                dbg!((&lexer_context.filename, lexer_context.line_nb));
            }
            pass_char(&mut lexer_context)?;
            continue;
        }
        match c {
            '0'..='9' => lex_nb(&mut lexer_context),
            c if BINOP_CHARS.contains(&c) => lex_op(&mut lexer_context),
            'a'..='z' | 'A'..='Z' | '_' => lex_identifier(&mut lexer_context),
            '(' => single_char_tok(&mut lexer_context, Token::LeftParen),
            ')' => single_char_tok(&mut lexer_context, Token::RightParen),
            '{' => single_char_tok(&mut lexer_context, Token::LeftBrace),
            '}' => single_char_tok(&mut lexer_context, Token::RightBrace),
            ',' => single_char_tok(&mut lexer_context, Token::Comma),
            ':' => single_char_tok(&mut lexer_context, Token::Colon),
            ';' => single_char_tok(&mut lexer_context, Token::SemiColon),
            '#' => lex_cpp_metadata(&mut lexer_context),
            '\'' => lex_char_lit(&mut lexer_context),
            '"' => lex_string(&mut lexer_context),
            _ => return Err(LexerError::new(LexerErrData::UnexpectedChar(c), &lexer_context)),
        }?
    }
    Ok(lexer_context.tokens)
}