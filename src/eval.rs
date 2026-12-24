use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, RwLock};

use crate::ast::*;
use crate::error::{Error, Result};
use crate::memory::{MemoryManager, SpaceRef};
use crate::net::NetState;
use crate::span::Span;
use crate::sys::MappedFile;

#[derive(Clone, Copy, Debug, Default)]
pub struct FloatControl {
    pub ftz: bool,
    pub daz: bool,
}

impl FloatControl {
    pub fn input(&self, x: f64) -> f64 {
        if self.daz && x != 0.0 && x.abs() < f64::MIN_POSITIVE {
            0.0
        } else {
            x
        }
    }

    pub fn output(&self, x: f64) -> f64 {
        if self.ftz && x != 0.0 && x.abs() < f64::MIN_POSITIVE {
            0.0
        } else {
            x
        }
    }
}

#[derive(Clone)]
pub enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
    String(String),
    Unit,
    Tuple(Vec<Value>),
    Data(String, Arc<Vec<Value>>),
    Record(String, Arc<Vec<(String, Value)>>),
    Space(SpaceRef),
    Mapped(Arc<MappedFile>),
    Closure(Arc<Closure>),
    Function(Arc<UserFunction>),
    Builtin(Arc<Builtin>),
}

pub struct Closure {
    pub param: Pattern,
    pub body: Expr,
    pub env: Arc<EnvNode>,
}

pub struct UserFunction {
    pub name: String,
    pub arity: usize,
    pub params: Vec<Pattern>,
    pub collected: Vec<Value>,
    pub body: Expr,
    pub requires: Vec<Expr>,
    pub ensures: Vec<Expr>,
    pub env: Arc<EnvNode>,
}

pub struct Builtin {
    pub name: String,
    pub arity: usize,
    pub args: Vec<Value>,
    pub func: BuiltinFn,
    pub ctor_name: Option<String>,
}

pub type BuiltinFn = fn(&mut Evaluator, Vec<Value>) -> Result<Value>;

pub struct EnvNode {
    pub vars: RwLock<HashMap<String, Value>>,
    pub parent: Option<Arc<EnvNode>>,
}

impl EnvNode {
    pub fn new(parent: Option<Arc<EnvNode>>) -> Arc<EnvNode> {
        Arc::new(EnvNode {
            vars: RwLock::new(HashMap::new()),
            parent,
        })
    }

    pub fn define(&self, name: impl Into<String>, value: Value) {
        self.vars.write().unwrap().insert(name.into(), value);
    }

    pub fn remove(&self, name: &str) {
        self.vars.write().unwrap().remove(name);
    }

    pub fn lookup(&self, name: &str) -> Option<Value> {
        let found = self.vars.read().unwrap().get(name).cloned();
        if found.is_some() {
            return found;
        }
        self.parent.as_ref().and_then(|p| p.lookup(name))
    }
}

impl Value {
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Int(_) => "Int",
            Value::Float(_) => "Float",
            Value::Bool(_) => "Bool",
            Value::String(_) => "String",
            Value::Unit => "Unit",
            Value::Tuple(_) => "Tuple",
            Value::Data(_, _) => "enum",
            Value::Record(_, _) => "struct",
            Value::Space(_) => "Space",
            Value::Mapped(_) => "Mapped",
            Value::Closure(_) | Value::Function(_) | Value::Builtin(_) => "function",
        }
    }

    pub fn is_function(&self) -> bool {
        matches!(
            self,
            Value::Closure(_) | Value::Function(_) | Value::Builtin(_)
        )
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", format_value(self, true))
    }
}

