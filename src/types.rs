use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Type {
    Int,
    Bool,
    String,
    Unit,
    Var(usize),
    Rigid(String),
    Fun(Box<Type>, Box<Type>),
    Tuple(Vec<Type>),
    Con(String, Vec<Type>),
}

impl Type {
    pub fn fun(arg: Type, ret: Type) -> Type {
        Type::Fun(Box::new(arg), Box::new(ret))
    }

    pub fn con(name: impl Into<String>, args: Vec<Type>) -> Type {
        Type::Con(name.into(), args)
    }

    pub fn pretty(&self) -> String {
        fmt_type(self, 0)
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.pretty())
    }
}

fn fmt_type(ty: &Type, prec: u8) -> String {
    match ty {
        Type::Int => "Int".to_string(),
        Type::Bool => "Bool".to_string(),
        Type::String => "String".to_string(),
        Type::Unit => "Unit".to_string(),
        Type::Var(id) => format!("t{}", id),
        Type::Rigid(name) => name.clone(),
        Type::Fun(arg, ret) => {
            let body = format!("{} -> {}", fmt_type(arg, 2), fmt_type(ret, 1));
            if prec > 1 {
                format!("({})", body)
            } else {
                body
            }
        }
        Type::Tuple(elems) => {
            let inner = elems
                .iter()
                .map(|t| fmt_type(t, 0))
                .collect::<Vec<_>>()
                .join(", ");
            format!("({})", inner)
        }
        Type::Con(name, args) => {
            if args.is_empty() {
                name.clone()
            } else {
                let args = args
                    .iter()
                    .map(|t| {
                        let s = fmt_type(t, 3);
                        let needs_parens = match t {
                            Type::Fun(_, _) => true,
                            Type::Con(_, a) => !a.is_empty(),
                            _ => false,
                        };
                        if needs_parens {
                            format!("({})", s)
                        } else {
                            s
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                let body = format!("{} {}", name, args);
                if prec > 2 {
                    format!("({})", body)
                } else {
                    body
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Scheme {
    pub vars: Vec<usize>,
    pub ty: Type,
}

impl Scheme {
    pub fn mono(ty: Type) -> Self {
        Scheme {
            vars: Vec::new(),
            ty,
        }
    }

    pub fn poly(vars: Vec<usize>, ty: Type) -> Self {
        Scheme { vars, ty }
    }
}

/// Scheme variables created outside the inference engine use high IDs so
/// they can never collide with inference variables.
pub const SCHEME_VAR_BASE: usize = 1_000_000_000;
