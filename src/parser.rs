use crate::ast::*;
use crate::error::{Error, Result};
use crate::lexer::{lex, Token, TokenKind};
use crate::span::Span;

fn is_keyword(s: &str) -> bool {
    matches!(
        s,
        "fn" | "pub"
            | "enum"
            | "struct"
            | "const"
            | "let"
            | "rec"
            | "if"
            | "else"
            | "match"
            | "true"
            | "false"
            | "requires"
            | "ensures"
            | "type"
    )
}

fn is_upper_name(s: &str) -> bool {
    s.chars().next().map(|c| c.is_uppercase()).unwrap_or(false)
}

fn is_lower_name(s: &str) -> bool {
    s.chars()
        .next()
        .map(|c| c.is_lowercase() || c == '_')
        .unwrap_or(false)
}

fn token_text(kind: &TokenKind) -> String {
    match kind {
        TokenKind::Int(n) => n.to_string(),
        TokenKind::Float(n) => n.to_string(),
        TokenKind::Str(s) => format!("{:?}", s),
        TokenKind::Ident(s) => s.clone(),
        TokenKind::LParen => "(".to_string(),
        TokenKind::RParen => ")".to_string(),
        TokenKind::LBracket => "[".to_string(),
        TokenKind::RBracket => "]".to_string(),
        TokenKind::LBrace => "{".to_string(),
        TokenKind::RBrace => "}".to_string(),
        TokenKind::Comma => ",".to_string(),
        TokenKind::Colon => ":".to_string(),
        TokenKind::ColonColon => "::".to_string(),
        TokenKind::Semi => ";".to_string(),
        TokenKind::Dot => ".".to_string(),
        TokenKind::Hash => "#".to_string(),
        TokenKind::Arrow => "->".to_string(),
        TokenKind::FatArrow => "=>".to_string(),
        TokenKind::Pipe => "|".to_string(),
        TokenKind::Equals => "=".to_string(),
        TokenKind::Plus => "+".to_string(),
        TokenKind::Minus => "-".to_string(),
        TokenKind::Star => "*".to_string(),
        TokenKind::Slash => "/".to_string(),
        TokenKind::Percent => "%".to_string(),
        TokenKind::Bang => "!".to_string(),
        TokenKind::EqEq => "==".to_string(),
        TokenKind::NotEq => "!=".to_string(),
        TokenKind::Lt => "<".to_string(),
        TokenKind::Le => "<=".to_string(),
        TokenKind::Gt => ">".to_string(),
        TokenKind::Ge => ">=".to_string(),
        TokenKind::AndAnd => "&&".to_string(),
        TokenKind::OrOr => "||".to_string(),
        TokenKind::PlusPlus => "++".to_string(),
        TokenKind::Eof => "".to_string(),
    }
}

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn peek_n(&self, n: usize) -> &Token {
        let idx = (self.pos + n).min(self.tokens.len() - 1);
        &self.tokens[idx]
    }

    fn bump(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        tok
    }

    fn at_eof(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }

    fn check_ident(&self, name: &str) -> bool {
        matches!(&self.peek().kind, TokenKind::Ident(s) if s == name)
    }

    fn eat_ident(&mut self, name: &str) -> bool {
        if self.check_ident(name) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn expect_ident(&mut self, name: &str) -> Result<Span> {
        if self.check_ident(name) {
            Ok(self.bump().span)
        } else {
            let tok = self.peek();
            Err(Error::at(
                format!("expected `{}`, found {}", name, tok.kind.describe()),
                tok.span,
            ))
        }
    }

    fn expect_kind(&mut self, kind: TokenKind, what: &str) -> Result<Span> {
        if self.peek().kind == kind {
            Ok(self.bump().span)
        } else {
            let tok = self.peek();
            Err(Error::at(
                format!("expected {}, found {}", what, tok.kind.describe()),
                tok.span,
            ))
        }
    }

    fn expect_name(&mut self, what: &str) -> Result<(String, Span)> {
        let tok = self.peek().clone();
        match &tok.kind {
            TokenKind::Ident(name) if !is_keyword(name) => {
                let name = name.clone();
                self.bump();
                Ok((name, tok.span))
            }
            _ => Err(Error::at(
                format!("expected {}, found {}", what, tok.kind.describe()),
                tok.span,
            )),
        }
    }

    fn expect_upper_name(&mut self, what: &str) -> Result<(String, Span)> {
        let tok = self.peek().clone();
        match &tok.kind {
            TokenKind::Ident(name) if is_upper_name(name) && !is_keyword(name) => {
                let name = name.clone();
                self.bump();
                Ok((name, tok.span))
            }
            _ => Err(Error::at(
                format!("expected {}, found {}", what, tok.kind.describe()),
                tok.span,
            )),
        }
    }

    fn expect_lower_name(&mut self, what: &str) -> Result<(String, Span)> {
        let tok = self.peek().clone();
        match &tok.kind {
            TokenKind::Ident(name) if is_lower_name(name) && !is_keyword(name) => {
                let name = name.clone();
                self.bump();
                Ok((name, tok.span))
            }
            _ => Err(Error::at(
                format!("expected {}, found {}", what, tok.kind.describe()),
                tok.span,
            )),
        }
    }

    pub fn parse_program(&mut self) -> Result<Program> {
        let mut decls = Vec::new();
        while !self.at_eof() {
            decls.push(self.parse_decl()?);
        }
        Ok(Program { decls })
    }

    fn parse_attributes(&mut self) -> Result<Vec<Attribute>> {
        let mut attrs = Vec::new();
        while matches!(self.peek().kind, TokenKind::Hash) {
            let span = self.bump().span;
            self.expect_kind(TokenKind::LBracket, "`[`")?;
            let mut depth = 1usize;
            let mut text = String::new();
            while depth > 0 {
                if self.at_eof() {
                    return Err(Error::at("unterminated attribute", span));
                }
                let tok = self.bump();
                match tok.kind {
                    TokenKind::LBracket => {
                        depth += 1;
                        text.push('[');
                    }
                    TokenKind::RBracket => {
                        depth -= 1;
                        if depth > 0 {
                            text.push(']');
                        }
                    }
                    other => text.push_str(&token_text(&other)),
                }
            }
            attrs.push(Attribute { text, span });
        }
        Ok(attrs)
    }

    fn parse_decl(&mut self) -> Result<Decl> {
        let attrs = self.parse_attributes()?;
        self.eat_ident("pub");
        if self.check_ident("fn") {
            Ok(Decl::Fn(self.parse_fn(attrs)?))
        } else if self.check_ident("enum") {
            Ok(Decl::Enum(self.parse_enum(attrs)?))
        } else if self.check_ident("struct") {
            Ok(Decl::Struct(self.parse_struct(attrs)?))
        } else if self.check_ident("const") {
            Ok(Decl::Const(self.parse_const(attrs)?))
        } else {
            let tok = self.peek();
            Err(Error::at(
                format!(
                    "expected a declaration (`fn`, `enum`, `struct` or `const`), found {}",
                    tok.kind.describe()
                ),
                tok.span,
            ))
        }
    }

    fn parse_generics(&mut self) -> Result<Vec<String>> {
        let mut generics = Vec::new();
        if !matches!(self.peek().kind, TokenKind::Lt) {
            return Ok(generics);
        }
        self.bump();
        if matches!(self.peek().kind, TokenKind::Gt) {
            self.bump();
            return Ok(generics);
        }
        loop {
            let (name, span) = self.expect_name("type parameter")?;
            if generics.contains(&name) {
                return Err(Error::at(
                    format!("duplicate type parameter `{}`", name),
                    span,
                ));
            }
            generics.push(name);
            if matches!(self.peek().kind, TokenKind::Comma) {
                self.bump();
                if matches!(self.peek().kind, TokenKind::Gt) {
                    self.bump();
                    break;
                }
                continue;
            }
            self.expect_kind(TokenKind::Gt, "`>`")?;
            break;
        }
        Ok(generics)
    }

    fn parse_enum(&mut self, attrs: Vec<Attribute>) -> Result<EnumDecl> {
        let start = self.expect_ident("enum")?;
        let (name, _) = self.expect_upper_name("enum name")?;
        let params = self.parse_generics()?;
        self.expect_kind(TokenKind::LBrace, "`{`")?;
        let mut variants = Vec::new();
        loop {
            if matches!(self.peek().kind, TokenKind::RBrace) {
                self.bump();
                break;
            }
            if self.at_eof() {
                return Err(Error::at("unterminated enum declaration", start));
            }
            let (vname, vspan) = self.expect_upper_name("variant name")?;
            let mut fields = Vec::new();
            if matches!(self.peek().kind, TokenKind::LParen) {
                self.bump();
                if !matches!(self.peek().kind, TokenKind::RParen) {
                    loop {
                        fields.push(self.parse_type()?);
                        if matches!(self.peek().kind, TokenKind::Comma) {
                            self.bump();
                            if matches!(self.peek().kind, TokenKind::RParen) {
                                break;
                            }
                            continue;
                        }
                        break;
                    }
                }
                self.expect_kind(TokenKind::RParen, "`)`")?;
            }
            variants.push(VariantDecl {
                name: vname,
                fields,
                span: vspan,
            });
            if matches!(self.peek().kind, TokenKind::Comma) {
                self.bump();
                continue;
            }
            if matches!(self.peek().kind, TokenKind::RBrace) {
                self.bump();
                break;
            }
            let tok = self.peek();
            return Err(Error::at(
                format!("expected `,` or `}}`, found {}", tok.kind.describe()),
                tok.span,
            ));
        }
        if variants.is_empty() {
            return Err(Error::at("enum needs at least one variant", start));
        }
        Ok(EnumDecl {
            name,
            params,
            variants,
            attrs,
            span: start,
        })
    }

    fn parse_struct(&mut self, attrs: Vec<Attribute>) -> Result<StructDecl> {
        let start = self.expect_ident("struct")?;
        let (name, _) = self.expect_upper_name("struct name")?;
        let params = self.parse_generics()?;
        self.expect_kind(TokenKind::LBrace, "`{`")?;
        let mut fields = Vec::new();
        loop {
            if matches!(self.peek().kind, TokenKind::RBrace) {
                self.bump();
                break;
            }
            if self.at_eof() {
                return Err(Error::at("unterminated struct declaration", start));
            }
            let (fname, fspan) = self.expect_lower_name("field name")?;
            self.expect_kind(TokenKind::Colon, "`:`")?;
            let ty = self.parse_type()?;
            fields.push(FieldDecl {
                name: fname,
                ty,
                span: fspan,
            });
            if matches!(self.peek().kind, TokenKind::Comma) {
                self.bump();
                continue;
            }
            if matches!(self.peek().kind, TokenKind::RBrace) {
                self.bump();
                break;
            }
            let tok = self.peek();
            return Err(Error::at(
                format!("expected `,` or `}}`, found {}", tok.kind.describe()),
                tok.span,
            ));
        }
        Ok(StructDecl {
            name,
            params,
            fields,
            attrs,
            span: start,
        })
    }

    fn parse_fn(&mut self, attrs: Vec<Attribute>) -> Result<FnDecl> {
        let start = self.expect_ident("fn")?;
        let (name, _) = self.expect_lower_name("function name")?;
        let generics = self.parse_generics()?;
        self.expect_kind(TokenKind::LParen, "`(`")?;
        let mut params = Vec::new();
        if !matches!(self.peek().kind, TokenKind::RParen) {
            loop {
                let pspan = self.peek().span;
                let pattern = self.parse_pattern()?;
                self.expect_kind(TokenKind::Colon, "`:`")?;
                let ty = self.parse_type()?;
                params.push(Param {
                    pattern,
                    ty,
                    span: pspan,
                });
                if matches!(self.peek().kind, TokenKind::Comma) {
                    self.bump();
                    if matches!(self.peek().kind, TokenKind::RParen) {
                        break;
                    }
                    continue;
                }
                break;
            }
        }
        self.expect_kind(TokenKind::RParen, "`)`")?;
        let ret = if matches!(self.peek().kind, TokenKind::Arrow) {
            self.bump();
            self.parse_type()?
        } else {
            TypeExpr::TyUnit
        };
        let mut requires = Vec::new();
        let mut ensures = Vec::new();
        loop {
            if self.check_ident("requires") {
                self.bump();
                self.expect_kind(TokenKind::LBrace, "`{`")?;
                let e = self.parse_expr()?;
                self.expect_kind(TokenKind::RBrace, "`}`")?;
                requires.push(e);
            } else if self.check_ident("ensures") {
                self.bump();
                self.expect_kind(TokenKind::LBrace, "`{`")?;
                let e = self.parse_expr()?;
                self.expect_kind(TokenKind::RBrace, "`}`")?;
                ensures.push(e);
            } else {
                break;
            }
        }
        let body = self.parse_block_expr()?;
        Ok(FnDecl {
            name,
            generics,
            params,
            ret,
            requires,
            ensures,
            body,
            attrs,
            span: start,
        })
    }

    fn parse_const(&mut self, attrs: Vec<Attribute>) -> Result<ConstDecl> {
        let start = self.expect_ident("const")?;
        let (name, _) = self.expect_name("constant name")?;
        self.expect_kind(TokenKind::Colon, "`:`")?;
        let ty = self.parse_type()?;
        self.expect_kind(TokenKind::Equals, "`=`")?;
        let value = self.parse_expr()?;
        self.expect_kind(TokenKind::Semi, "`;`")?;
        Ok(ConstDecl {
            name,
            ty,
            value,
            attrs,
            span: start,
        })
    }

    pub fn parse_type(&mut self) -> Result<TypeExpr> {
        let ty = self.parse_atom_type()?;
        if matches!(self.peek().kind, TokenKind::Arrow) {
            self.bump();
            let ret = self.parse_type()?;
            Ok(TypeExpr::TyFun(Box::new(ty), Box::new(ret)))
        } else {
            Ok(ty)
        }
    }

    fn parse_atom_type(&mut self) -> Result<TypeExpr> {
        let tok = self.peek().clone();
        if let TokenKind::Ident(name) = &tok.kind {
            if name == "fn" {
                self.bump();
                self.expect_kind(TokenKind::LParen, "`(`")?;
                let mut args = Vec::new();
                if !matches!(self.peek().kind, TokenKind::RParen) {
                    loop {
                        args.push(self.parse_type()?);
                        if matches!(self.peek().kind, TokenKind::Comma) {
                            self.bump();
                            if matches!(self.peek().kind, TokenKind::RParen) {
                                break;
                            }
                            continue;
                        }
                        break;
                    }
                }
                self.expect_kind(TokenKind::RParen, "`)`")?;
                let ret = if matches!(self.peek().kind, TokenKind::Arrow) {
                    self.bump();
                    self.parse_type()?
                } else {
                    TypeExpr::TyUnit
                };
                if args.is_empty() {
                    return Ok(TypeExpr::TyFun(
                        Box::new(TypeExpr::TyUnit),
                        Box::new(ret),
                    ));
                }
                let mut ty = ret;
                for arg in args.into_iter().rev() {
                    ty = TypeExpr::TyFun(Box::new(arg), Box::new(ty));
                }
                return Ok(ty);
            }
            if is_keyword(name) {
                return Err(Error::at(
                    format!("unexpected keyword `{}` in type", name),
                    tok.span,
                ));
            }
            let name = name.clone();
            self.bump();
            let mut args = Vec::new();
            if matches!(self.peek().kind, TokenKind::Lt) {
                self.bump();
                if !matches!(self.peek().kind, TokenKind::Gt) {
                    loop {
                        args.push(self.parse_type()?);
                        if matches!(self.peek().kind, TokenKind::Comma) {
                            self.bump();
                            if matches!(self.peek().kind, TokenKind::Gt) {
                                break;
                            }
                            continue;
                        }
                        break;
                    }
                }
                self.expect_kind(TokenKind::Gt, "`>`")?;
            }
            return Ok(TypeExpr::TyName(name, args));
        }
        match tok.kind {
            TokenKind::LParen => {
                self.bump();
                if matches!(self.peek().kind, TokenKind::RParen) {
                    self.bump();
                    return Ok(TypeExpr::TyUnit);
                }
                let first = self.parse_type()?;
                if matches!(self.peek().kind, TokenKind::Comma) {
                    let mut elems = vec![first];
                    while matches!(self.peek().kind, TokenKind::Comma) {
                        self.bump();
                        if matches!(self.peek().kind, TokenKind::RParen) {
                            break;
                        }
                        elems.push(self.parse_type()?);
                    }
                    self.expect_kind(TokenKind::RParen, "`)`")?;
                    return Ok(TypeExpr::TyTuple(elems));
                }
                self.expect_kind(TokenKind::RParen, "`)`")?;
                Ok(first)
            }
            _ => Err(Error::at(
                format!("expected a type, found {}", tok.kind.describe()),
                tok.span,
            )),
        }
    }

    pub fn parse_expr(&mut self) -> Result<Expr> {
        self.parse_binop(1)
    }

    fn parse_lambda(&mut self) -> Result<Expr> {
        let start = self.expect_kind(TokenKind::Pipe, "`|`")?;
        let mut params = Vec::new();
        while !matches!(self.peek().kind, TokenKind::Pipe) {
            if self.at_eof() {
                return Err(Error::at("expected closing `|` in lambda", start));
            }
            let pspan = self.peek().span;
            let mut pat = self.parse_pattern()?;
            if matches!(self.peek().kind, TokenKind::Colon) {
                self.bump();
                let ty = self.parse_type()?;
                pat = Pattern::new(
                    PatternKind::Annotated {
                        pattern: Box::new(pat),
                        ty,
                    },
                    pspan,
                );
            }
            params.push(pat);
            if matches!(self.peek().kind, TokenKind::Comma) {
                self.bump();
            }
        }
        if params.is_empty() {
            return Err(Error::at("lambda needs at least one parameter", start));
        }
        self.expect_kind(TokenKind::Pipe, "`|`")?;
        let mut body = self.parse_expr()?;
        for param in params.into_iter().rev() {
            let span = param.span;
            body = Expr::new(
                ExprKind::Lambda {
                    param,
                    body: Box::new(body),
                },
                span,
            );
        }
        Ok(body)
    }

    fn parse_if(&mut self) -> Result<Expr> {
        let start = self.expect_ident("if")?;
        let cond = self.parse_expr()?;
        let then_branch = self.parse_block_expr()?;
        self.expect_ident("else")?;
        let else_branch = if self.check_ident("if") {
            self.parse_if()?
        } else {
            self.parse_block_expr()?
        };
        Ok(Expr::new(
            ExprKind::If {
                cond: Box::new(cond),
                then_branch: Box::new(then_branch),
                else_branch: Box::new(else_branch),
            },
            start,
        ))
    }

    fn parse_match(&mut self) -> Result<Expr> {
        let start = self.expect_ident("match")?;
        let scrutinee = self.parse_expr()?;
        self.expect_kind(TokenKind::LBrace, "`{`")?;
        let mut arms = Vec::new();
        loop {
            if matches!(self.peek().kind, TokenKind::RBrace) {
                self.bump();
                break;
            }
            if self.at_eof() {
                return Err(Error::at("unterminated match expression", start));
            }
            let pattern = self.parse_pattern()?;
            let arm_span = pattern.span;
            self.expect_kind(TokenKind::FatArrow, "`=>`")?;
            let body = self.parse_expr()?;
            arms.push(MatchArm {
                pattern,
                body,
                span: arm_span,
            });
            if matches!(self.peek().kind, TokenKind::Comma) {
                self.bump();
                continue;
            }
            if matches!(self.peek().kind, TokenKind::RBrace) {
                self.bump();
                break;
            }
            let tok = self.peek();
            return Err(Error::at(
                format!("expected `,` or `}}` in match, found {}", tok.kind.describe()),
                tok.span,
            ));
        }
        if arms.is_empty() {
            return Err(Error::at("match expression needs at least one arm", start));
        }
        Ok(Expr::new(
            ExprKind::Match {
                scrutinee: Box::new(scrutinee),
                arms,
            },
            start,
        ))
    }

    fn parse_block_expr(&mut self) -> Result<Expr> {
        let start = self.expect_kind(TokenKind::LBrace, "`{`")?;
        let mut stmts = Vec::new();
        let mut tail = None;
        loop {
            if matches!(self.peek().kind, TokenKind::RBrace) {
                self.bump();
                break;
            }
            if self.at_eof() {
                return Err(Error::at("unterminated block", start));
            }
            if self.check_ident("let") {
                let lspan = self.bump().span;
                let rec = self.eat_ident("rec");
                let pattern = self.parse_pattern()?;
                let ty = if matches!(self.peek().kind, TokenKind::Colon) {
                    self.bump();
                    Some(self.parse_type()?)
                } else {
                    None
                };
                self.expect_kind(TokenKind::Equals, "`=`")?;
                let value = self.parse_expr()?;
                self.expect_kind(TokenKind::Semi, "`;`")?;
                stmts.push(Stmt::Let {
                    pattern,
                    value,
                    ty,
                    rec,
                    span: lspan,
                });
                continue;
            }
            let expr = self.parse_expr()?;
            if matches!(self.peek().kind, TokenKind::Semi) {
                self.bump();
                stmts.push(Stmt::Expr(expr));
                continue;
            }
            if matches!(self.peek().kind, TokenKind::RBrace) {
                self.bump();
                tail = Some(Box::new(expr));
                break;
            }
            let tok = self.peek();
            return Err(Error::at(
                format!("expected `;` or `}}`, found {}", tok.kind.describe()),
                tok.span,
            ));
        }
        Ok(Expr::new(
            ExprKind::Block { stmts, tail },
            start,
        ))
    }

    fn peek_binop(&self) -> Option<(BinOp, bool, u8)> {
        let (op, right, prec) = match self.peek().kind {
            TokenKind::OrOr => (BinOp::Or, false, 1),
            TokenKind::AndAnd => (BinOp::And, false, 2),
            TokenKind::EqEq => (BinOp::Eq, false, 3),
            TokenKind::NotEq => (BinOp::Ne, false, 3),
            TokenKind::Lt => (BinOp::Lt, false, 3),
            TokenKind::Le => (BinOp::Le, false, 3),
            TokenKind::Gt => (BinOp::Gt, false, 3),
            TokenKind::Ge => (BinOp::Ge, false, 3),
            TokenKind::PlusPlus => (BinOp::StrConcat, false, 4),
            TokenKind::Plus => (BinOp::Add, false, 5),
            TokenKind::Minus => (BinOp::Sub, false, 5),
            TokenKind::Star => (BinOp::Mul, false, 6),
            TokenKind::Slash => (BinOp::Div, false, 6),
            TokenKind::Percent => (BinOp::Mod, false, 6),
            _ => return None,
        };
        Some((op, right, prec))
    }

    fn parse_binop(&mut self, min_prec: u8) -> Result<Expr> {
        let mut left = self.parse_unary()?;
        while let Some((op, right_assoc, prec)) = self.peek_binop() {
            if prec < min_prec {
                break;
            }
            let op_span = self.bump().span;
            let next_min = if right_assoc { prec } else { prec + 1 };
            let right = self.parse_binop(next_min)?;
            left = Expr::new(
                ExprKind::BinOp {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                op_span,
            );
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr> {
        if matches!(self.peek().kind, TokenKind::Minus) {
            let span = self.bump().span;
            let expr = self.parse_unary()?;
            return Ok(Expr::new(ExprKind::Neg(Box::new(expr)), span));
        }
        if matches!(self.peek().kind, TokenKind::Bang) {
            let span = self.bump().span;
            let expr = self.parse_unary()?;
            return Ok(Expr::new(ExprKind::Not(Box::new(expr)), span));
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr> {
        let mut expr = self.parse_primary()?;
        loop {
            if matches!(self.peek().kind, TokenKind::LParen) {
                let call_span = self.peek().span;
                self.bump();
                let mut args = Vec::new();
                if !matches!(self.peek().kind, TokenKind::RParen) {
                    loop {
                        args.push(self.parse_expr()?);
                        if matches!(self.peek().kind, TokenKind::Comma) {
                            self.bump();
                            if matches!(self.peek().kind, TokenKind::RParen) {
                                break;
                            }
                            continue;
                        }
                        break;
                    }
                }
                self.expect_kind(TokenKind::RParen, "`)`")?;
                if args.is_empty() {
                    args.push(Expr::new(ExprKind::Unit, call_span));
                }
                expr = Expr::new(
                    ExprKind::Call(Box::new(expr), args),
                    call_span,
                );
            } else if matches!(self.peek().kind, TokenKind::Dot) {
                let dot_span = self.bump().span;
                let tok = self.peek().clone();
                match tok.kind {
                    TokenKind::Ident(field) => {
                        self.bump();
                        expr = Expr::new(
                            ExprKind::Field {
                                expr: Box::new(expr),
                                field: FieldAccess::Name(field),
                            },
                            dot_span,
                        );
                    }
                    TokenKind::Int(n) => {
                        self.bump();
                        expr = Expr::new(
                            ExprKind::Field {
                                expr: Box::new(expr),
                                field: FieldAccess::Index(n as usize),
                            },
                            dot_span,
                        );
                    }
                    _ => {
                        return Err(Error::at(
                            format!(
                                "expected field name or tuple index after `.`, found {}",
                                tok.kind.describe()
                            ),
                            tok.span,
                        ))
                    }
                }
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_path(&mut self) -> Result<(String, Span)> {
        let (mut path, span) = self.expect_name("identifier")?;
        while matches!(self.peek().kind, TokenKind::ColonColon) {
            self.bump();
            let (part, _) = self.expect_name("path segment")?;
            path.push_str("::");
            path.push_str(&part);
        }
        Ok((path, span))
    }

    fn looks_like_record_literal(&self) -> bool {
        // Current token is `{`.
        match &self.peek_n(1).kind {
            TokenKind::RBrace => true,
            TokenKind::Ident(name) if is_lower_name(name) && !is_keyword(name) => matches!(
                self.peek_n(2).kind,
                TokenKind::Colon | TokenKind::Comma | TokenKind::RBrace
            ),
            _ => false,
        }
    }

    fn parse_record_fields(&mut self, start: Span) -> Result<Vec<(String, Expr)>> {
        self.expect_kind(TokenKind::LBrace, "`{`")?;
        let mut fields = Vec::new();
        loop {
            if matches!(self.peek().kind, TokenKind::RBrace) {
                self.bump();
                break;
            }
            if self.at_eof() {
                return Err(Error::at("unterminated record literal", start));
            }
            let (name, nspan) = self.expect_lower_name("field name")?;
            let value = if matches!(self.peek().kind, TokenKind::Colon) {
                self.bump();
                self.parse_expr()?
            } else {
                Expr::new(ExprKind::Var(name.clone()), nspan)
            };
            fields.push((name, value));
            if matches!(self.peek().kind, TokenKind::Comma) {
                self.bump();
                continue;
            }
            if matches!(self.peek().kind, TokenKind::RBrace) {
                self.bump();
                break;
            }
            let tok = self.peek();
            return Err(Error::at(
                format!(
                    "expected `,` or `}}` in record literal, found {}",
                    tok.kind.describe()
                ),
                tok.span,
            ));
        }
        Ok(fields)
    }

    fn parse_primary(&mut self) -> Result<Expr> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::LBrace => self.parse_block_expr(),
            TokenKind::Pipe => self.parse_lambda(),
            TokenKind::OrOr => {
                let span = self.bump().span;
                let body = self.parse_expr()?;
                Ok(Expr::new(
                    ExprKind::Lambda {
                        param: Pattern::new(PatternKind::Unit, span),
                        body: Box::new(body),
                    },
                    span,
                ))
            }
            TokenKind::Int(n) => {
                self.bump();
                Ok(Expr::new(ExprKind::Int(n), tok.span))
            }
            TokenKind::Float(n) => {
                self.bump();
                Ok(Expr::new(ExprKind::Float(n), tok.span))
            }
            TokenKind::Str(s) => {
                self.bump();
                Ok(Expr::new(ExprKind::String(s), tok.span))
            }
            TokenKind::Ident(name) => {
                if name == "true" || name == "false" {
                    self.bump();
                    return Ok(Expr::new(ExprKind::Bool(name == "true"), tok.span));
                }
                if name == "if" {
                    return self.parse_if();
                }
                if name == "match" {
                    return self.parse_match();
                }
                if is_keyword(&name) {
                    return Err(Error::at(
                        format!("unexpected keyword `{}` where an expression was expected", name),
                        tok.span,
                    ));
                }
                let (path, span) = self.parse_path()?;
                if matches!(self.peek().kind, TokenKind::LBrace)
                    && path.chars().next().map(|c| c.is_uppercase()).unwrap_or(false)
                    && self.looks_like_record_literal()
                {
                    let fields = self.parse_record_fields(span)?;
                    return Ok(Expr::new(
                        ExprKind::Record { name: path, fields },
                        span,
                    ));
                }
                Ok(Expr::new(ExprKind::Var(path), span))
            }
            TokenKind::LParen => {
                self.bump();
                if matches!(self.peek().kind, TokenKind::RParen) {
                    self.bump();
                    return Ok(Expr::new(ExprKind::Unit, tok.span));
                }
                let first = self.parse_expr()?;
                if matches!(self.peek().kind, TokenKind::Colon) {
                    self.bump();
                    let ty = self.parse_type()?;
                    self.expect_kind(TokenKind::RParen, "`)`")?;
                    return Ok(Expr::new(
                        ExprKind::Annotation {
                            expr: Box::new(first),
                            ty,
                        },
                        tok.span,
                    ));
                }
                if matches!(self.peek().kind, TokenKind::Comma) {
                    let mut elems = vec![first];
                    while matches!(self.peek().kind, TokenKind::Comma) {
                        self.bump();
                        if matches!(self.peek().kind, TokenKind::RParen) {
                            break;
                        }
                        elems.push(self.parse_expr()?);
                    }
                    self.expect_kind(TokenKind::RParen, "`)`")?;
                    return Ok(Expr::new(ExprKind::Tuple(elems), tok.span));
                }
                self.expect_kind(TokenKind::RParen, "`)`")?;
                Ok(first)
            }
            TokenKind::LBracket => {
                self.bump();
                if matches!(self.peek().kind, TokenKind::RBracket) {
                    self.bump();
                    return Ok(Expr::new(
                        ExprKind::Var("List::Nil".to_string()),
                        tok.span,
                    ));
                }
                let mut elems = Vec::new();
                elems.push(self.parse_expr()?);
                while matches!(self.peek().kind, TokenKind::Comma) {
                    self.bump();
                    if matches!(self.peek().kind, TokenKind::RBracket) {
                        break;
                    }
                    elems.push(self.parse_expr()?);
                }
                self.expect_kind(TokenKind::RBracket, "`]`")?;
                let mut acc = Expr::new(
                    ExprKind::Var("List::Nil".to_string()),
                    tok.span,
                );
                for elem in elems.into_iter().rev() {
                    let cons = Expr::new(
                        ExprKind::Var("List::Cons".to_string()),
                        tok.span,
                    );
                    acc = Expr::new(
                        ExprKind::Call(Box::new(cons), vec![elem, acc]),
                        tok.span,
                    );
                }
                Ok(acc)
            }
            _ => Err(Error::at(
                format!("expected an expression, found {}", tok.kind.describe()),
                tok.span,
            )),
        }
    }

    pub fn parse_pattern(&mut self) -> Result<Pattern> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Minus => {
                self.bump();
                match self.peek().kind {
                    TokenKind::Int(n) => {
                        let span = self.bump().span;
                        let neg = n.checked_neg().ok_or_else(|| {
                            Error::at("integer literal is out of range", tok.span)
                        })?;
                        Ok(Pattern::new(PatternKind::Int(neg), span))
                    }
                    TokenKind::Float(n) => {
                        let span = self.bump().span;
                        Ok(Pattern::new(PatternKind::Float(-n), span))
                    }
                    _ => Err(Error::at(
                        "expected a numeric literal after `-` in pattern",
                        tok.span,
                    )),
                }
            }
            TokenKind::Int(n) => {
                self.bump();
                Ok(Pattern::new(PatternKind::Int(n), tok.span))
            }
            TokenKind::Float(n) => {
                self.bump();
                Ok(Pattern::new(PatternKind::Float(n), tok.span))
            }
            TokenKind::Str(s) => {
                self.bump();
                Ok(Pattern::new(PatternKind::String(s), tok.span))
            }
            TokenKind::Ident(name) => {
                if name == "true" || name == "false" {
                    self.bump();
                    return Ok(Pattern::new(PatternKind::Bool(name == "true"), tok.span));
                }
                if name == "_" {
                    self.bump();
                    return Ok(Pattern::new(PatternKind::Wildcard, tok.span));
                }
                if is_keyword(&name) {
                    return Err(Error::at(
                        format!("unexpected keyword `{}` in pattern", name),
                        tok.span,
                    ));
                }
                let (path, span) = self.parse_path()?;
                let is_ctor = path.contains("::") || is_upper_name(&path);
                if is_ctor {
                    let mut args = Vec::new();
                    if matches!(self.peek().kind, TokenKind::LParen) {
                        self.bump();
                        if !matches!(self.peek().kind, TokenKind::RParen) {
                            loop {
                                args.push(self.parse_pattern()?);
                                if matches!(self.peek().kind, TokenKind::Comma) {
                                    self.bump();
                                    if matches!(self.peek().kind, TokenKind::RParen) {
                                        break;
                                    }
                                    continue;
                                }
                                break;
                            }
                        }
                        self.expect_kind(TokenKind::RParen, "`)`")?;
                    }
                    Ok(Pattern::new(
                        PatternKind::Ctor { name: path, args },
                        span,
                    ))
                } else {
                    Ok(Pattern::new(PatternKind::Var(path), span))
                }
            }
            TokenKind::LParen => {
                self.bump();
                if matches!(self.peek().kind, TokenKind::RParen) {
                    self.bump();
                    return Ok(Pattern::new(PatternKind::Unit, tok.span));
                }
                let first = self.parse_pattern()?;
                if matches!(self.peek().kind, TokenKind::Comma) {
                    let mut elems = vec![first];
                    while matches!(self.peek().kind, TokenKind::Comma) {
                        self.bump();
                        if matches!(self.peek().kind, TokenKind::RParen) {
                            break;
                        }
                        elems.push(self.parse_pattern()?);
                    }
                    self.expect_kind(TokenKind::RParen, "`)`")?;
                    return Ok(Pattern::new(PatternKind::Tuple(elems), tok.span));
                }
                self.expect_kind(TokenKind::RParen, "`)`")?;
                Ok(first)
            }
            TokenKind::LBracket => {
                self.bump();
                if matches!(self.peek().kind, TokenKind::RBracket) {
                    self.bump();
                    return Ok(Pattern::new(
                        PatternKind::Ctor {
                            name: "List::Nil".to_string(),
                            args: Vec::new(),
                        },
                        tok.span,
                    ));
                }
                let mut elems = Vec::new();
                elems.push(self.parse_pattern()?);
                while matches!(self.peek().kind, TokenKind::Comma) {
                    self.bump();
                    if matches!(self.peek().kind, TokenKind::RBracket) {
                        break;
                    }
                    elems.push(self.parse_pattern()?);
                }
                self.expect_kind(TokenKind::RBracket, "`]`")?;
                let mut acc = Pattern::new(
                    PatternKind::Ctor {
                        name: "List::Nil".to_string(),
                        args: Vec::new(),
                    },
                    tok.span,
                );
                for elem in elems.into_iter().rev() {
                    acc = Pattern::new(
                        PatternKind::Ctor {
                            name: "List::Cons".to_string(),
                            args: vec![elem, acc],
                        },
                        tok.span,
                    );
                }
                Ok(acc)
            }
            _ => Err(Error::at(
                format!("expected a pattern, found {}", tok.kind.describe()),
                tok.span,
            )),
        }
    }
}

pub fn parse_program(source: &str) -> Result<Program> {
    let tokens = lex(source)?;
    let mut parser = Parser::new(tokens);
    parser.parse_program()
}

pub fn parse_expr_source(source: &str) -> Result<Expr> {
    let tokens = lex(source)?;
    let mut parser = Parser::new(tokens);
    let expr = parser.parse_expr()?;
    if !parser.at_eof() {
        let tok = parser.peek();
        return Err(Error::at(
            format!("unexpected trailing {}", tok.kind.describe()),
            tok.span,
        ));
    }
    Ok(expr)
}
