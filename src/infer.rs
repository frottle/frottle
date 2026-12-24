use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::error::{Error, Result};
use crate::span::Span;
use crate::types::{Scheme, Type, SCHEME_VAR_BASE};

pub type TypeEnv = HashMap<String, Scheme>;

#[derive(Clone, Debug, PartialEq, Eq)]
enum CovPat {
    Wild,
    Bool(bool),
    Unit,
    Tuple(Vec<CovPat>),
    Ctor(String, Vec<CovPat>),
    IntLit(i64),
    FloatLit(u64),
    StrLit(String),
}

#[derive(Clone, Debug)]
pub struct CtorInfo {
    pub arity: usize,
    pub scheme: Scheme,
    pub enum_name: String,
    pub variant_name: String,
}

#[derive(Clone, Debug)]
pub struct EnumInfo {
    pub name: String,
    pub params: Vec<String>,
    pub variants: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct StructInfo {
    pub name: String,
    pub params: Vec<String>,
    pub fields: Vec<(String, Type)>,
}

pub fn builtin_type_env() -> TypeEnv {
    let mut env = TypeEnv::new();
    let v = |i: usize| Type::Var(SCHEME_VAR_BASE + i);

    env.insert(
        "print".to_string(),
        Scheme::poly(vec![SCHEME_VAR_BASE], Type::fun(v(0), Type::Unit)),
    );
    env.insert(
        "println".to_string(),
        Scheme::poly(vec![SCHEME_VAR_BASE], Type::fun(v(0), Type::Unit)),
    );
    env.insert(
        "show".to_string(),
        Scheme::poly(vec![SCHEME_VAR_BASE], Type::fun(v(0), Type::String)),
    );
    env.insert(
        "not".to_string(),
        Scheme::mono(Type::fun(Type::Bool, Type::Bool)),
    );
    env.insert(
        "strLength".to_string(),
        Scheme::mono(Type::fun(Type::String, Type::Int)),
    );
    env.insert(
        "strConcat".to_string(),
        Scheme::mono(Type::fun(
            Type::String,
            Type::fun(Type::String, Type::String),
        )),
    );
    env.insert(
        "strAt".to_string(),
        Scheme::mono(Type::fun(
            Type::String,
            Type::fun(Type::Int, Type::String),
        )),
    );
    env.insert(
        "strSlice".to_string(),
        Scheme::mono(Type::fun(
            Type::String,
            Type::fun(Type::Int, Type::fun(Type::Int, Type::String)),
        )),
    );
    env.insert(
        "intToStr".to_string(),
        Scheme::mono(Type::fun(Type::Int, Type::String)),
    );
    env.insert(
        "strToInt".to_string(),
        Scheme::mono(Type::fun(Type::String, Type::Int)),
    );
    env.insert(
        "error".to_string(),
        Scheme::poly(vec![SCHEME_VAR_BASE], Type::fun(Type::String, v(0))),
    );
    env.insert(
        "readLine".to_string(),
        Scheme::mono(Type::fun(Type::Unit, Type::String)),
    );
    env.insert(
        "readFile".to_string(),
        Scheme::mono(Type::fun(Type::String, Type::String)),
    );
    env.insert(
        "writeFile".to_string(),
        Scheme::mono(Type::fun(
            Type::String,
            Type::fun(Type::String, Type::Unit),
        )),
    );

    let a = v(0);
    let space_a = Type::Con("Space".to_string(), vec![a.clone()]);
    env.insert(
        "spaceNew".to_string(),
        Scheme::poly(vec![SCHEME_VAR_BASE], Type::fun(a.clone(), space_a.clone())),
    );
    env.insert(
        "spaceRead".to_string(),
        Scheme::poly(vec![SCHEME_VAR_BASE], Type::fun(space_a.clone(), a.clone())),
    );
    for name in ["spaceUpdate", "spaceUpdateNormal", "spaceUpdateDiff"] {
        env.insert(
            name.to_string(),
            Scheme::poly(
                vec![SCHEME_VAR_BASE],
                Type::fun(space_a.clone(), Type::fun(a.clone(), Type::Unit)),
            ),
        );
    }
    env.insert(
        "spaceCompact".to_string(),
        Scheme::poly(vec![SCHEME_VAR_BASE], Type::fun(space_a.clone(), Type::Unit)),
    );
    env.insert(
        "spaceFree".to_string(),
        Scheme::poly(vec![SCHEME_VAR_BASE], Type::fun(space_a.clone(), Type::Unit)),
    );
    env.insert(
        "spaceAlive".to_string(),
        Scheme::poly(vec![SCHEME_VAR_BASE], Type::fun(space_a.clone(), Type::Bool)),
    );
    env.insert(
        "spaceDiffDepth".to_string(),
        Scheme::poly(vec![SCHEME_VAR_BASE], Type::fun(space_a.clone(), Type::Int)),
    );
    env.insert(
        "spaceIsDiff".to_string(),
        Scheme::poly(vec![SCHEME_VAR_BASE], Type::fun(space_a, Type::Bool)),
    );
    env.insert(
        "memoryStats".to_string(),
        Scheme::mono(Type::fun(Type::Unit, Type::String)),
    );
    env.insert(
        "memoryResetStats".to_string(),
        Scheme::mono(Type::fun(Type::Unit, Type::Unit)),
    );
    env.insert(
        "forever".to_string(),
        Scheme::poly(
            vec![SCHEME_VAR_BASE],
            Type::fun(Type::fun(Type::Unit, v(0)), Type::Unit),
        ),
    );
    env.insert(
        "whileLoop".to_string(),
        Scheme::mono(Type::fun(
            Type::fun(Type::Unit, Type::Bool),
            Type::fun(Type::fun(Type::Unit, Type::Unit), Type::Unit),
        )),
    );
    env.insert(
        "strChars".to_string(),
        Scheme::mono(Type::fun(
            Type::String,
            Type::Con("List".to_string(), vec![Type::String]),
        )),
    );
    env.insert(
        "splitLines".to_string(),
        Scheme::mono(Type::fun(
            Type::String,
            Type::Con("List".to_string(), vec![Type::String]),
        )),
    );
    for name in ["strContains", "strStartsWith"] {
        env.insert(
            name.to_string(),
            Scheme::mono(Type::fun(
                Type::String,
                Type::fun(Type::String, Type::Bool),
            )),
        );
    }
    env.insert(
        "charCode".to_string(),
        Scheme::mono(Type::fun(Type::String, Type::Int)),
    );

    // Float, low-precision formats, subnormal control, and quantized math.
    env.insert(
        "floatToStr".to_string(),
        Scheme::mono(Type::fun(Type::Float, Type::String)),
    );
    env.insert(
        "strToFloat".to_string(),
        Scheme::mono(Type::fun(Type::String, Type::Float)),
    );
    env.insert(
        "intToFloat".to_string(),
        Scheme::mono(Type::fun(Type::Int, Type::Float)),
    );
    env.insert(
        "floatToInt".to_string(),
        Scheme::mono(Type::fun(Type::Float, Type::Int)),
    );
    env.insert(
        "setFlushToZero".to_string(),
        Scheme::mono(Type::fun(Type::Bool, Type::Unit)),
    );
    env.insert(
        "setDenormalsAreZero".to_string(),
        Scheme::mono(Type::fun(Type::Bool, Type::Unit)),
    );
    env.insert(
        "floatControlState".to_string(),
        Scheme::mono(Type::fun(Type::Unit, Type::Tuple(vec![Type::Bool, Type::Bool]))),
    );
    for name in ["floatSqrt", "floatExp", "floatLog", "floatTanh", "floatSin", "floatCos", "erf", "erfc"] {
        env.insert(
            name.to_string(),
            Scheme::mono(Type::fun(Type::Float, Type::Float)),
        );
    }
    env.insert(
        "floatPow".to_string(),
        Scheme::mono(Type::fun(Type::Float, Type::fun(Type::Float, Type::Float))),
    );
    for name in ["toF16", "toBF16", "toFP8"] {
        env.insert(
            name.to_string(),
            Scheme::mono(Type::fun(Type::Float, Type::Int)),
        );
    }
    for name in ["fromF16", "fromBF16", "fromFP8"] {
        env.insert(
            name.to_string(),
            Scheme::mono(Type::fun(Type::Int, Type::Float)),
        );
    }
    env.insert(
        "dequantizeU8".to_string(),
        Scheme::mono(Type::fun(
            Type::Con("List".to_string(), vec![Type::Int]),
            Type::fun(
                Type::Float,
                Type::fun(
                    Type::Int,
                    Type::Con("List".to_string(), vec![Type::Float]),
                ),
            ),
        )),
    );
    env.insert(
        "dequantizeI8".to_string(),
        Scheme::mono(Type::fun(
            Type::Con("List".to_string(), vec![Type::Int]),
            Type::fun(
                Type::Float,
                Type::Con("List".to_string(), vec![Type::Float]),
            ),
        )),
    );
    env.insert(
        "u8DotI8".to_string(),
        Scheme::mono(Type::fun(
            Type::Con("List".to_string(), vec![Type::Int]),
            Type::fun(
                Type::Con("List".to_string(), vec![Type::Int]),
                Type::Int,
            ),
        )),
    );

    // Memory mapping, sockets, processes, and CPU topology.
    env.insert(
        "mapFile".to_string(),
        Scheme::mono(Type::fun(Type::String, Type::Con("Mapped".to_string(), vec![]))),
    );
    env.insert(
        "mappedLength".to_string(),
        Scheme::mono(Type::fun(Type::Con("Mapped".to_string(), vec![]), Type::Int)),
    );
    env.insert(
        "mappedSlice".to_string(),
        Scheme::mono(Type::fun(
            Type::Con("Mapped".to_string(), vec![]),
            Type::fun(
                Type::Int,
                Type::fun(Type::Int, Type::String),
            ),
        )),
    );
    env.insert(
        "mappedByteAt".to_string(),
        Scheme::mono(Type::fun(
            Type::Con("Mapped".to_string(), vec![]),
            Type::fun(Type::Int, Type::Int),
        )),
    );
    for name in ["mlockMapped", "munlockMapped"] {
        env.insert(
            name.to_string(),
            Scheme::mono(Type::fun(Type::Con("Mapped".to_string(), vec![]), Type::Unit)),
        );
    }
    env.insert(
        "madviseMapped".to_string(),
        Scheme::mono(Type::fun(
            Type::Con("Mapped".to_string(), vec![]),
            Type::fun(Type::Int, Type::Unit),
        )),
    );
    env.insert(
        "numaBindMapped".to_string(),
        Scheme::mono(Type::fun(
            Type::Con("Mapped".to_string(), vec![]),
            Type::fun(Type::Int, Type::Unit),
        )),
    );
    env.insert(
        "readFileDirect".to_string(),
        Scheme::mono(Type::fun(Type::String, Type::String)),
    );
    env.insert(
        "tcpListen".to_string(),
        Scheme::mono(Type::fun(Type::Int, Type::Int)),
    );
    env.insert(
        "tcpListenOn".to_string(),
        Scheme::mono(Type::fun(
            Type::String,
            Type::fun(Type::Int, Type::Int),
        )),
    );
    env.insert(
        "tcpLocalPort".to_string(),
        Scheme::mono(Type::fun(Type::Int, Type::Int)),
    );
    env.insert(
        "tcpAccept".to_string(),
        Scheme::mono(Type::fun(Type::Int, Type::Int)),
    );
    env.insert(
        "tcpConnect".to_string(),
        Scheme::mono(Type::fun(
            Type::String,
            Type::fun(Type::Int, Type::Int),
        )),
    );
    env.insert(
        "tcpRead".to_string(),
        Scheme::mono(Type::fun(
            Type::Int,
            Type::fun(Type::Int, Type::String),
        )),
    );
    env.insert(
        "tcpWrite".to_string(),
        Scheme::mono(Type::fun(
            Type::Int,
            Type::fun(Type::String, Type::Unit),
        )),
    );
    env.insert(
        "tcpClose".to_string(),
        Scheme::mono(Type::fun(Type::Int, Type::Unit)),
    );
    env.insert(
        "tcpSetZeroCopy".to_string(),
        Scheme::mono(Type::fun(
            Type::Int,
            Type::fun(Type::Bool, Type::Unit),
        )),
    );
    env.insert(
        "envVar".to_string(),
        Scheme::mono(Type::fun(Type::String, Type::String)),
    );
    env.insert(
        "argCount".to_string(),
        Scheme::mono(Type::fun(Type::Unit, Type::Int)),
    );
    env.insert(
        "argAt".to_string(),
        Scheme::mono(Type::fun(Type::Int, Type::String)),
    );
    env.insert(
        "runCommand".to_string(),
        Scheme::mono(Type::fun(
            Type::String,
            Type::fun(
                Type::Con("List".to_string(), vec![Type::String]),
                Type::String,
            ),
        )),
    );
    env.insert(
        "nowNanos".to_string(),
        Scheme::mono(Type::fun(Type::Unit, Type::Int)),
    );
    env.insert(
        "availableParallelism".to_string(),
        Scheme::mono(Type::fun(Type::Unit, Type::Int)),
    );
    env.insert(
        "pinCpu".to_string(),
        Scheme::mono(Type::fun(Type::Int, Type::Unit)),
    );

    env
}

#[derive(Clone)]
pub struct TypeChecker {
    next_var: usize,
    subst: Vec<Option<Type>>,
    pub env: TypeEnv,
    pub ctors: HashMap<String, CtorInfo>,
    pub short_ctors: HashMap<String, String>,
    pub ambiguous_ctors: HashSet<String>,
    pub enums: HashMap<String, EnumInfo>,
    pub structs: HashMap<String, StructInfo>,
    pub data_arities: HashMap<String, usize>,
    rigid_scope: HashMap<String, Type>,
    depth: usize,
    max_depth: usize,
}

impl TypeChecker {
    pub fn new() -> Self {
        TypeChecker {
            next_var: 0,
            subst: Vec::new(),
            env: builtin_type_env(),
            ctors: HashMap::new(),
            short_ctors: HashMap::new(),
            ambiguous_ctors: HashSet::new(),
            enums: HashMap::new(),
            structs: HashMap::new(),
            data_arities: HashMap::new(),
            rigid_scope: HashMap::new(),
            depth: 0,
            max_depth: 2_000,
        }
    }