fn short_ctor_name(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

pub fn format_value(value: &Value, quote_strings: bool) -> String {
    match value {
        Value::Int(n) => n.to_string(),
        Value::Float(n) => format!("{:?}", n),
        Value::Bool(b) => b.to_string(),
        Value::String(s) => {
            if quote_strings {
                format!("{:?}", s)
            } else {
                s.clone()
            }
        }
        Value::Unit => "()".to_string(),
        Value::Tuple(elems) => {
            let inner = elems
                .iter()
                .map(|v| format_value(v, true))
                .collect::<Vec<_>>()
                .join(", ");
            format!("({})", inner)
        }
        Value::Data(name, fields) => {
            if name == "List::Nil" && fields.is_empty() {
                return "[]".to_string();
            }
            if name == "List::Cons" && fields.len() == 2 {
                let mut elems = Vec::new();
                let mut current = value;
                loop {
                    match current {
                        Value::Data(n, fs) if n == "List::Cons" && fs.len() == 2 => {
                            elems.push(format_value(&fs[0], true));
                            current = &fs[1];
                        }
                        Value::Data(n, fs) if n == "List::Nil" && fs.is_empty() => break,
                        other => {
                            let rest = format_value(other, true);
                            return format!("[{} | {}]", elems.join(", "), rest);
                        }
                    }
                }
                return format!("[{}]", elems.join(", "));
            }
            if fields.is_empty() {
                short_ctor_name(name).to_string()
            } else {
                let args = fields
                    .iter()
                    .map(|v| format_value(v, true))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{}({})", short_ctor_name(name), args)
            }
        }
        Value::Record(name, fields) => {
            if fields.is_empty() {
                format!("{} {{}}", name)
            } else {
                let inner = fields
                    .iter()
                    .map(|(n, v)| format!("{}: {}", n, format_value(v, true)))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{} {{ {} }}", name, inner)
            }
        }
        Value::Space(handle) => format!("Space#{}", handle.id),
        Value::Mapped(mapped) => format!("<mapped {} bytes>", mapped.len()),
        Value::Closure(_) => "<function>".to_string(),
        Value::Function(f) => {
            if f.collected.is_empty() {
                format!("<fn {}>", f.name)
            } else {
                format!("<partial {}>", f.name)
            }
        }
        Value::Builtin(b) => {
            if b.args.is_empty() {
                format!("<builtin {}>", b.name)
            } else {
                format!("<partial {}>", b.name)
            }
        }
    }
}

pub fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Unit, Value::Unit) => true,
        (Value::Tuple(xs), Value::Tuple(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys.iter()).all(|(x, y)| values_equal(x, y))
        }
        (Value::Data(n1, fs1), Value::Data(n2, fs2)) => {
            n1 == n2
                && fs1.len() == fs2.len()
                && fs1.iter().zip(fs2.iter()).all(|(x, y)| values_equal(x, y))
        }
        (Value::Record(n1, fs1), Value::Record(n2, fs2)) => {
            n1 == n2
                && fs1.len() == fs2.len()
                && fs1
                    .iter()
                    .zip(fs2.iter())
                    .all(|((n1, v1), (n2, v2))| n1 == n2 && values_equal(v1, v2))
        }
        (Value::Space(x), Value::Space(y)) => x == y,
        (Value::Mapped(x), Value::Mapped(y)) => Arc::ptr_eq(x, y),
        (Value::Closure(x), Value::Closure(y)) => Arc::ptr_eq(x, y),
        (Value::Function(x), Value::Function(y)) => Arc::ptr_eq(x, y),
        (Value::Builtin(x), Value::Builtin(y)) => Arc::ptr_eq(x, y),
        _ => false,
    }
}

pub struct Evaluator {
    pub top: Arc<EnvNode>,
    pub depth: usize,
    pub max_depth: usize,
    pub expr_depth: usize,
    pub max_expr_depth: usize,
    pub memory: MemoryManager,
    pub float_control: FloatControl,
    pub net: NetState,
    pub args: Vec<String>,
    pub short_ctors: HashMap<String, String>,
    pub ambiguous_ctors: HashSet<String>,
    pub struct_fields: HashMap<String, Vec<String>>,
}

impl Evaluator {
    pub fn new() -> Self {
        let top = EnvNode::new(None);
        let ev = Evaluator {
            top,
            depth: 0,
            max_depth: 2_000,
            expr_depth: 0,
            max_expr_depth: 8_000,
            memory: MemoryManager::new(),
            float_control: FloatControl::default(),
            net: NetState::new(),
            args: Vec::new(),
            short_ctors: HashMap::new(),
            ambiguous_ctors: HashSet::new(),
            struct_fields: HashMap::new(),
        };
        crate::builtins::install_builtins(&ev.top);
        ev
    }

    pub fn push_scope(&mut self) {
        self.top = EnvNode::new(Some(self.top.clone()));
    }

    pub fn set_args(&mut self, args: Vec<String>) {
        self.args = args;
    }

