use crate::span::Span;

#[derive(Clone, Debug, PartialEq)]
pub enum TypeExpr {
    TyName(String, Vec<TypeExpr>),
    TyFun(Box<TypeExpr>, Box<TypeExpr>),
    TyTuple(Vec<TypeExpr>),
    TyUnit,
}

#[derive(Clone, Debug)]
pub struct Attribute {
    pub text: String,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Expr { kind, span }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldAccess {
    Name(String),
    Index(usize),
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Let {
        pattern: Pattern,
        value: Expr,
        ty: Option<TypeExpr>,
        rec: bool,
        span: Span,
    },
    Expr(Expr),
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    Int(i64),
    Float(f64),
    Bool(bool),
    String(String),
    Unit,
    Var(String),
    Lambda {
        param: Pattern,
        body: Box<Expr>,
    },
    Call(Box<Expr>, Vec<Expr>),
    Block {
        stmts: Vec<Stmt>,
        tail: Option<Box<Expr>>,
    },
    If {
        cond: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Box<Expr>,
    },
    Match {
        scrutinee: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    BinOp {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Tuple(Vec<Expr>),
    Record {
        name: String,
        fields: Vec<(String, Expr)>,
    },
    Field {
        expr: Box<Expr>,
        field: FieldAccess,
    },
    Annotation {
        expr: Box<Expr>,
        ty: TypeExpr,
    },
}

#[derive(Clone, Debug)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub body: Expr,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    StrConcat,
}

impl BinOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Mod => "%",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "&&",
            BinOp::Or => "||",
            BinOp::StrConcat => "++",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pattern {
    pub kind: PatternKind,
    pub span: Span,
}

impl Pattern {
    pub fn new(kind: PatternKind, span: Span) -> Self {
        Pattern { kind, span }
    }
}

#[derive(Clone, Debug)]
pub enum PatternKind {
    Wildcard,
    Var(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    String(String),
    Unit,
    Tuple(Vec<Pattern>),
    Ctor {
        name: String,
        args: Vec<Pattern>,
    },
    Annotated {
        pattern: Box<Pattern>,
        ty: TypeExpr,
    },
}

#[derive(Clone, Debug)]
pub enum Decl {
    Enum(EnumDecl),
    Struct(StructDecl),
    Fn(FnDecl),
    Const(ConstDecl),
}

#[derive(Clone, Debug)]
pub struct EnumDecl {
    pub name: String,
    pub params: Vec<String>,
    pub variants: Vec<VariantDecl>,
    pub attrs: Vec<Attribute>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct VariantDecl {
    pub name: String,
    pub fields: Vec<TypeExpr>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct StructDecl {
    pub name: String,
    pub params: Vec<String>,
    pub fields: Vec<FieldDecl>,
    pub attrs: Vec<Attribute>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct FieldDecl {
    pub name: String,
    pub ty: TypeExpr,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub pattern: Pattern,
    pub ty: TypeExpr,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct FnDecl {
    pub name: String,
    pub generics: Vec<String>,
    pub params: Vec<Param>,
    pub ret: TypeExpr,
    pub requires: Vec<Expr>,
    pub ensures: Vec<Expr>,
    pub body: Expr,
    pub attrs: Vec<Attribute>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct ConstDecl {
    pub name: String,
    pub ty: TypeExpr,
    pub value: Expr,
    pub attrs: Vec<Attribute>,
    pub span: Span,
}

#[derive(Clone, Debug, Default)]
pub struct Program {
    pub decls: Vec<Decl>,
}

impl Program {
    pub fn append(&mut self, other: Program) {
        self.decls.extend(other.decls);
    }
}