    fn fresh(&mut self) -> Type {
        let id = self.next_var;
        self.next_var += 1;
        self.subst.push(None);
        Type::Var(id)
    }

    pub fn resolve(&self, ty: &Type) -> Type {
        match ty {
            Type::Var(id) => {
                if *id < self.subst.len() {
                    if let Some(bound) = &self.subst[*id] {
                        return self.resolve(bound);
                    }
                }
                Type::Var(*id)
            }
            Type::Rigid(name) => Type::Rigid(name.clone()),
            Type::Fun(a, b) => Type::fun(self.resolve(a), self.resolve(b)),
            Type::Tuple(elems) => Type::Tuple(elems.iter().map(|t| self.resolve(t)).collect()),
            Type::Con(name, args) => {
                Type::Con(name.clone(), args.iter().map(|t| self.resolve(t)).collect())
            }
            other => other.clone(),
        }
    }

    fn occurs(&self, id: usize, ty: &Type) -> bool {
        match self.resolve(ty) {
            Type::Var(v) => v == id,
            Type::Fun(a, b) => self.occurs(id, &a) || self.occurs(id, &b),
            Type::Tuple(elems) => elems.iter().any(|t| self.occurs(id, t)),
            Type::Con(_, args) => args.iter().any(|t| self.occurs(id, t)),
            _ => false,
        }
    }