    fn install_ctor(&mut self, canonical: &str, short: &str, arity: usize) {
        let value = if arity == 0 {
            Value::Data(canonical.to_string(), Arc::new(Vec::new()))
        } else {
            Value::Builtin(Arc::new(Builtin {
                name: canonical.to_string(),
                arity,
                args: Vec::new(),
                func: |_, _| Err(Error::new("internal error: constructor called directly")),
                ctor_name: Some(canonical.to_string()),
            }))
        };
        self.top.define(canonical.to_string(), value.clone());
        if self.ambiguous_ctors.contains(short) {
            return;
        }
        if let Some(existing) = self.short_ctors.get(short) {
            if existing != canonical {
                self.ambiguous_ctors.insert(short.to_string());
                self.short_ctors.remove(short);
                self.top.remove(short);
            }
        } else {
            self.short_ctors.insert(short.to_string(), canonical.to_string());
            self.top.define(short.to_string(), value);
        }
    }

    pub fn install_type_decls(&mut self, enums: &[&EnumDecl], structs: &[&StructDecl]) {
        for e in enums {
            for v in &e.variants {
                let canonical = format!("{}::{}", e.name, v.name);
                self.install_ctor(&canonical, &v.name, v.fields.len());
            }
        }
        for s in structs {
            self.struct_fields.insert(
                s.name.clone(),
                s.fields.iter().map(|f| f.name.clone()).collect(),
            );
        }
    }

    pub fn install_fn(&mut self, decl: &FnDecl) {
        let (arity, params) = if decl.params.is_empty() {
            (
                1usize,
                vec![Pattern::new(PatternKind::Unit, decl.span)],
            )
        } else {
            (
                decl.params.len(),
                decl.params.iter().map(|p| p.pattern.clone()).collect(),
            )
        };
        let func = UserFunction {
            name: decl.name.clone(),
            arity,
            params,
            collected: Vec::new(),
            body: decl.body.clone(),
            requires: decl.requires.clone(),
            ensures: decl.ensures.clone(),
            env: self.top.clone(),
        };
        self.top
            .define(decl.name.clone(), Value::Function(Arc::new(func)));
    }

    pub fn eval_const(&mut self, decl: &ConstDecl) -> Result<Value> {
        let env = self.top.clone();
        let value = self.eval(&decl.value, &env)?;
        self.top.define(decl.name.clone(), value.clone());
        Ok(value)
    }

    pub fn install_program(&mut self, program: &Program) -> Result<()> {
        let mut enums = Vec::new();
        let mut structs = Vec::new();
        let mut fns = Vec::new();
        let mut consts = Vec::new();
        for decl in &program.decls {
            match decl {
                Decl::Enum(e) => enums.push(e),
                Decl::Struct(s) => structs.push(s),
                Decl::Fn(f) => fns.push(f),
                Decl::Const(c) => consts.push(c),
            }
        }
        self.install_type_decls(&enums, &structs);
        for f in fns {
            self.install_fn(f);
        }
        for c in consts {
            self.eval_const(c)?;
        }
        Ok(())
    }

    pub fn call_main(&mut self) -> Result<Value> {
        match self.top.lookup("main") {
            None => Ok(Value::Unit),
            Some(Value::Function(f)) if f.arity == 1 && f.collected.is_empty() => {
                self.apply(Value::Function(f), Value::Unit, Span::default())
            }
            Some(Value::Closure(clos)) => {
                self.apply(Value::Closure(clos), Value::Unit, Span::default())
            }
            Some(Value::Builtin(b)) if b.arity == 1 => {
                self.apply(Value::Builtin(b), Value::Unit, Span::default())
            }
            Some(v) => Err(Error::new(format!(
                "`main` must be a function that takes Unit, found {}",
                format_value(&v, true)
            ))),
        }
    }

    pub fn eval_expr_in_top(&mut self, expr: &Expr) -> Result<Value> {
        let env = self.top.clone();
        self.eval(expr, &env)
    }

    fn canonical_ctor(&self, name: &str) -> String {
        if name.contains("::") {
            name.to_string()
        } else {
            self.short_ctors
                .get(name)
                .cloned()
                .unwrap_or_else(|| name.to_string())
        }
    }

