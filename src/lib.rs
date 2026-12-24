pub mod ast;
pub mod builtins;
pub mod error;
pub mod eval;
pub mod infer;
pub mod lexer;
pub mod memory;
pub mod net;
pub mod numeric;
pub mod parser;
pub mod span;
pub mod sys;
pub mod types;

use crate::ast::Decl;
use crate::error::Result;
use crate::eval::{Evaluator, Value};
use crate::infer::TypeChecker;
use crate::parser::{parse_expr_source, parse_program};
use crate::types::{Scheme, Type};

pub const PRELUDE_SOURCE: &str = include_str!("../lib/prelude.fr");

const EVAL_STACK_SIZE: usize = 128 * 1024 * 1024;

/// Run a computation on a thread with a large stack so that deep (but bounded)
/// recursion in the parser, type checker, and evaluator cannot abort the
/// process by exhausting the native stack.
fn with_big_stack<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("frottle-eval".to_string())
            .stack_size(EVAL_STACK_SIZE)
            .spawn_scoped(scope, f)
            .expect("failed to spawn evaluation thread")
            .join()
            .unwrap_or_else(|payload| std::panic::resume_unwind(payload))
    })
}

fn load_prelude_tc() -> Result<TypeChecker> {
    let prelude = parse_program(PRELUDE_SOURCE)?;
    let mut tc = TypeChecker::new();
    tc.check_program(&prelude)?;
    Ok(tc)
}

fn load_prelude_ev() -> Result<Evaluator> {
    let prelude = parse_program(PRELUDE_SOURCE)?;
    let mut ev = Evaluator::new();
    ev.install_program(&prelude)?;
    ev.push_scope();
    Ok(ev)
}

pub fn check_source(user_source: &str) -> Result<TypeChecker> {
    with_big_stack(|| {
        let mut tc = load_prelude_tc()?;
        let program = parse_program(user_source)?;
        tc.check_program(&program)?;
        Ok(tc)
    })
}

pub fn run_source(user_source: &str) -> Result<Value> {
    run_source_with_args(user_source, Vec::new())
}

pub fn run_source_with_args(user_source: &str, args: Vec<String>) -> Result<Value> {
    with_big_stack(|| {
        let program = parse_program(user_source)?;
        let mut tc = load_prelude_tc()?;
        tc.check_program(&program)?;
        let mut ev = load_prelude_ev()?;
        ev.set_args(args);
        ev.install_program(&program)?;
        ev.call_main()
    })
}

pub fn eval_expression(source: &str) -> Result<(Type, Value)> {
    with_big_stack(|| {
        let mut tc = load_prelude_tc()?;
        let mut ev = load_prelude_ev()?;
        let expr = parse_expr_source(source)?;
        let ty = tc.infer_expr_type(&expr)?;
        let value = ev.eval_expr_in_top(&expr)?;
        Ok((ty, value))
    })
}

pub fn pretty_scheme(scheme: &Scheme) -> String {
    if scheme.vars.is_empty() {
        scheme.ty.pretty()
    } else {
        let mut names = Vec::new();
        let mut mapping = std::collections::HashMap::new();
        for (i, var) in scheme.vars.iter().enumerate() {
            let mut name = String::new();
            let mut n = i;
            name.push((b'a' + (n % 26) as u8) as char);
            n /= 26;
            while n > 0 {
                name.insert(0, (b'a' + (n % 26) as u8) as char);
                n /= 26;
            }
            mapping.insert(*var, name.clone());
            names.push(name);
        }
        format!(
            "forall {}. {}",
            names.join(" "),
            scheme.ty.pretty_with(&mapping)
        )
    }
}

/// Incremental state for the interactive REPL.
pub struct Session {
    pub tc: TypeChecker,
    pub ev: Evaluator,
}

impl Session {
    pub fn new() -> Result<Self> {
        Ok(Session {
            tc: load_prelude_tc()?,
            ev: load_prelude_ev()?,
        })
    }

    pub fn eval_expr(&mut self, source: &str) -> Result<(Type, Value)> {
        with_big_stack(|| {
            let expr = parse_expr_source(source)?;
            let mut tc = self.tc.clone();
            let ty = tc.infer_expr_type(&expr)?;
            let value = self.ev.eval_expr_in_top(&expr)?;
            Ok((ty, value))
        })
    }

