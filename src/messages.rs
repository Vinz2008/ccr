use std::ops::Range;

use ariadne::{ColorGenerator, Label, Report, ReportKind, Source};
use arrayvec::ArrayString;

use crate::lexer::LexerError;

struct BasicInfos<'a> {
    filename : &'a str,
    content : &'a str,
    range : Range<usize>,
}

fn print_error(basic_infos : &BasicInfos, message : &str, label : &str){
    let mut colors = ColorGenerator::new();
    let a = colors.next();
    Report::build(ReportKind::Error, (basic_infos.filename, basic_infos.range.clone()))
    .with_message(message)
    .with_label(
        Label::new((basic_infos.filename, basic_infos.range.clone())).with_message(label).with_color(a)
    )
    .finish().print((basic_infos.filename, Source::from(basic_infos.content))).unwrap();
}

fn make_char_printable(c : char) -> ArrayString<4> {
    let mut s = ArrayString::new();
    match c {
        '\n' => {
            s.push_str("\\n");
        },
        // TODO : add \t, etc support
        c => {
            s.push(c);
        }
    }
    s
}

pub(crate) fn print_lexer_error(lexer_err : LexerError, filename : &str, content : &str){
    let basic_infos = BasicInfos {
        filename: filename,
        content: content,
        range: 0..0, // TODO : make this work (will need to improve the parsing of the preprocess output with # [FILENAME] to count better the lines (also see when macros generate multi lines outputs))
    };
    let (message, label) = match lexer_err {
        LexerError::UnexpectedEof => {
            ("Unexpected end of file".to_string(), "Expected some following chars in the syntax, but the file has finished without it")
        }
        LexerError::WrongChar { expected, got } => {
            let expected_print = make_char_printable(expected);
            let got_print = make_char_printable(got);
            (format!("expected '{}' but got '{}'", expected_print, got_print), "You typed something wrong, fix it")
        }
        LexerError::UnexpectedChar(c) => {
            let c_print = make_char_printable(c);
            (format!("Unexpected char '{}'", c_print), "Remove this character now")
        }
        LexerError::UnknownOp(op) => {
            (format!("Unknown op '{}'", op), "This op is not a valid one") // TODO : suggest the nearest one
        },
        LexerError::TooLongNumber { nb } => {
            (format!("Too big number '{}'", nb), "This number is too lib for a literal (the biggest is the maximum of a signed 64 bit integer : 9223372036854775807)")
        }
        LexerError::WrongType(t) => {
            (format!("wrong type name : '{}'", t), "This type doesn't exist, either you mistyped the name, or you need to define/include the type")
        }
    };
    print_error(&basic_infos, &message, label);
}