    fn unify(&mut self, a: &Type, b: &Type, span: Span) -> Result<()> {
        let a = self.resolve(a);
        let b = self.resolve(b);
        match (&a, &b) {
            (Type::Int, Type::Int)
            | (Type::Float, Type::Float)
            | (Type::Bool, Type::Bool)
            | (Type::String, Type::String)
            | (Type::Unit, Type::Unit) => Ok(()),
            (Type::Rigid(x), Type::Rigid(y)) if x == y => Ok(()),
            (Type::Var(x), Type::Var(y)) if x == y => Ok(()),
            (Type::Var(x), other) => {
                if self.occurs(*x, other) {
                    return Err(Error::at(
                        format!("infinite type: cannot construct {} with itself", a.pretty()),
                        span,
                    ));
                }
                if *x >= self.subst.len() {
                    return Err(Error::at("internal error: unknown type variable", span));
                }
                self.subst[*x] = Some(other.clone());
                Ok(())
            }
            (other, Type::Var(y)) => {
                if self.occurs(*y, other) {
                    return Err(Error::at(
                        format!("infinite type: cannot construct {} with itself", b.pretty()),
                        span,
                    ));
                }
                if *y >= self.subst.len() {
                    return Err(Error::at("internal error: unknown type variable", span));
                }
                self.subst[*y] = Some(other.clone());
                Ok(())
            }
            (Type::Fun(a1, a2), Type::Fun(b1, b2)) => {
                self.unify(a1, b1, span)?;
                self.unify(a2, b2, span)
            }
            (Type::Tuple(xs), Type::Tuple(ys)) if xs.len() == ys.len() => {
                for (x, y) in xs.iter().zip(ys.iter()) {
                    self.unify(x, y, span)?;
                }
                Ok(())
            }
            (Type::Con(n1, xs), Type::Con(n2, ys)) if n1 == n2 && xs.len() == ys.len() => {
                for (x, y) in xs.iter().zip(ys.iter()) {
                    self.unify(x, y, span)?;
                }
                Ok(())
            }
            _ => Err(Error::at(
                format!("type mismatch: expected {}, found {}", a.pretty(), b.pretty()),
                span,
            )),
        }
    }

    fn instantiate(&mut self, scheme: &Scheme) -> Type {
        if scheme.vars.is_empty() {
            return scheme.ty.clone();
        }
        let mut mapping = HashMap::new();
        for &v in &scheme.vars {
            mapping.insert(v, self.fresh());
        }
        substitute(&scheme.ty, &mapping)
    }

    pub fn generalize(&self, env: &TypeEnv, ty: &Type) -> Scheme {
        let ty = self.resolve(ty);
        let mut fv_ty = HashSet::new();
        collect_free(&ty, &mut fv_ty);

        let mut fv_env = HashSet::new();
        for scheme in env.values() {
            let resolved = self.resolve(&scheme.ty);
            let mut fv = HashSet::new();
            collect_free(&resolved, &mut fv);
            for v in &scheme.vars {
                fv.remove(v);
            }
            fv_env.extend(fv);
        }

        let mut vars: Vec<usize> = fv_ty.difference(&fv_env).copied().collect();
        vars.sort_unstable();
        Scheme { vars, ty }
    }

    fn decompose_fun(&self, ty: &Type, arity: usize, span: Span) -> Result<(Vec<Type>, Type)> {
        let mut current = self.resolve(ty);
        let mut args = Vec::new();
        for _ in 0..arity {
            match current {
                Type::Fun(a, b) => {
                    args.push(*a);
                    current = self.resolve(&b);
                }
                _ => {
                    return Err(Error::at(
                        "internal error: constructor has a non-function type",
                        span,
                    ))
                }
            }
        }
        Ok((args, current))
    }

    fn convert_type_expr(
        &mut self,
        te: &TypeExpr,
        type_vars: &HashMap<String, Type>,
        span: Span,
    ) -> Result<Type> {
        match te {
            TypeExpr::TyName(name, args) => {
                if let Some(t) = type_vars.get(name) {
                    if !args.is_empty() {
                        return Err(Error::at(
                            format!("type variable `{}` takes no arguments", name),
                            span,
                        ));
                    }
                    return Ok(t.clone());
                }
                if name == "Space" {
                    if args.len() != 1 {
                        return Err(Error::at(
                            format!(
                                "type `Space` expects 1 argument, found {}",
                                args.len()
                            ),
                            span,
                        ));
                    }
                    let inner = self.convert_type_expr(&args[0], type_vars, span)?;
                    return Ok(Type::Con("Space".to_string(), vec![inner]));
                }
                match name.as_str() {
                    "Int" | "Float" | "Bool" | "String" | "Unit" | "Mapped" => {
                        if !args.is_empty() {
                            return Err(Error::at(
                                format!("type `{}` takes no arguments", name),
                                span,
                            ));
                        }
                        return Ok(match name.as_str() {
                            "Int" => Type::Int,
                            "Float" => Type::Float,
                            "Bool" => Type::Bool,
                            "String" => Type::String,
                            "Mapped" => Type::Con("Mapped".to_string(), vec![]),
                            _ => Type::Unit,
                        });
                    }
                    _ => {}
                }
                let arity = self
                    .data_arities
                    .get(name)
                    .copied()
                    .ok_or_else(|| Error::at(format!("unknown type `{}`", name), span))?;
                if args.len() != arity {
                    return Err(Error::at(
                        format!(
                            "type `{}` expects {} argument{}, found {}",
                            name,
                            arity,
                            if arity == 1 { "" } else { "s" },
                            args.len()
                        ),
                        span,
                    ));
                }
                let mut converted = Vec::new();
                for a in args {
                    converted.push(self.convert_type_expr(a, type_vars, span)?);
                }
                Ok(Type::Con(name.clone(), converted))
            }
            TypeExpr::TyFun(a, b) => {
                let a = self.convert_type_expr(a, type_vars, span)?;
                let b = self.convert_type_expr(b, type_vars, span)?;
                Ok(Type::fun(a, b))
            }
            TypeExpr::TyTuple(elems) => {
                let mut converted = Vec::new();
                for e in elems {
                    converted.push(self.convert_type_expr(e, type_vars, span)?);
                }
                Ok(Type::Tuple(converted))
            }
            TypeExpr::TyUnit => Ok(Type::Unit),
        }
    }