    pub fn match_pattern(
        &self,
        pat: &Pattern,
        value: &Value,
        bindings: &mut HashMap<String, Value>,
    ) -> bool {
        match &pat.kind {
            PatternKind::Wildcard => true,
            PatternKind::Var(name) => {
                bindings.insert(name.clone(), value.clone());
                true
            }
            PatternKind::Int(n) => matches!(value, Value::Int(v) if v == n),
            PatternKind::Float(n) => matches!(value, Value::Float(v) if v == n),
            PatternKind::Bool(b) => matches!(value, Value::Bool(v) if v == b),
            PatternKind::String(s) => matches!(value, Value::String(v) if v == s),
            PatternKind::Unit => matches!(value, Value::Unit),
            PatternKind::Tuple(ps) => match value {
                Value::Tuple(vs) if ps.len() == vs.len() => ps
                    .iter()
                    .zip(vs.iter())
                    .all(|(p, v)| self.match_pattern(p, v, bindings)),
                _ => false,
            },
            PatternKind::Ctor { name, args } => {
                let canonical = self.canonical_ctor(name);
                match value {
                    Value::Data(vname, fields)
                        if *vname == canonical && fields.len() == args.len() =>
                    {
                        args.iter()
                            .zip(fields.iter())
                            .all(|(p, v)| self.match_pattern(p, v, bindings))
                    }
                    _ => false,
                }
            }
            PatternKind::Annotated { pattern, .. } => self.match_pattern(pattern, value, bindings),
        }
    }

    fn eval(&mut self, expr: &Expr, env: &Arc<EnvNode>) -> Result<Value> {
        if self.expr_depth >= self.max_expr_depth {
            return Err(Error::at(
                "expression nesting limit exceeded (possible deeply nested expression)",
                expr.span,
            ));
        }
        self.expr_depth += 1;
        let result = self.eval_inner(expr, env);
        self.expr_depth -= 1;
        result
    }

    #[inline(never)]
    fn eval_inner(&mut self, expr: &Expr, env: &Arc<EnvNode>) -> Result<Value> {
        match &expr.kind {
            ExprKind::Int(n) => Ok(Value::Int(*n)),
            ExprKind::Float(n) => Ok(Value::Float(*n)),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::String(s) => Ok(Value::String(s.clone())),
            ExprKind::Unit => Ok(Value::Unit),
            ExprKind::Var(name) => match env.lookup(name) {
                Some(v) => Ok(v),
                None => Err(unbound_var_error(name, expr.span)),
            },
            ExprKind::Lambda { param, body } => {
                Ok(Value::Closure(Arc::new(Closure {
                    param: param.clone(),
                    body: (**body).clone(),
                    env: env.clone(),
                })))
            }
            ExprKind::Call(callee, args) => self.eval_call(callee, args, env, expr.span),
            ExprKind::Block { stmts, tail } => self.eval_block(stmts, tail.as_deref(), env),
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => self.eval_if(cond, then_branch, else_branch, env),
            ExprKind::Match { scrutinee, arms } => {
                self.eval_match(scrutinee, arms, env, expr.span)
            }
            ExprKind::BinOp { op, left, right } => {
                self.eval_binop(*op, left, right, env, expr.span)
            }
            ExprKind::Not(inner) => self.eval_not(inner, env, expr.span),
            ExprKind::Neg(inner) => self.eval_neg(inner, env, expr.span),
            ExprKind::Tuple(elems) => self.eval_tuple(elems, env),
            ExprKind::Record { name, fields } => self.eval_record(name, fields, env, expr.span),
            ExprKind::Field { expr: inner, field } => {
                self.eval_field(inner, field, env, expr.span)
            }
            ExprKind::Annotation { expr: inner, .. } => self.eval(inner, env),
        }
    }

    #[inline(never)]
    fn eval_call(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        env: &Arc<EnvNode>,
        span: Span,
    ) -> Result<Value> {
        let mut fv = self.eval(callee, env)?;
        for arg in args {
            let av = self.eval(arg, env)?;
            fv = self.apply(fv, av, span)?;
        }
        Ok(fv)
    }

    #[inline(never)]
    fn eval_block(
        &mut self,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        env: &Arc<EnvNode>,
    ) -> Result<Value> {
        let mut current_env = env.clone();
        for stmt in stmts {
            current_env = self.eval_stmt(stmt, &current_env)?;
        }
        match tail {
            Some(tail) => self.eval(tail, &current_env),
            None => Ok(Value::Unit),
        }
    }

    #[inline(never)]
    fn eval_stmt(&mut self, stmt: &Stmt, env: &Arc<EnvNode>) -> Result<Arc<EnvNode>> {
        match stmt {
            Stmt::Expr(e) => {
                self.eval(e, env)?;
                Ok(env.clone())
            }
            Stmt::Let {
                pattern,
                value,
                ty: _,
                rec,
                span,
            } => {
                if *rec {
                    if !matches!(&value.kind, ExprKind::Lambda { .. }) {
                        return Err(Error::at(
                            "recursive let binding must be a function",
                            *span,
                        ));
                    }
                    let frame = EnvNode::new(Some(env.clone()));
                    let v = self.eval(value, &frame)?;
                    match &pattern.kind {
                        PatternKind::Var(name) => {
                            frame.define(name.clone(), v);
                        }
                        _ => {
                            return Err(Error::at(
                                "recursive let binding must be a variable",
                                *span,
                            ))
                        }
                    }
                    Ok(frame)
                } else {
                    let v = self.eval(value, env)?;
                    let frame = self.bind_let_pattern(pattern, &v, env, *span)?;
                    Ok(frame)
                }
            }
        }
    }

