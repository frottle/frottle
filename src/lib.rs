pub mod ast;
pub mod builtins;
pub mod error;
pub mod eval;
pub mod infer;
pub mod lexer;
pub mod parser;
pub mod span;
pub mod types;

use crate::ast::Decl;
use crate::error::Result;
use crate::eval::{Evaluator, Value};
use crate::infer::TypeChecker;
use crate::parser::{parse_expr_source, parse_program};
use crate::types::{Scheme, Type};

pub const PRELUDE_SOURCE: &str = include_str!("../lib/prelude.fr");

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
    let mut tc = load_prelude_tc()?;
    let program = parse_program(user_source)?;
    tc.check_program(&program)?;
    Ok(tc)
}

pub fn run_source(user_source: &str) -> Result<Value> {
    let program = parse_program(user_source)?;
    let mut tc = load_prelude_tc()?;
    tc.check_program(&program)?;
    let mut ev = load_prelude_ev()?;
    ev.install_program(&program)?;
    ev.call_main()
}

pub fn eval_expression(source: &str) -> Result<(Type, Value)> {
    let mut tc = load_prelude_tc()?;
    let mut ev = load_prelude_ev()?;
    let expr = parse_expr_source(source)?;
    let ty = tc.infer_expr_type(&expr)?;
    let value = ev.eval_expr_in_top(&expr)?;
    Ok((ty, value))
}

pub fn pretty_scheme(scheme: &Scheme) -> String {
    if scheme.vars.is_empty() {
        scheme.ty.pretty()
    } else {
        let names: Vec<String> = (0..scheme.vars.len())
            .map(|i| {
                let mut name = String::new();
                let mut n = i;
                name.push((b'a' + (n % 26) as u8) as char);
                n /= 26;
                while n > 0 {
                    name.insert(0, (b'a' + (n % 26) as u8) as char);
                    n /= 26;
                }
                name
            })
            .collect();
        let mut ty = scheme.ty.pretty();
        for (var, name) in scheme.vars.iter().zip(names.iter()) {
            ty = ty.replace(&format!("t{}", var), name);
        }
        format!("forall {}. {}", names.join(" "), ty)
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
        let expr = parse_expr_source(source)?;
        let mut tc = self.tc.clone();
        let ty = tc.infer_expr_type(&expr)?;
        let value = self.ev.eval_expr_in_top(&expr)?;
        Ok((ty, value))
    }

    pub fn add_declarations(&mut self, source: &str) -> Result<Vec<String>> {
        let program = parse_program(source)?;
        let mut tc = self.tc.clone();
        tc.check_program(&program)?;
        self.ev.install_program(&program)?;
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
                        descriptions.push(format!("const {} : {}", c.name, pretty_scheme(scheme)));
                    }
                }
                Decl::Enum(e) => descriptions.push(format!("enum {}", e.name)),
                Decl::Struct(s) => descriptions.push(format!("struct {}", s.name)),
            }
        }
        Ok(descriptions)
    }

    pub fn infer_expr_type(&mut self, source: &str) -> Result<Type> {
        let expr = parse_expr_source(source)?;
        let mut tc = self.tc.clone();
        tc.infer_expr_type(&expr)
    }
}