    fn annotation_type(&mut self, te: &TypeExpr, span: Span) -> Result<Type> {
        let vars = self.rigid_scope.clone();
        self.convert_type_expr(te, &vars, span)
    }

    fn is_builtin_type_name(name: &str) -> bool {
        matches!(
            name,
            "Int" | "Float" | "Bool" | "String" | "Unit" | "Space" | "Mapped"
        )
    }

    fn register_short_ctor(&mut self, short: &str, full: &str, scheme: &Scheme) {
        if self.ambiguous_ctors.contains(short) {
            return;
        }
        if let Some(existing) = self.short_ctors.get(short) {
            if existing != full {
                self.ambiguous_ctors.insert(short.to_string());
                self.short_ctors.remove(short);
                self.env.remove(short);
            }
        } else {
            self.short_ctors.insert(short.to_string(), full.to_string());
            self.env.insert(short.to_string(), scheme.clone());
        }
    }

    pub fn register_type_decls(
        &mut self,
        enums: &[&EnumDecl],
        structs: &[&StructDecl],
    ) -> Result<()> {
        for e in enums {
            if Self::is_builtin_type_name(&e.name) {
                return Err(Error::at(
                    format!("cannot redefine built-in type `{}`", e.name),
                    e.span,
                ));
            }
            if self.data_arities.contains_key(&e.name) {
                return Err(Error::at(
                    format!("type `{}` is already defined", e.name),
                    e.span,
                ));
            }
            self.data_arities.insert(e.name.clone(), e.params.len());
            for p in &e.params {
                if Self::is_builtin_type_name(p) || self.data_arities.contains_key(p) {
                    return Err(Error::at(
                        format!("type parameter `{}` shadows an existing type", p),
                        e.span,
                    ));
                }
            }
        }
        for s in structs {
            if Self::is_builtin_type_name(&s.name) {
                return Err(Error::at(
                    format!("cannot redefine built-in type `{}`", s.name),
                    s.span,
                ));
            }
            if self.data_arities.contains_key(&s.name) {
                return Err(Error::at(
                    format!("type `{}` is already defined", s.name),
                    s.span,
                ));
            }
            self.data_arities.insert(s.name.clone(), s.params.len());
            for p in &s.params {
                if Self::is_builtin_type_name(p) || self.data_arities.contains_key(p) {
                    return Err(Error::at(
                        format!("type parameter `{}` shadows an existing type", p),
                        s.span,
                    ));
                }
            }
        }

        for e in enums {
            let mut vars = HashMap::new();
            let mut param_vars = Vec::new();
            for (i, p) in e.params.iter().enumerate() {
                let v = Type::Var(SCHEME_VAR_BASE + i);
                vars.insert(p.clone(), v.clone());
                param_vars.push(v);
            }
            let result = Type::Con(e.name.clone(), param_vars);
            let mut variant_names = Vec::new();
            for v in &e.variants {
                let full = format!("{}::{}", e.name, v.name);
                if self.ctors.contains_key(&full) {
                    return Err(Error::at(
                        format!("variant `{}` is already defined", full),
                        v.span,
                    ));
                }
                let mut field_tys = Vec::new();
                for f in &v.fields {
                    field_tys.push(self.convert_type_expr(f, &vars, v.span)?);
                }
                let mut ty = result.clone();
                for ft in field_tys.into_iter().rev() {
                    ty = Type::fun(ft, ty);
                }
                let scheme = Scheme::poly(
                    (0..e.params.len()).map(|i| SCHEME_VAR_BASE + i).collect(),
                    ty,
                );
                self.ctors.insert(
                    full.clone(),
                    CtorInfo {
                        arity: v.fields.len(),
                        scheme: scheme.clone(),
                        enum_name: e.name.clone(),
                        variant_name: v.name.clone(),
                    },
                );
                self.env.insert(full.clone(), scheme.clone());
                self.register_short_ctor(&v.name, &full, &scheme);
                variant_names.push(full);
            }
            self.enums.insert(
                e.name.clone(),
                EnumInfo {
                    name: e.name.clone(),
                    params: e.params.clone(),
                    variants: variant_names,
                },
            );
        }

        for s in structs {
            let mut vars = HashMap::new();
            for (i, p) in s.params.iter().enumerate() {
                vars.insert(p.clone(), Type::Var(SCHEME_VAR_BASE + i));
            }
            let mut fields = Vec::new();
            let mut seen = HashSet::new();
            for f in &s.fields {
                if !seen.insert(f.name.clone()) {
                    return Err(Error::at(
                        format!("duplicate field `{}` in struct `{}`", f.name, s.name),
                        f.span,
                    ));
                }
                let ty = self.convert_type_expr(&f.ty, &vars, f.span)?;
                fields.push((f.name.clone(), ty));
            }
            self.structs.insert(
                s.name.clone(),
                StructInfo {
                    name: s.name.clone(),
                    params: s.params.clone(),
                    fields,
                },
            );
        }
        Ok(())
    }

    fn build_fn_types(&mut self, decl: &FnDecl) -> Result<(Scheme, Vec<Type>, Type)> {
        let mut scheme_vars = HashMap::new();
        for (i, g) in decl.generics.iter().enumerate() {
            if Self::is_builtin_type_name(g) || self.data_arities.contains_key(g) {
                return Err(Error::at(
                    format!("type parameter `{}` shadows an existing type", g),
                    decl.span,
                ));
            }
            scheme_vars.insert(g.clone(), Type::Var(SCHEME_VAR_BASE + i));
        }
        let mut rigid_vars = HashMap::new();
        for g in &decl.generics {
            rigid_vars.insert(g.clone(), Type::Rigid(g.clone()));
        }
        let mut param_tys_scheme = Vec::new();
        let mut param_tys_rigid = Vec::new();
        for p in &decl.params {
            param_tys_scheme.push(self.convert_type_expr(&p.ty, &scheme_vars, p.span)?);
            param_tys_rigid.push(self.convert_type_expr(&p.ty, &rigid_vars, p.span)?);
        }
        let ret_scheme = self.convert_type_expr(&decl.ret, &scheme_vars, decl.span)?;
        let ret_rigid = self.convert_type_expr(&decl.ret, &rigid_vars, decl.span)?;

        let mut scheme_ty = ret_scheme;
        for t in param_tys_scheme.into_iter().rev() {
            scheme_ty = Type::fun(t, scheme_ty);
        }
        if decl.params.is_empty() {
            scheme_ty = Type::fun(Type::Unit, scheme_ty);
        }
        let scheme = Scheme::poly(
            (0..decl.generics.len())
                .map(|i| SCHEME_VAR_BASE + i)
                .collect(),
            scheme_ty,
        );
        Ok((scheme, param_tys_rigid, ret_rigid))
    }