    #[inline(never)]
    fn bind_let_pattern(
        &mut self,
        pattern: &Pattern,
        value: &Value,
        env: &Arc<EnvNode>,
        span: Span,
    ) -> Result<Arc<EnvNode>> {
        let mut bindings = HashMap::new();
        if !self.match_pattern(pattern, value, &mut bindings) {
            return Err(Error::at(
                format!("let pattern did not match {}", format_value(value, true)),
                span,
            ));
        }
        let frame = EnvNode::new(Some(env.clone()));
        for (name, val) in bindings {
            frame.define(name, val);
        }
        Ok(frame)
    }

    #[inline(never)]
    fn eval_if(
        &mut self,
        cond: &Expr,
        then_branch: &Expr,
        else_branch: &Expr,
        env: &Arc<EnvNode>,
    ) -> Result<Value> {
        match self.eval(cond, env)? {
            Value::Bool(true) => self.eval(then_branch, env),
            Value::Bool(false) => self.eval(else_branch, env),
            other => Err(Error::at(
                format!("if condition must be Bool, found {}", other.type_name()),
                cond.span,
            )),
        }
    }

    #[inline(never)]
    fn eval_match(
        &mut self,
        scrutinee: &Expr,
        arms: &[MatchArm],
        env: &Arc<EnvNode>,
        span: Span,
    ) -> Result<Value> {
        let value = self.eval(scrutinee, env)?;
        for arm in arms {
            let mut bindings = HashMap::new();
            if self.match_pattern(&arm.pattern, &value, &mut bindings) {
                let frame = EnvNode::new(Some(env.clone()));
                for (name, val) in bindings {
                    frame.define(name, val);
                }
                return self.eval(&arm.body, &frame);
            }
        }
        Err(Error::at(
            format!(
                "non-exhaustive match: no pattern matched {}",
                format_value(&value, true)
            ),
            span,
        ))
    }

    #[inline(never)]
    fn eval_not(&mut self, inner: &Expr, env: &Arc<EnvNode>, span: Span) -> Result<Value> {
        match self.eval(inner, env)? {
            Value::Bool(b) => Ok(Value::Bool(!b)),
            other => Err(Error::at(
                format!("`!` expects Bool, found {}", other.type_name()),
                span,
            )),
        }
    }

    #[inline(never)]
    fn eval_neg(&mut self, inner: &Expr, env: &Arc<EnvNode>, span: Span) -> Result<Value> {
        match self.eval(inner, env)? {
            Value::Int(n) => n
                .checked_neg()
                .map(Value::Int)
                .ok_or_else(|| Error::at("integer overflow in negation", span)),
            Value::Float(f) => {
                let v = self.float_control.input(f);
                Ok(Value::Float(self.float_control.output(-v)))
            }
            other => Err(Error::at(
                format!(
                    "negation expects Int or Float, found {}",
                    other.type_name()
                ),
                span,
            )),
        }
    }

    #[inline(never)]
    fn eval_tuple(&mut self, elems: &[Expr], env: &Arc<EnvNode>) -> Result<Value> {
        let mut vals = Vec::new();
        for e in elems {
            vals.push(self.eval(e, env)?);
        }
        Ok(Value::Tuple(vals))
    }

    #[inline(never)]
    fn eval_record(
        &mut self,
        name: &str,
        fields: &[(String, Expr)],
        env: &Arc<EnvNode>,
        span: Span,
    ) -> Result<Value> {
        let order = self
            .struct_fields
            .get(name)
            .cloned()
            .ok_or_else(|| Error::at(format!("unknown struct `{}`", name), span))?;
        let mut provided = HashMap::new();
        for (fname, fexpr) in fields {
            let v = self.eval(fexpr, env)?;
            provided.insert(fname.clone(), v);
        }
        let mut ordered = Vec::new();
        for fname in order {
            let v = provided.remove(&fname).ok_or_else(|| {
                Error::at(
                    format!("missing field `{}` for struct `{}`", fname, name),
                    span,
                )
            })?;
            ordered.push((fname, v));
        }
        Ok(Value::Record(name.to_string(), Arc::new(ordered)))
    }

