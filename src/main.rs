use std::{ffi::OsString, fs, path::PathBuf, process::ExitCode};

use crate::{assembler::assemble, codegen::codegen, lexer::lex, linker::link, messages::print_lexer_error, optimizer::optimize, options::{OptLevel, parse_options}, parser::parse, preprocessor::preprocess};

mod options;
mod preprocessor;
mod lexer;
mod parser;
mod types;
mod optimizer;
mod codegen;
mod assembler;
mod linker;
mod messages;

// TODO : intern strings (benchmark performance)
// TODO : use a arena allocator (https://crates.io/crates/bumpalo or https://crates.io/crates/blink-alloc)
// TODO : maybe test something like compact_str ?
// TODO : depending on the type of the errors and returns, should I box the errors ? (especially when the normal error is small for ex (), but really benchmark it to see if it changes something)

// TODO : null expressions ? ( for ex : while (1) ; )
// TODO : add switch
// TODO : add casts
// TODO : add structs
// TODO : add arrays
// TODO : add variadics
// TODO : add comma operators (will it create problems when parsing function args ?)
// TODO : add IR (need to use emit functions for each IR instructions that will be added, then just replace the calls with adding the IR instruction, and then doing the codegen after)

fn main() -> ExitCode {
    let options = parse_options();
    let contents = fs::read_to_string(&options.source_file).unwrap();
    let preprocessed_contents = preprocess(&options.source_file, &contents);
    let tokens = match lex(&preprocessed_contents){
        Ok(tokens) => tokens,
        Err(mut e) => {
            if e.filename.as_ref() == "<stdin>" {
                e.filename = options.source_file.to_string().into_boxed_str();
            }
            print_lexer_error(e);
            return ExitCode::FAILURE;
        },
    };
    // TODO : make these debug printing (add a flag for ti)
    println!("[{}:{}:{}] {} = {:#?}", file!(), line!(), column!(), stringify!(tokens), tokens);
    let mut ast = parse(tokens).unwrap(); // TODO : better error printing
    println!("[{}:{}:{}] {} = {:#?}", file!(), line!(), column!(), stringify!(ast), ast);
    
    optimize(&mut ast, options.opt_level);
    if options.opt_level != OptLevel::O0 {
        println!("[{}:{}:{}] optimized {} = {:#?}", file!(), line!(), column!(), stringify!(ast), ast);
    }
    
    let asm_path = "out.s".as_ref();
    codegen(ast, asm_path).unwrap(); // TODO : better error printing
    if options.should_link {
        let link_res = link(asm_path, options.output_file.as_ref()); // better error printing
        if let Err(e) = link_res {
            eprintln!("linker failed : {:?}", e); // better error printing (use Display instead ?)
            return ExitCode::FAILURE;
        }
    } else if options.should_assemble {
        let os_str = OsString::from_iter([asm_path.file_stem().unwrap(), ".o".as_ref()]);
        let object_file = PathBuf::from(os_str);
        assemble(asm_path, &object_file);
    }
    ExitCode::SUCCESS
}