    pub fn check_program(&mut self, program: &Program) -> Result<()> {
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
        self.register_type_decls(&enums, &structs)?;

        let mut declared = HashSet::new();
        let mut fn_checks = Vec::new();
        for f in fns {
            if !declared.insert(f.name.clone()) {
                return Err(Error::at(
                    format!("duplicate top-level definition `{}`", f.name),
                    f.span,
                ));
            }
            let (scheme, param_tys, ret_ty) = self.build_fn_types(f)?;
            self.env.insert(f.name.clone(), scheme);
            fn_checks.push((f, param_tys, ret_ty));
        }

        for c in consts {
            if !declared.insert(c.name.clone()) {
                return Err(Error::at(
                    format!("duplicate top-level definition `{}`", c.name),
                    c.span,
                ));
            }
            self.check_const(c)?;
        }

        for (f, param_tys, ret_ty) in fn_checks {
            self.check_fn(f, &param_tys, &ret_ty)?;
        }

        if let Some(scheme) = self.env.get("main").cloned() {
            let main_ty = self.instantiate(&scheme);
            let ret = self.fresh();
            let expected = Type::fun(Type::Unit, ret);
            self.unify(&main_ty, &expected, Span::default())?;
        }
        Ok(())
    }

    fn check_const(&mut self, decl: &ConstDecl) -> Result<()> {
        let empty = HashMap::new();
        let ann = self.convert_type_expr(&decl.ty, &empty, decl.span)?;
        let env = self.env.clone();
        let value_ty = self.infer(&decl.value, &env)?;
        self.unify(&value_ty, &ann, decl.span)?;
        self.env
            .insert(decl.name.clone(), Scheme::mono(self.resolve(&ann)));
        Ok(())
    }

    fn check_fn(&mut self, decl: &FnDecl, param_tys: &[Type], ret_ty: &Type) -> Result<()> {
        let old_scope = self.rigid_scope.clone();
        self.rigid_scope = decl
            .generics
            .iter()
            .map(|g| (g.clone(), Type::Rigid(g.clone())))
            .collect();
        let result = self.check_fn_inner(decl, param_tys, ret_ty);
        self.rigid_scope = old_scope;
        result
    }

    fn check_fn_inner(&mut self, decl: &FnDecl, param_tys: &[Type], ret_ty: &Type) -> Result<()> {
        let mut local_env = self.env.clone();
        let mut seen = HashSet::new();
        for (p, ty) in decl.params.iter().zip(param_tys.iter()) {
            self.require_irrefutable(&p.pattern, "function parameter")?;
            let mut bindings = Vec::new();
            self.check_pattern(&p.pattern, ty, &mut bindings)?;
            for (name, bty) in bindings {
                if !seen.insert(name.clone()) {
                    return Err(Error::at(
                        format!("duplicate parameter `{}`", name),
                        p.span,
                    ));
                }
                local_env.insert(name, Scheme::mono(bty));
            }
        }
        for req in &decl.requires {
            let ty = self.infer(req, &local_env)?;
            self.unify(&ty, &Type::Bool, req.span)?;
        }
        let body_ty = self.infer(&decl.body, &local_env)?;
        self.unify(&body_ty, ret_ty, decl.body.span)?;
        if !decl.ensures.is_empty() {
            let mut result_env = local_env.clone();
            result_env.insert("result".to_string(), Scheme::mono(ret_ty.clone()));
            for ens in &decl.ensures {
                let ty = self.infer(ens, &result_env)?;
                self.unify(&ty, &Type::Bool, ens.span)?;
            }
        }
        Ok(())
    }

    pub fn infer_expr_type(&mut self, expr: &Expr) -> Result<Type> {
        let env = self.env.clone();
        let ty = self.infer(expr, &env)?;
        Ok(self.resolve(&ty))
    }

    fn is_irrefutable(&self, pat: &Pattern) -> bool {
        match &pat.kind {
            PatternKind::Wildcard | PatternKind::Var(_) | PatternKind::Unit => true,
            PatternKind::Tuple(ps) => ps.iter().all(|p| self.is_irrefutable(p)),
            PatternKind::Annotated { pattern, .. } => self.is_irrefutable(pattern),
            PatternKind::Ctor { name, args } => {
                let Ok(full) = self.resolve_ctor_name(name, pat.span) else {
                    return false;
                };
                let Some(info) = self.ctors.get(&full) else {
                    return false;
                };
                let Some(einfo) = self.enums.get(&info.enum_name) else {
                    return false;
                };
                einfo.variants.len() == 1 && args.iter().all(|p| self.is_irrefutable(p))
            }
            _ => false,
        }
    }

    fn require_irrefutable(&self, pat: &Pattern, context: &str) -> Result<()> {
        if self.is_irrefutable(pat) {
            Ok(())
        } else {
            Err(Error::at(
                format!("refutable pattern in {}; use `match` instead", context),
                pat.span,
            ))
        }
    }

    fn check_expr(&mut self, expr: &Expr, expected: &Type, env: &TypeEnv) -> Result<()> {
        match &expr.kind {
            ExprKind::Lambda { param, body } => {
                let expected = self.resolve(expected);
                match expected {
                    Type::Fun(arg_ty, ret_ty) => {
                        self.require_irrefutable(param, "lambda parameter")?;
                        let mut bindings = Vec::new();
                        self.check_pattern(param, &arg_ty, &mut bindings)?;
                        let mut body_env = env.clone();
                        for (name, ty) in bindings {
                            body_env.insert(name, Scheme::mono(ty));
                        }
                        self.check_expr(body, &ret_ty, &body_env)
                    }
                    Type::Var(_) => {
                        let actual = self.infer(expr, env)?;
                        self.unify(&actual, &expected, expr.span)
                    }
                    other => {
                        let actual = self.infer(expr, env)?;
                        self.unify(&actual, &other, expr.span)
                    }
                }
            }
            _ => {
                let actual = self.infer(expr, env)?;
                self.unify(&actual, expected, expr.span)
            }
        }
    }

    fn to_cov_pat(&self, pat: &Pattern) -> Result<CovPat> {
        match &pat.kind {
            PatternKind::Wildcard | PatternKind::Var(_) => Ok(CovPat::Wild),
            PatternKind::Bool(b) => Ok(CovPat::Bool(*b)),
            PatternKind::Unit => Ok(CovPat::Unit),
            PatternKind::Int(n) => Ok(CovPat::IntLit(*n)),
            PatternKind::Float(n) => Ok(CovPat::FloatLit(n.to_bits())),
            PatternKind::String(s) => Ok(CovPat::StrLit(s.clone())),
            PatternKind::Tuple(ps) => {
                let mut out = Vec::new();
                for p in ps {
                    out.push(self.to_cov_pat(p)?);
                }
                Ok(CovPat::Tuple(out))
            }
            PatternKind::Ctor { name, args } => {
                let full = self.resolve_ctor_name(name, pat.span)?;
                let mut out = Vec::new();
                for p in args {
                    out.push(self.to_cov_pat(p)?);
                }
                Ok(CovPat::Ctor(full, out))
            }
            PatternKind::Annotated { pattern, .. } => self.to_cov_pat(pattern),
        }
    }

