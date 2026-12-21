use std::{fs, ops::Range};

use ariadne::{ColorGenerator, Label, Report, ReportKind, Source};
use arrayvec::ArrayString;

use crate::lexer::{LexerErrData, LexerError};

fn get_lines_pos(s : &str) -> Vec<usize> {
    let mut res = Vec::new();
    for (char_idx, c) in s.chars().enumerate() {
        if c == '\n' {
            res.push(char_idx);
        }
    }
    res
}

fn line_infos_to_range(lines_pos : &[usize], line_nb : u32) -> Range<usize> {
    // TODO : improve the range
    if line_nb == 0 {
        return 0..0; // is in the # 0 ... at the start
    }
    let start = (line_nb as usize).saturating_sub(2);
    let line_start = lines_pos[start]+1;
    let line_end = *lines_pos.get(start + 1).unwrap_or(&line_start);
    line_start..line_end
}

fn get_range(filename : &str, line_nb : u32) -> (Range<usize>, String) {
    let content = fs::read_to_string(filename).unwrap_or_else(|_| panic!("file no longer here {}", filename));
    let lines_pos = get_lines_pos(&content);
    let range = line_infos_to_range(&lines_pos, line_nb);
    (range, content)
}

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
    .finish().eprint((basic_infos.filename, Source::from(basic_infos.content))).unwrap();
}

fn make_char_printable(c : char) -> ArrayString<4> {
    let mut s = ArrayString::new();
    match c {
        '\n' => {
            s.push_str("\\n");
        },
        '\t' => {
            s.push_str("\\t");
        }
        '\r' => {
            s.push_str("\\r");
        }
        '\0' => {
            s.push_str("\\0");
        }
        c => {
            s.push(c);
        }
    }
    s
}

pub(crate) fn print_lexer_error(lexer_err : LexerError){
    let (range, content) = get_range(&lexer_err.filename, lexer_err.line_nb);
    let basic_infos = BasicInfos {
        filename: &lexer_err.filename,
        content: &content,
        range, // TODO : make this work (will need to improve the parsing of the preprocess output with # [FILENAME] to count better the lines (also see when macros generate multi lines outputs))
    };
    let (message, label) = match lexer_err.err_data {
        LexerErrData::UnexpectedEof => {
            ("Unexpected end of file".to_string(), "Expected some following chars in the syntax, but the file has finished without it")
        }
        LexerErrData::WrongChar { expected, got } => {
            let expected_print = make_char_printable(expected);
            let got_print = make_char_printable(got);
            (format!("expected '{}' but got '{}'", expected_print, got_print), "You typed something wrong, fix it")
        }
        LexerErrData::UnexpectedChar(c) => {
            let c_print = make_char_printable(c);
            (format!("Unexpected char '{}'", c_print), "Remove this character now")
        }
        LexerErrData::UnknownOp(op) => {
            (format!("Unknown op '{}'", op), "This op is not a valid one") // TODO : suggest the nearest one
        },
        LexerErrData::TooLongNumber { nb } => {
            (format!("Too big number '{}'", nb), "This number is too lib for a literal (the biggest is the maximum of a signed 64 bit integer : 9223372036854775807)")
        }
    };
    print_error(&basic_infos, &message, label);
}