    #[inline(never)]
    fn eval_field(
        &mut self,
        inner: &Expr,
        field: &FieldAccess,
        env: &Arc<EnvNode>,
        span: Span,
    ) -> Result<Value> {
        let value = self.eval(inner, env)?;
        match field {
            FieldAccess::Name(fname) => match value {
                Value::Record(sname, fields) => fields
                    .iter()
                    .find(|(n, _)| n == fname)
                    .map(|(_, v)| v.clone())
                    .ok_or_else(|| {
                        Error::at(
                            format!("struct `{}` has no field `{}`", sname, fname),
                            span,
                        )
                    }),
                other => Err(Error::at(
                    format!("cannot access field `{}` on {}", fname, other.type_name()),
                    span,
                )),
            },
            FieldAccess::Index(i) => match value {
                Value::Tuple(mut vals) => {
                    if *i < vals.len() {
                        Ok(vals.swap_remove(*i))
                    } else {
                        Err(Error::at(format!("tuple index .{} out of range", i), span))
                    }
                }
                other => Err(Error::at(
                    format!("cannot access tuple index .{} on {}", i, other.type_name()),
                    span,
                )),
            },
        }
    }

    #[inline(never)]
    fn eval_binop(
        &mut self,
        op: BinOp,
        left: &Expr,
        right: &Expr,
        env: &Arc<EnvNode>,
        span: Span,
    ) -> Result<Value> {
        if matches!(op, BinOp::And | BinOp::Or) {
            return self.eval_logical(op, left, right, env);
        }
        let lv = self.eval(left, env)?;
        let rv = self.eval(right, env)?;
        self.apply_binop(op, lv, rv, left.span, right.span, span)
    }

    #[inline(never)]
    fn eval_logical(
        &mut self,
        op: BinOp,
        left: &Expr,
        right: &Expr,
        env: &Arc<EnvNode>,
    ) -> Result<Value> {
        let lv = self.eval(left, env)?;
        let lb = match lv {
            Value::Bool(b) => b,
            other => return Err(binop_bool_error(op, left.span, &other)),
        };
        match (op, lb) {
            (BinOp::And, false) => Ok(Value::Bool(false)),
            (BinOp::Or, true) => Ok(Value::Bool(true)),
            _ => match self.eval(right, env)? {
                Value::Bool(rb) => Ok(Value::Bool(rb)),
                other => Err(binop_bool_error(op, right.span, &other)),
            },
        }
    }

    #[inline(never)]
    fn apply_binop(
        &mut self,
        op: BinOp,
        lv: Value,
        rv: Value,
        left_span: Span,
        right_span: Span,
        span: Span,
    ) -> Result<Value> {
        match op {
            BinOp::Eq => Ok(Value::Bool(values_equal(&lv, &rv))),
            BinOp::Ne => Ok(Value::Bool(!values_equal(&lv, &rv))),
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => {
                apply_arith(
                    op,
                    &lv,
                    &rv,
                    left_span,
                    right_span,
                    span,
                    self.float_control,
                )
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                apply_cmp(op, &lv, &rv, left_span, right_span, self.float_control)
            }
            BinOp::StrConcat => match (&lv, &rv) {
                (Value::String(a), Value::String(b)) => Ok(Value::String(format!("{}{}", a, b))),
                _ => Err(str_concat_error(&lv, &rv, span)),
            },
            BinOp::And | BinOp::Or => unreachable!(),
        }
    }

    pub fn apply(&mut self, func: Value, arg: Value, span: Span) -> Result<Value> {
        match func {
            Value::Closure(clos) => self.apply_closure(clos, arg, span),
            Value::Function(f) => self.apply_function(f, arg, span),
            Value::Builtin(b) => self.apply_builtin(b, arg, span),
            other => Err(Error::at(
                format!(
                    "cannot apply value of type {} as a function",
                    other.type_name()
                ),
                span,
            )),
        }
    }

    #[inline(never)]
    fn apply_closure(&mut self, clos: Arc<Closure>, arg: Value, span: Span) -> Result<Value> {
        if self.depth >= self.max_depth {
            return Err(Error::at(
                "recursion depth limit exceeded (possible infinite recursion)",
                span,
            ));
        }
        self.depth += 1;
        let result = self.apply_closure_inner(clos, arg, span);
        self.depth -= 1;
        result
    }

