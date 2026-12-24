use std::env;
use std::io::{self, BufRead, Write};
use std::process;

use frottle::eval::format_value;
use frottle::{check_source, eval_expression, Session};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn usage() {
    println!(
        "frottle {} - Rattle, but functional\n\
\n\
USAGE:\n\
    frottle run <file.fr>        Typecheck and run a Frottle program\n\
    frottle check <file.fr>      Typecheck a Frottle program\n\
    frottle eval <expression>    Evaluate an expression with the prelude\n\
    frottle repl                 Start an interactive session\n\
    frottle version              Print the version\n\
    frottle help                 Show this help\n",
        VERSION
    );
}

fn read_file(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {}", path, e))
}

fn run_repl() -> i32 {
    let mut session = match Session::new() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error loading prelude: {}", e);
            return 1;
        }
    };
    let stdin = io::stdin();
    let mut input = stdin.lock();
    loop {
        print!("frottle> ");
        let _ = io::stdout().flush();
        let mut line = String::new();
        match input.read_line(&mut line) {
            Ok(0) => {
                println!();
                break;
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("input error: {}", e);
                return 1;
            }
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == ":q" || trimmed == ":quit" {
            break;
        }
        if trimmed == ":help" {
            println!(":type <expr>   show the type of an expression");
            println!(":load <file>   load a file into the session");
            println!(":quit          exit the REPL");
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix(":type ") {
            match session.infer_expr_type(rest) {
                Ok(ty) => println!("{}", ty.pretty()),
                Err(e) => eprintln!("error: {}", e),
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix(":load ") {
            match read_file(rest.trim()) {
                Ok(src) => match session.add_declarations(&src) {
                    Ok(descriptions) => {
                        if descriptions.is_empty() {
                            println!("loaded {}", rest.trim());
                        } else {
                            for d in descriptions {
                                println!("{}", d);
                            }
                        }
                    }
                    Err(e) => eprintln!("error: {}", e),
                },
                Err(e) => eprintln!("error: {}", e),
            }
            continue;
        }
        let is_decl = trimmed.starts_with("fn ")
            || trimmed.starts_with("pub fn ")
            || trimmed.starts_with("enum ")
            || trimmed.starts_with("pub enum ")
            || trimmed.starts_with("struct ")
            || trimmed.starts_with("pub struct ")
            || trimmed.starts_with("const ")
            || trimmed.starts_with("pub const ")
            || trimmed.starts_with("#[");
        if is_decl {
            match session.add_declarations(trimmed) {
                Ok(descriptions) => {
                    for d in descriptions {
                        println!("{}", d);
                    }
                }
                Err(e) => eprintln!("error: {}", e),
            }
        } else {
            match session.eval_expr(trimmed) {
                Ok((ty, value)) => println!("{} : {}", format_value(&value, true), ty.pretty()),
                Err(e) => eprintln!("error: {}", e),
            }
        }
    }
    0
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let code = match args.as_slice() {
        [] => {
            usage();
            0
        }
        [cmd] if cmd == "help" || cmd == "--help" || cmd == "-h" => {
            usage();
            0
        }
        [cmd] if cmd == "version" || cmd == "--version" || cmd == "-V" => {
            println!("frottle {}", VERSION);
            0
        }
        [cmd] if cmd == "repl" => run_repl(),
        [cmd, path, rest @ ..] if cmd == "run" => match read_file(path) {
            Ok(src) => match frottle::run_source_with_args(&src, rest.to_vec()) {
                Ok(_) => 0,
                Err(e) => {
                    eprintln!("error: {}", e);
                    1
                }
            },
            Err(e) => {
                eprintln!("error: {}", e);
                1
            }
        },
        [cmd, path] if cmd == "check" => match read_file(path) {
            Ok(src) => match check_source(&src) {
                Ok(_) => {
                    println!("checked {}", path);
                    0
                }
                Err(e) => {
                    eprintln!("error: {}", e);
                    1
                }
            },
            Err(e) => {
                eprintln!("error: {}", e);
                1
            }
        },
        [cmd, expr] if cmd == "eval" => match eval_expression(expr) {
            Ok((ty, value)) => {
                println!("{} : {}", format_value(&value, true), ty.pretty());
                0
            }
            Err(e) => {
                eprintln!("error: {}", e);
                1
            }
        },
        _ => {
            eprintln!("error: unknown command or wrong arguments");
            usage();
            1
        }
    };
    process::exit(code);
}
