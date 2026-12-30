use std::{collections::VecDeque, fmt::Write as _, iter::Peekable, str::Chars};

use arrayvec::ArrayString;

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
    Not, // !
    PlusPlus, // ++
    MinusMinus, // --
    BitwiseAnd, // &
    BitwiseOr, // |
    BitwiseXor, // ^
    BitwiseNot, // ~
    RightShift, // >>
    LeftShift, // <<
    LogicalAnd, // &&
    LogicalOr, // ||
}


#[derive(Debug, Clone)]
pub(crate) enum Token {
    Number(i128),
    FloatNb(f64),
    Operator(Operator),
    CharLit(char),
    LeftParen, // ( 
    RightParen, // )
    LeftBrace, // {
    RightBrace, // }
    SemiColon, // ;
    Comma, // ,
    Colon, // :
    ThreeDot, // ...
    QuestionMark,
    Return,
    If,
    Else,
    While,
    Do,
    For,
    Goto,
    Extern,
    Typedef,
    Char,
    Const,
    Double,
    Float,
    Int,
    Long,
    Short,
    Signed,
    Unsigned,
    Void,
    Restrict,
    Continue,
    Break,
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

const INT_BUF_LEN : usize = 19;
const FLOAT_BUF_LEN : usize = INT_BUF_LEN * 2 + 1;

fn lex_int_inner(context : &mut LexerContext) -> Result<ArrayString<INT_BUF_LEN>, LexerError> {
    let mut numbers = ArrayString::<INT_BUF_LEN>::new();
    let mut c = context.chars.peek().copied();
     while let Some('0'..='9') = c {
        let c_u = c.unwrap();
        pass_char(context)?;
        numbers.try_push(c_u).map_err(|_| LexerError::new(LexerErrData::TooLongNumber { nb: format!("{}{}", numbers, c_u).into_boxed_str() }, context))?;
        c = context.chars.peek().copied();
    }
    Ok(numbers)
}

fn parse_nb(numbers : &str) -> i128 {
    // TODO : optimize this by transforming to a smaller number like i64, i32, etc, if small (will it really optimize it ? test it)
    numbers.parse::<i128>().unwrap()
}

fn lex_int(context : &mut LexerContext) -> Result<i128, LexerError>{
    let numbers = lex_int_inner(context)?;

    let nb = parse_nb(&numbers);
    Ok(nb)
}


fn lex_nb(context : &mut LexerContext) -> Result<(), LexerError> {
    let numbers = lex_int_inner(context)?;
    let tok = if let Some('.') = context.chars.peek(){
        pass_char(context)?;
        // TODO : add checks (for too long decimal part) ? and check if the decimal part can't be longer than 19 chars ?
        let decimal_part = lex_int_inner(context)?;
        let mut float_buf = ArrayString::<FLOAT_BUF_LEN>::new();
        write!(&mut float_buf, "{}.{}", numbers, decimal_part).unwrap();
        let f = float_buf.parse::<f64>().unwrap();
        Token::FloatNb(f)
    } else {
        let nb = parse_nb(&numbers);
        Token::Number(nb)
    };
    context.tokens.push_back(tok);
    Ok(())
}

const BINOP_CHARS : &[char] = &[
    '+', '-', '*', '/', '=', '<', '>', '%', '.', '!', '&', '|', '^', '~'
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
    // special case for *, because there is sometimes it is used as * in types for pointers
    if let Some(&c) = context.chars.peek() && c == '*' {
        // TODO : make Operator::Mult Token::Star instead (because it is not only the mult op, it can also be for pointers)
        pass_char(context)?;
        context.tokens.push_back(Token::Operator(Operator::Mult));
        return Ok(());
    }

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
        "!" => Operator::Not,
        "++" => Operator::PlusPlus,
        "--" => Operator::MinusMinus,
        "&" => Operator::BitwiseAnd,
        "|" => Operator::BitwiseOr,
        "^" => Operator::BitwiseXor,
        "~" => Operator::BitwiseNot,
        "<<" => Operator::LeftShift,
        ">>" => Operator::RightShift,
        "&&" => Operator::LogicalAnd,
        "||" => Operator::LogicalOr,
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

// TODO : really return the attribute as a token, to then handle it
fn pass_attribute(context : &mut LexerContext) -> Result<(), LexerError>{
    while let Some(&c) = context.chars.peek() && c.is_whitespace(){
        pass_char(context)?;
    }
    eat_char(context, '(')?;
    let mut opened_paren = 1;
    while let Some(&c) = context.chars.peek(){
        pass_char(context)?;
        match c {
            '(' => {
                opened_paren += 1;
            },
            ')' => {
                if opened_paren == 0 {
                    return Err(LexerError::new(LexerErrData::UnexpectedChar(')'), context));
                }
                opened_paren -= 1;
                if opened_paren == 0 {
                    break;
                }
            },
            _ => {},
        }
    }
    if opened_paren != 0 {
        return Err(LexerError::new(LexerErrData::UnexpectedEof, context));
    }
    Ok(())
}


fn lex_identifier(context : &mut LexerContext) -> Result<(), LexerError>{
    let mut identifier = String::new();
    let mut c = context.chars.peek().copied();
    while let Some('a'..='z' | 'A'..='Z' | '_' | '0'..='9') = c {
        pass_char(context)?;
        identifier.push(c.unwrap());
        c = context.chars.peek().copied();
    }

    let tok = match identifier.as_str() {
        "char" => Token::Char,
        "short" => Token::Short,
        "int" => Token::Int,
        "long" => Token::Long,
        "const" => Token::Const,
        "unsigned" => Token::Unsigned,
        "void" => Token::Void,
        "float" => Token::Float,
        "double" => Token::Double,
        "signed" => Token::Signed,
        "return" => Token::Return,
        "if" => Token::If,
        "else" => Token::Else,
        "while" => Token::While,
        "do" => Token::Do,
        "for" => Token::For,
        "goto" => Token::Goto,
        "extern" => Token::Extern,
        "typedef" => Token::Typedef,
        "continue" => Token::Continue,
        "break" => Token::Break,
        "restrict" | "__restrict" => Token::Restrict,
        "__extension__" => return Ok(()),
        "__attribute__" | "__attribute" => return pass_attribute(context),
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
    if let Some('p') = context.chars.peek(){
        // is #pragma
        while let Some(c) = context.chars.peek() && *c != '\n' {
            pass_char(context)?;
        }
        eat_char(context, '\n')?;
        return Ok(());
    }
    eat_char(context, ' ')?;
    let nb = lex_int(context)?;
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
    let lit_char = lex_char_inner(context)?;
    let mut c = context.chars.peek().copied();
    while let Some(c_) = c && c_ != '\'' {
        pass_char(context)?;
        c = context.chars.peek().copied();
    }
    context.tokens.push_back(Token::CharLit(lit_char));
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
            '?' => single_char_tok(&mut lexer_context, Token::QuestionMark),
            '#' => lex_cpp_metadata(&mut lexer_context),
            '\'' => lex_char_lit(&mut lexer_context),
            '"' => lex_string(&mut lexer_context),
            _ => return Err(LexerError::new(LexerErrData::UnexpectedChar(c), &lexer_context)),
        }?
    }
    Ok(lexer_context.tokens)
}