    #[inline(never)]
    fn apply_closure_inner(
        &mut self,
        clos: Arc<Closure>,
        arg: Value,
        span: Span,
    ) -> Result<Value> {
        let mut bindings = HashMap::new();
        if !self.match_pattern(&clos.param, &arg, &mut bindings) {
            return Err(Error::at(
                format!(
                    "function argument pattern did not match {}",
                    format_value(&arg, true)
                ),
                span,
            ));
        }
        let frame = EnvNode::new(Some(clos.env.clone()));
        for (name, val) in bindings {
            frame.define(name, val);
        }
        self.eval(&clos.body, &frame)
    }

    #[inline(never)]
    fn apply_function(&mut self, f: Arc<UserFunction>, arg: Value, span: Span) -> Result<Value> {
        let mut collected = f.collected.clone();
        collected.push(arg);
        if collected.len() < f.arity {
            let partial = UserFunction {
                name: f.name.clone(),
                arity: f.arity,
                params: f.params.clone(),
                collected,
                body: f.body.clone(),
                requires: f.requires.clone(),
                ensures: f.ensures.clone(),
                env: f.env.clone(),
            };
            return Ok(Value::Function(Arc::new(partial)));
        }
        if self.depth >= self.max_depth {
            return Err(Error::at(
                "recursion depth limit exceeded (possible infinite recursion)",
                span,
            ));
        }
        self.depth += 1;
        let result = self.apply_function_full(&f, collected, span);
        self.depth -= 1;
        result
    }

    #[inline(never)]
    fn apply_function_full(
        &mut self,
        f: &UserFunction,
        collected: Vec<Value>,
        span: Span,
    ) -> Result<Value> {
        let frame = self.bind_function_params(f, collected, span)?;
        self.check_requires(f, &frame)?;
        let result = self.eval(&f.body, &frame)?;
        self.check_ensures(f, &frame, &result)?;
        Ok(result)
    }

    #[inline(never)]
    fn bind_function_params(
        &mut self,
        f: &UserFunction,
        collected: Vec<Value>,
        span: Span,
    ) -> Result<Arc<EnvNode>> {
        let frame = EnvNode::new(Some(f.env.clone()));
        for (param, value) in f.params.iter().zip(collected.iter()) {
            let mut bindings = HashMap::new();
            if !self.match_pattern(param, value, &mut bindings) {
                return Err(Error::at(
                    format!(
                        "argument pattern of `{}` did not match {}",
                        f.name,
                        format_value(value, true)
                    ),
                    span,
                ));
            }
            for (name, val) in bindings {
                frame.define(name, val);
            }
        }
        Ok(frame)
    }

    #[inline(never)]
    fn check_requires(&mut self, f: &UserFunction, frame: &Arc<EnvNode>) -> Result<()> {
        for req in &f.requires {
            match self.eval(req, frame)? {
                Value::Bool(true) => {}
                Value::Bool(false) => {
                    return Err(Error::at(
                        format!("requires clause failed in `{}`", f.name),
                        req.span,
                    ))
                }
                other => {
                    return Err(Error::at(
                        format!(
                            "requires clause must be Bool, found {}",
                            other.type_name()
                        ),
                        req.span,
                    ))
                }
            }
        }
        Ok(())
    }

    #[inline(never)]
    fn check_ensures(
        &mut self,
        f: &UserFunction,
        frame: &Arc<EnvNode>,
        result: &Value,
    ) -> Result<()> {
        if f.ensures.is_empty() {
            return Ok(());
        }
        let result_frame = EnvNode::new(Some(frame.clone()));
        result_frame.define("result", result.clone());
        for ens in &f.ensures {
            match self.eval(ens, &result_frame)? {
                Value::Bool(true) => {}
                Value::Bool(false) => {
                    return Err(Error::at(
                        format!("ensures clause failed in `{}`", f.name),
                        ens.span,
                    ))
                }
                other => {
                    return Err(Error::at(
                        format!(
                            "ensures clause must be Bool, found {}",
                            other.type_name()
                        ),
                        ens.span,
                    ))
                }
            }
        }
        Ok(())
    }

    #[inline(never)]
    fn apply_builtin(&mut self, b: Arc<Builtin>, arg: Value, span: Span) -> Result<Value> {
        let mut args = b.args.clone();
        args.push(arg);
        if args.len() == b.arity {
            if let Some(ctor) = &b.ctor_name {
                Ok(Value::Data(ctor.clone(), Arc::new(args)))
            } else {
                (b.func)(self, args)
            }
        } else if args.len() > b.arity {
            Err(Error::at(
                format!("builtin `{}` received too many arguments", b.name),
                span,
            ))
        } else {
            Ok(Value::Builtin(Arc::new(Builtin {
                name: b.name.clone(),
                arity: b.arity,
                args,
                func: b.func,
                ctor_name: b.ctor_name.clone(),
            })))
        }
    }
}