    fn covered_rows(
        &mut self,
        types: &[Type],
        rows: &[Vec<CovPat>],
        span: Span,
    ) -> Result<bool> {
        if types.is_empty() {
            return Ok(!rows.is_empty());
        }
        if rows.is_empty() {
            return Ok(false);
        }
        if rows
            .iter()
            .any(|row| row.iter().all(|p| matches!(p, CovPat::Wild)))
        {
            return Ok(true);
        }
        let ty = self.resolve(&types[0]);
        let rest_types = &types[1..];
        match ty {
            Type::Bool => {
                for b in [true, false] {
                    let mut subrows = Vec::new();
                    for row in rows {
                        match &row[0] {
                            CovPat::Wild => subrows.push(row[1..].to_vec()),
                            CovPat::Bool(v) if *v == b => subrows.push(row[1..].to_vec()),
                            _ => {}
                        }
                    }
                    if !self.covered_rows(rest_types, &subrows, span)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Type::Unit => {
                let mut subrows = Vec::new();
                for row in rows {
                    if matches!(&row[0], CovPat::Wild | CovPat::Unit) {
                        subrows.push(row[1..].to_vec());
                    }
                }
                self.covered_rows(rest_types, &subrows, span)
            }
            Type::Tuple(elems) => {
                let arity = elems.len();
                let mut sub_types = elems;
                sub_types.extend_from_slice(rest_types);
                let mut subrows = Vec::new();
                for row in rows {
                    match &row[0] {
                        CovPat::Wild => {
                            let mut r = vec![CovPat::Wild; arity];
                            r.extend_from_slice(&row[1..]);
                            subrows.push(r);
                        }
                        CovPat::Tuple(ps) if ps.len() == arity => {
                            let mut r = ps.clone();
                            r.extend_from_slice(&row[1..]);
                            subrows.push(r);
                        }
                        _ => {}
                    }
                }
                self.covered_rows(&sub_types, &subrows, span)
            }
            Type::Con(ref name, ref type_args) if self.enums.contains_key(name) => {
                let einfo = self.enums.get(name).cloned().ok_or_else(|| {
                    Error::at(format!("internal error: unknown enum `{}`", name), span)
                })?;
                for variant in &einfo.variants {
                    let info = self.ctors.get(variant).cloned().ok_or_else(|| {
                        Error::at(format!("internal error: unknown constructor `{}`", variant), span)
                    })?;
                    let (raw_arg_tys, _) = self.decompose_fun(&info.scheme.ty, info.arity, span)?;
                    let mut mapping = HashMap::new();
                    for (i, arg) in type_args.iter().enumerate() {
                        mapping.insert(SCHEME_VAR_BASE + i, arg.clone());
                    }
                    let arg_tys: Vec<Type> =
                        raw_arg_tys.iter().map(|t| substitute(t, &mapping)).collect();
                    let arity = info.arity;
                    let mut sub_types = arg_tys;
                    sub_types.extend_from_slice(rest_types);
                    let mut subrows = Vec::new();
                    for row in rows {
                        match &row[0] {
                            CovPat::Wild => {
                                let mut r = vec![CovPat::Wild; arity];
                                r.extend_from_slice(&row[1..]);
                                subrows.push(r);
                            }
                            CovPat::Ctor(full, ps)
                                if full == variant && ps.len() == arity =>
                            {
                                let mut r = ps.clone();
                                r.extend_from_slice(&row[1..]);
                                subrows.push(r);
                            }
                            _ => {}
                        }
                    }
                    if !self.covered_rows(&sub_types, &subrows, span)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            _ => {
                let mut subrows = Vec::new();
                for row in rows {
                    if matches!(&row[0], CovPat::Wild) {
                        subrows.push(row[1..].to_vec());
                    }
                }
                if subrows.is_empty() {
                    return Ok(false);
                }
                self.covered_rows(rest_types, &subrows, span)
            }
        }
    }

    fn check_match_exhaustive(
        &mut self,
        scrut_ty: &Type,
        arms: &[MatchArm],
        span: Span,
    ) -> Result<()> {
        let mut rows = Vec::new();
        for arm in arms {
            rows.push(vec![self.to_cov_pat(&arm.pattern)?]);
        }
        let ty = self.resolve(scrut_ty);
        if !self.covered_rows(&[ty], &rows, span)? {
            return Err(Error::at(
                "non-exhaustive match: not all possible values are covered",
                span,
            ));
        }
        Ok(())
    }

    fn resolve_ctor_name(&self, name: &str, span: Span) -> Result<String> {
        if name.contains("::") {
            if self.ctors.contains_key(name) {
                Ok(name.to_string())
            } else {
                Err(Error::at(format!("unknown constructor `{}`", name), span))
            }
        } else if let Some(full) = self.short_ctors.get(name) {
            Ok(full.clone())
        } else if self.ambiguous_ctors.contains(name) {
            Err(Error::at(
                format!("constructor `{}` is ambiguous; qualify it with its enum name", name),
                span,
            ))
        } else {
            Err(Error::at(format!("unknown constructor `{}`", name), span))
        }
    }

    fn infer(&mut self, expr: &Expr, env: &TypeEnv) -> Result<Type> {
        if self.depth >= self.max_depth {
            return Err(Error::at(
                "type inference nesting limit exceeded (possible deeply nested expression)",
                expr.span,
            ));
        }
        self.depth += 1;
        let result = self.infer_inner(expr, env);
        self.depth -= 1;
        result
    }

    #[inline(never)]
    fn infer_inner(&mut self, expr: &Expr, env: &TypeEnv) -> Result<Type> {
        match &expr.kind {
            ExprKind::Int(_) => Ok(Type::Int),
            ExprKind::Float(_) => Ok(Type::Float),
            ExprKind::Bool(_) => Ok(Type::Bool),
            ExprKind::String(_) => Ok(Type::String),
            ExprKind::Unit => Ok(Type::Unit),
            ExprKind::Var(name) => {
                let scheme = env
                    .get(name)
                    .ok_or_else(|| Error::at(format!("unbound variable `{}`", name), expr.span))?;
                Ok(self.instantiate(scheme))
            }
            ExprKind::Lambda { param, body } => {
                self.require_irrefutable(param, "lambda parameter")?;
                let arg_ty = self.fresh();
                let mut bindings = Vec::new();
                self.check_pattern(param, &arg_ty, &mut bindings)?;
                let mut body_env = env.clone();
                for (name, ty) in bindings {
                    body_env.insert(name, Scheme::mono(ty));
                }
                let body_ty = self.infer(body, &body_env)?;
                Ok(Type::fun(arg_ty, body_ty))
            }
            ExprKind::Call(callee, args) => {
                let mut current = self.infer(callee, env)?;
                if args.is_empty() {
                    let ret = self.fresh();
                    self.unify(&current, &Type::fun(Type::Unit, ret.clone()), expr.span)?;
                    return Ok(ret);
                }
                for arg in args {
                    let resolved = self.resolve(&current);
                    let (arg_ty, ret_ty) = match resolved {
                        Type::Fun(a, r) => (*a, *r),
                        Type::Var(_) => {
                            let a = self.fresh();
                            let r = self.fresh();
                            self.unify(&current, &Type::fun(a.clone(), r.clone()), expr.span)?;
                            (a, r)
                        }
                        other => {
                            let a = self.fresh();
                            let r = self.fresh();
                            self.unify(&other, &Type::fun(a.clone(), r.clone()), expr.span)?;
                            (a, r)
                        }
                    };
                    self.check_expr(arg, &arg_ty, env)?;
                    current = ret_ty;
                }
                Ok(current)
            }
            ExprKind::Block { stmts, tail } => {
                let mut block_env = env.clone();
                for stmt in stmts {
                    match stmt {
                        Stmt::Let {
                            pattern,
                            value,
                            ty,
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
                                let name = match &pattern.kind {
                                    PatternKind::Var(name) => name.clone(),
                                    _ => {
                                        return Err(Error::at(
                                            "a recursive let binding must be a plain variable",
                                            *span,
                                        ))
                                    }
                                };
                                let outer_env = block_env.clone();
                                let t = self.fresh();
                                let mut infer_env = outer_env.clone();
                                infer_env.insert(name.clone(), Scheme::mono(t.clone()));
                                let value_ty = if let Some(te) = ty {
                                    let ann = self.annotation_type(te, *span)?;
                                    self.unify(&t, &ann, *span)?;
                                    self.check_expr(value, &ann, &infer_env)?;
                                    ann
                                } else {
                                    self.infer(value, &infer_env)?
                                };
                                self.unify(&value_ty, &t, *span)?;
                                let scheme = self.generalize(&outer_env, &t);
                                block_env.insert(name, scheme);
                            } else {
                                self.require_irrefutable(pattern, "let binding")?;
                                let final_ty = if let Some(te) = ty {
                                    let ann = self.annotation_type(te, *span)?;
                                    self.check_expr(value, &ann, &block_env)?;
                                    ann
                                } else {
                                    self.infer(value, &block_env)?
                                };
                                if let PatternKind::Var(name) = &pattern.kind {
                                    let scheme = self.generalize(&block_env, &final_ty);
                                    block_env.insert(name.clone(), scheme);
                                } else {
                                    let mut bindings = Vec::new();
                                    self.check_pattern(pattern, &final_ty, &mut bindings)?;
                                    for (name, bty) in bindings {
                                        let scheme = self.generalize(&block_env, &bty);
                                        block_env.insert(name, scheme);
                                    }
                                }
                            }
                        }
                        Stmt::Expr(e) => {
                            self.infer(e, &block_env)?;
                        }
                    }
                }
                if let Some(tail) = tail {
                    self.infer(tail, &block_env)
                } else {
                    Ok(Type::Unit)
                }
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let cond_ty = self.infer(cond, env)?;
                self.unify(&cond_ty, &Type::Bool, cond.span)?;
                let then_ty = self.infer(then_branch, env)?;
                let else_ty = self.infer(else_branch, env)?;
                self.unify(&then_ty, &else_ty, expr.span)?;
                Ok(then_ty)
            }
            ExprKind::Match { scrutinee, arms } => {
                let scrut_ty = self.infer(scrutinee, env)?;
                let result_ty = self.fresh();
                let mut seen_patterns: Vec<CovPat> = Vec::new();
                for arm in arms {
                    let cov = self.to_cov_pat(&arm.pattern)?;
                    if seen_patterns.iter().any(|p| matches!(p, CovPat::Wild)) {
                        return Err(Error::at(
                            "unreachable match arm after wildcard pattern",
                            arm.span,
                        ));
                    }
                    if seen_patterns.contains(&cov) {
                        return Err(Error::at(
                            "redundant match arm: pattern is already covered",
                            arm.span,
                        ));
                    }
                    seen_patterns.push(cov);
                    let mut bindings = Vec::new();
                    self.check_pattern(&arm.pattern, &scrut_ty, &mut bindings)?;
                    let mut arm_env = env.clone();
                    for (name, ty) in bindings {
                        arm_env.insert(name, Scheme::mono(ty));
                    }
                    let body_ty = self.infer(&arm.body, &arm_env)?;
                    self.unify(&result_ty, &body_ty, arm.span)?;
                }
                self.check_match_exhaustive(&scrut_ty, arms, expr.span)?;
                Ok(result_ty)
            }
            ExprKind::BinOp { op, left, right } => {
                let lt = self.infer(left, env)?;
                let rt = self.infer(right, env)?;
                match op {
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => {
                        let is_float = matches!(self.resolve(&lt), Type::Float)
                            || matches!(self.resolve(&rt), Type::Float);
                        if is_float {
                            self.unify(&lt, &Type::Float, left.span)?;
                            self.unify(&rt, &Type::Float, right.span)?;
                            Ok(Type::Float)
                        } else {
                            self.unify(&lt, &Type::Int, left.span)?;
                            self.unify(&rt, &Type::Int, right.span)?;
                            Ok(Type::Int)
                        }
                    }
                    BinOp::Mod => {
                        self.unify(&lt, &Type::Int, left.span)?;
                        self.unify(&rt, &Type::Int, right.span)?;
                        Ok(Type::Int)
                    }
                    BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        let is_float = matches!(self.resolve(&lt), Type::Float)
                            || matches!(self.resolve(&rt), Type::Float);
                        if is_float {
                            self.unify(&lt, &Type::Float, left.span)?;
                            self.unify(&rt, &Type::Float, right.span)?;
                        } else {
                            self.unify(&lt, &Type::Int, left.span)?;
                            self.unify(&rt, &Type::Int, right.span)?;
                        }
                        Ok(Type::Bool)
                    }
                    BinOp::And | BinOp::Or => {
                        self.unify(&lt, &Type::Bool, left.span)?;
                        self.unify(&rt, &Type::Bool, right.span)?;
                        Ok(Type::Bool)
                    }
                    BinOp::StrConcat => {
                        self.unify(&lt, &Type::String, left.span)?;
                        self.unify(&rt, &Type::String, right.span)?;
                        Ok(Type::String)
                    }
                    BinOp::Eq | BinOp::Ne => {
                        self.unify(&lt, &rt, expr.span)?;
                        Ok(Type::Bool)
                    }
                }
            }
            ExprKind::Not(inner) => {
                let ty = self.infer(inner, env)?;
                self.unify(&ty, &Type::Bool, inner.span)?;
                Ok(Type::Bool)
            }
            ExprKind::Neg(inner) => {
                let ty = self.infer(inner, env)?;
                if matches!(self.resolve(&ty), Type::Float) {
                    Ok(Type::Float)
                } else {
                    self.unify(&ty, &Type::Int, inner.span)?;
                    Ok(Type::Int)
                }
            }
            ExprKind::Tuple(elems) => {
                let mut tys = Vec::new();
                for e in elems {
                    tys.push(self.infer(e, env)?);
                }
                Ok(Type::Tuple(tys))
            }
            ExprKind::Record { name, fields } => {
                let info = self
                    .structs
                    .get(name)
                    .cloned()
                    .ok_or_else(|| Error::at(format!("unknown struct `{}`", name), expr.span))?;
                let mut mapping = HashMap::new();
                let mut args = Vec::new();
                for (i, p) in info.params.iter().enumerate() {
                    let fresh = self.fresh();
                    mapping.insert(SCHEME_VAR_BASE + i, fresh.clone());
                    args.push(fresh);
                    let _ = p;
                }
                let mut seen = HashSet::new();
                let mut provided = HashMap::new();
                for (fname, fexpr) in fields {
                    if !seen.insert(fname.clone()) {
                        return Err(Error::at(
                            format!("duplicate field `{}` in record literal", fname),
                            fexpr.span,
                        ));
                    }
                    provided.insert(fname.clone(), fexpr);
                }
                for (fname, fty) in &info.fields {
                    let fexpr = provided.get(fname).ok_or_else(|| {
                        Error::at(
                            format!("missing field `{}` in `{}` record literal", fname, name),
                            expr.span,
                        )
                    })?;
                    let expected = substitute(fty, &mapping);
                    self.check_expr(fexpr, &expected, env)?;
                }
                for fname in provided.keys() {
                    if !info.fields.iter().any(|(n, _)| n == fname) {
                        return Err(Error::at(
                            format!("unknown field `{}` for struct `{}`", fname, name),
                            expr.span,
                        ));
                    }
                }
                Ok(Type::Con(name.clone(), args))
            }
            ExprKind::Field { expr: inner, field } => {
                let inner_ty_raw = self.infer(inner, env)?;
                let inner_ty = self.resolve(&inner_ty_raw);
                match field {
                    FieldAccess::Name(fname) => match &inner_ty {
                        Type::Con(sname, args) => {
                            if let Some(info) = self.structs.get(sname).cloned() {
                                let mut mapping = HashMap::new();
                                for (i, a) in args.iter().enumerate() {
                                    mapping.insert(SCHEME_VAR_BASE + i, a.clone());
                                }
                                if let Some((_, fty)) =
                                    info.fields.iter().find(|(n, _)| n == fname)
                                {
                                    Ok(substitute(fty, &mapping))
                                } else {
                                    Err(Error::at(
                                        format!("struct `{}` has no field `{}`", sname, fname),
                                        expr.span,
                                    ))
                                }
                            } else {
                                Err(Error::at(
                                    format!("type `{}` has no field `{}`", inner_ty.pretty(), fname),
                                    expr.span,
                                ))
                            }
                        }
                        Type::Var(_) => Err(Error::at(
                            format!(
                                "cannot infer the type of this expression to access field `{}`",
                                fname
                            ),
                            expr.span,
                        )),
                        _ => Err(Error::at(
                            format!("type `{}` has no field `{}`", inner_ty.pretty(), fname),
                            expr.span,
                        )),
                    },
                    FieldAccess::Index(i) => match &inner_ty {
                        Type::Tuple(elems) => elems.get(*i).cloned().ok_or_else(|| {
                            Error::at(
                                format!(
                                    "tuple of length {} has no element `.{}`",
                                    elems.len(),
                                    i
                                ),
                                expr.span,
                            )
                        }),
                        Type::Var(_) => Err(Error::at(
                            format!("cannot infer the type of this expression for `.{}`", i),
                            expr.span,
                        )),
                        _ => Err(Error::at(
                            format!("type `{}` is not a tuple", inner_ty.pretty()),
                            expr.span,
                        )),
                    },
                }
            }
            ExprKind::Annotation { expr: inner, ty } => {
                let ann_ty = self.annotation_type(ty, expr.span)?;
                self.check_expr(inner, &ann_ty, env)?;
                Ok(ann_ty)
            }
        }
    }

    fn check_pattern(
        &mut self,
        pat: &Pattern,
        expected: &Type,
        bindings: &mut Vec<(String, Type)>,
    ) -> Result<()> {
        match &pat.kind {
            PatternKind::Wildcard => Ok(()),
            PatternKind::Var(name) => {
                if bindings.iter().any(|(n, _)| n == name) {
                    return Err(Error::at(
                        format!("variable `{}` is bound more than once in pattern", name),
                        pat.span,
                    ));
                }
                bindings.push((name.clone(), expected.clone()));
                Ok(())
            }
            PatternKind::Int(_) => self.unify(expected, &Type::Int, pat.span),
            PatternKind::Float(_) => self.unify(expected, &Type::Float, pat.span),
            PatternKind::Bool(_) => self.unify(expected, &Type::Bool, pat.span),
            PatternKind::String(_) => self.unify(expected, &Type::String, pat.span),
            PatternKind::Unit => self.unify(expected, &Type::Unit, pat.span),
            PatternKind::Tuple(ps) => {
                let elem_tys: Vec<Type> = ps.iter().map(|_| self.fresh()).collect();
                let tuple_ty = Type::Tuple(elem_tys.clone());
                self.unify(expected, &tuple_ty, pat.span)?;
                for (p, t) in ps.iter().zip(elem_tys.iter()) {
                    self.check_pattern(p, t, bindings)?;
                }
                Ok(())
            }
            PatternKind::Ctor { name, args } => {
                let full = self.resolve_ctor_name(name, pat.span)?;
                let info = self.ctors.get(&full).cloned().ok_or_else(|| {
                    Error::at(format!("unknown constructor `{}`", name), pat.span)
                })?;
                if args.len() != info.arity {
                    return Err(Error::at(
                        format!(
                            "constructor `{}` expects {} argument{}, found {}",
                            full,
                            info.arity,
                            if info.arity == 1 { "" } else { "s" },
                            args.len()
                        ),
                        pat.span,
                    ));
                }
                let ctor_ty = self.instantiate(&info.scheme);
                let (arg_tys, result_ty) = self.decompose_fun(&ctor_ty, info.arity, pat.span)?;
                self.unify(expected, &result_ty, pat.span)?;
                for (p, t) in args.iter().zip(arg_tys.iter()) {
                    self.check_pattern(p, t, bindings)?;
                }
                Ok(())
            }
            PatternKind::Annotated { pattern, ty } => {
                let ann = self.annotation_type(ty, pat.span)?;
                self.unify(expected, &ann, pat.span)?;
                self.check_pattern(pattern, &ann, bindings)
            }
        }
    }
}

impl Default for TypeChecker {
    fn default() -> Self {
        Self::new()
    }
}

fn substitute(ty: &Type, mapping: &HashMap<usize, Type>) -> Type {
    match ty {
        Type::Var(id) => mapping.get(id).cloned().unwrap_or_else(|| ty.clone()),
        Type::Rigid(name) => Type::Rigid(name.clone()),
        Type::Fun(a, b) => Type::fun(substitute(a, mapping), substitute(b, mapping)),
        Type::Tuple(elems) => Type::Tuple(elems.iter().map(|t| substitute(t, mapping)).collect()),
        Type::Con(name, args) => Type::Con(
            name.clone(),
            args.iter().map(|t| substitute(t, mapping)).collect(),
        ),
        other => other.clone(),
    }
}

fn collect_free(ty: &Type, out: &mut HashSet<usize>) {
    match ty {
        Type::Var(id) => {
            out.insert(*id);
        }
        Type::Rigid(_) => {}
        Type::Fun(a, b) => {
            collect_free(a, out);
            collect_free(b, out);
        }
        Type::Tuple(elems) => {
            for t in elems {
                collect_free(t, out);
            }
        }
        Type::Con(_, args) => {
            for t in args {
                collect_free(t, out);
            }
        }
        _ => {}
    }
}