    pub fn add_declarations(&mut self, source: &str) -> Result<Vec<String>> {
        with_big_stack(|| {
            let program = parse_program(source)?;
            let mut tc = self.tc.clone();
            tc.check_program(&program)?;
            let prev_top = self.ev.top.clone();
            let prev_short = self.ev.short_ctors.clone();
            let prev_amb = self.ev.ambiguous_ctors.clone();
            let prev_fields = self.ev.struct_fields.clone();
            self.ev.push_scope();
            if let Err(e) = self.ev.install_program(&program) {
                self.ev.top = prev_top;
                self.ev.short_ctors = prev_short;
                self.ev.ambiguous_ctors = prev_amb;
                self.ev.struct_fields = prev_fields;
                return Err(e);
            }
            self.tc = tc;

            let mut descriptions = Vec::new();
            for decl in &program.decls {
                match decl {
                    Decl::Fn(f) => {
                        if let Some(scheme) = self.tc.env.get(&f.name) {
                            descriptions.push(format!("fn {} : {}", f.name, pretty_scheme(scheme)));
                        }
                    }
                    Decl::Const(c) => {
                        if let Some(scheme) = self.tc.env.get(&c.name) {
                            descriptions
                                .push(format!("const {} : {}", c.name, pretty_scheme(scheme)));
                        }
                    }
                    Decl::Enum(e) => descriptions.push(format!("enum {}", e.name)),
                    Decl::Struct(s) => descriptions.push(format!("struct {}", s.name)),
                }
            }
            Ok(descriptions)
        })
    }

    pub fn infer_expr_type(&mut self, source: &str) -> Result<Type> {
        with_big_stack(|| {
            let expr = parse_expr_source(source)?;
            let mut tc = self.tc.clone();
            tc.infer_expr_type(&expr)
        })
    }
}

fn to_c_string(text: String) -> *mut std::os::raw::c_char {
    std::ffi::CString::new(text)
        .unwrap_or_else(|_| std::ffi::CString::new("error: result contained a NUL byte").unwrap())
        .into_raw()
}

/// C ABI: evaluate an expression with the prelude. Returns an allocated string
/// that must be released with `frottle_free_string`.
///
/// # Safety
/// `source` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn frottle_eval(
    source: *const std::os::raw::c_char,
) -> *mut std::os::raw::c_char {
    if source.is_null() {
        return to_c_string("error: null source pointer".to_string());
    }
    let src = match unsafe { std::ffi::CStr::from_ptr(source) }.to_str() {
        Ok(s) => s,
        Err(_) => return to_c_string("error: source is not valid UTF-8".to_string()),
    };
    match eval_expression(src) {
        Ok((ty, value)) => to_c_string(format!(
            "{} : {}",
            crate::eval::format_value(&value, true),
            ty.pretty()
        )),
        Err(e) => to_c_string(format!("error: {}", e)),
    }
}

/// C ABI: typecheck and run a Frottle program, calling `main`.
///
/// # Safety
/// `source` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn frottle_run(
    source: *const std::os::raw::c_char,
) -> *mut std::os::raw::c_char {
    if source.is_null() {
        return to_c_string("error: null source pointer".to_string());
    }
    let src = match unsafe { std::ffi::CStr::from_ptr(source) }.to_str() {
        Ok(s) => s,
        Err(_) => return to_c_string("error: source is not valid UTF-8".to_string()),
    };
    match run_source(src) {
        Ok(value) => to_c_string(crate::eval::format_value(&value, true)),
        Err(e) => to_c_string(format!("error: {}", e)),
    }
}

/// C ABI: free a string returned by `frottle_eval` or `frottle_run`.
///
/// # Safety
/// `ptr` must be null or a pointer returned by `frottle_eval`/`frottle_run`
/// that has not already been freed.
#[no_mangle]
pub unsafe extern "C" fn frottle_free_string(ptr: *mut std::os::raw::c_char) {
    if !ptr.is_null() {
        unsafe {
            let _ = std::ffi::CString::from_raw(ptr);
        }
    }
}