impl Default for Evaluator {
    fn default() -> Self {
        Self::new()
    }
}

fn expect_int(value: &Value, op: BinOp, span: Span) -> Result<i64> {
    match value {
        Value::Int(n) => Ok(*n),
        other => Err(int_operand_error(op, other, span)),
    }
}

#[cold]
#[inline(never)]
fn int_operand_error(op: BinOp, other: &Value, span: Span) -> Error {
    Error::at(
        format!(
            "operator `{}` expects Int, found {}",
            op.symbol(),
            other.type_name()
        ),
        span,
    )
}

#[cold]
#[inline(never)]
fn unbound_var_error(name: &str, span: Span) -> Error {
    Error::at(format!("unbound variable `{}`", name), span)
}

#[cold]
#[inline(never)]
fn binop_bool_error(op: BinOp, span: Span, other: &Value) -> Error {
    Error::at(
        format!(
            "operator `{}` expects Bool, found {}",
            op.symbol(),
            other.type_name()
        ),
        span,
    )
}

#[cold]
#[inline(never)]
fn str_concat_error(lv: &Value, rv: &Value, span: Span) -> Error {
    Error::at(
        format!(
            "operator `++` expects String, found {} and {}",
            lv.type_name(),
            rv.type_name()
        ),
        span,
    )
}

#[inline(never)]
fn apply_arith(
    op: BinOp,
    lv: &Value,
    rv: &Value,
    left_span: Span,
    right_span: Span,
    span: Span,
    ctl: FloatControl,
) -> Result<Value> {
    if let (Value::Float(x), Value::Float(y)) = (lv, rv) {
        if op == BinOp::Mod {
            return Err(Error::at("operator `%` expects Int, found Float", span));
        }
        let x = ctl.input(*x);
        let y = ctl.input(*y);
        let r = match op {
            BinOp::Add => x + y,
            BinOp::Sub => x - y,
            BinOp::Mul => x * y,
            BinOp::Div => x / y,
            _ => unreachable!(),
        };
        return Ok(Value::Float(ctl.output(r)));
    }
    let a = expect_int(lv, op, left_span)?;
    let b = expect_int(rv, op, right_span)?;
    let result = match op {
        BinOp::Add => a.checked_add(b),
        BinOp::Sub => a.checked_sub(b),
        BinOp::Mul => a.checked_mul(b),
        BinOp::Div => {
            if b == 0 {
                return Err(division_by_zero_error(span));
            }
            a.checked_div(b)
        }
        BinOp::Mod => {
            if b == 0 {
                return Err(remainder_by_zero_error(span));
            }
            a.checked_rem(b)
        }
        _ => unreachable!(),
    };
    result
        .map(Value::Int)
        .ok_or_else(|| integer_overflow_error(span))
}

#[cold]
#[inline(never)]
fn division_by_zero_error(span: Span) -> Error {
    Error::at("division by zero", span)
}

#[cold]
#[inline(never)]
fn remainder_by_zero_error(span: Span) -> Error {
    Error::at("remainder by zero", span)
}

#[cold]
#[inline(never)]
fn integer_overflow_error(span: Span) -> Error {
    Error::at("integer overflow", span)
}

#[inline(never)]
fn apply_cmp(
    op: BinOp,
    lv: &Value,
    rv: &Value,
    left_span: Span,
    right_span: Span,
    ctl: FloatControl,
) -> Result<Value> {
    if let (Value::Float(x), Value::Float(y)) = (lv, rv) {
        let x = ctl.input(*x);
        let y = ctl.input(*y);
        let r = match op {
            BinOp::Lt => x < y,
            BinOp::Le => x <= y,
            BinOp::Gt => x > y,
            BinOp::Ge => x >= y,
            _ => unreachable!(),
        };
        return Ok(Value::Bool(r));
    }
    let a = expect_int(lv, op, left_span)?;
    let b = expect_int(rv, op, right_span)?;
    let r = match op {
        BinOp::Lt => a < b,
        BinOp::Le => a <= b,
        BinOp::Gt => a > b,
        BinOp::Ge => a >= b,
        _ => unreachable!(),
    };
    Ok(Value::Bool(r))
}
