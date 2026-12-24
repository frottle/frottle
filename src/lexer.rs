use crate::error::{Error, Result};
use crate::span::Span;

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Int(i64),
    Float(f64),
    Str(String),
    Ident(String),
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Colon,
    ColonColon,
    Semi,
    Dot,
    Hash,
    Arrow,
    FatArrow,
    Pipe,
    Equals,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Bang,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    AndAnd,
    OrOr,
    PlusPlus,
    Eof,
}

impl TokenKind {
    pub fn describe(&self) -> String {
        match self {
            TokenKind::Int(n) => format!("integer {}", n),
            TokenKind::Float(n) => format!("float {}", n),
            TokenKind::Str(s) => format!("string {:?}", s),
            TokenKind::Ident(s) => format!("`{}`", s),
            TokenKind::LParen => "`(`".to_string(),
            TokenKind::RParen => "`)`".to_string(),
            TokenKind::LBracket => "`[`".to_string(),
            TokenKind::RBracket => "`]`".to_string(),
            TokenKind::LBrace => "`{`".to_string(),
            TokenKind::RBrace => "`}`".to_string(),
            TokenKind::Comma => "`,`".to_string(),
            TokenKind::Colon => "`:`".to_string(),
            TokenKind::ColonColon => "`::`".to_string(),
            TokenKind::Semi => "`;`".to_string(),
            TokenKind::Dot => "`.`".to_string(),
            TokenKind::Hash => "`#`".to_string(),
            TokenKind::Arrow => "`->`".to_string(),
            TokenKind::FatArrow => "`=>`".to_string(),
            TokenKind::Pipe => "`|`".to_string(),
            TokenKind::Equals => "`=`".to_string(),
            TokenKind::Plus => "`+`".to_string(),
            TokenKind::Minus => "`-`".to_string(),
            TokenKind::Star => "`*`".to_string(),
            TokenKind::Slash => "`/`".to_string(),
            TokenKind::Percent => "`%`".to_string(),
            TokenKind::Bang => "`!`".to_string(),
            TokenKind::EqEq => "`==`".to_string(),
            TokenKind::NotEq => "`!=`".to_string(),
            TokenKind::Lt => "`<`".to_string(),
            TokenKind::Le => "`<=`".to_string(),
            TokenKind::Gt => "`>`".to_string(),
            TokenKind::Ge => "`>=`".to_string(),
            TokenKind::AndAnd => "`&&`".to_string(),
            TokenKind::OrOr => "`||`".to_string(),
            TokenKind::PlusPlus => "`++`".to_string(),
            TokenKind::Eof => "end of input".to_string(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

fn is_forbidden_source_char(c: char) -> bool {
    if c == '\n' || c == '\r' || c == '\t' {
        return false;
    }
    if c.is_control() {
        return true;
    }
    let cp = c as u32;
    matches!(
        cp,
        0x00AD
            | 0x061C
            | 0x180E
            | 0x200B..=0x200F
            | 0x202A..=0x202E
            | 0x2060..=0x206F
            | 0xFEFF
            | 0xFFF9..=0xFFFB
            | 0xE0000..=0xE007F
    )
}

pub fn lex(source: &str) -> Result<Vec<Token>> {
    let mut scan_line = 1usize;
    let mut scan_col = 1usize;
    for ch in source.chars() {
        if is_forbidden_source_char(ch) {
            return Err(Error::at(
                format!(
                    "disallowed invisible or control character U+{:04X} in source",
                    ch as u32
                ),
                Span::new(scan_line, scan_col),
            ));
        }
        if ch == '\n' {
            scan_line += 1;
            scan_col = 1;
        } else {
            scan_col += 1;
        }
    }

    let chars: Vec<char> = source.chars().collect();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut col = 1usize;
    let mut tokens = Vec::new();

    let peek = |i: usize, chars: &[char]| -> Option<char> { chars.get(i).copied() };
    let advance = |i: &mut usize, line: &mut usize, col: &mut usize, chars: &[char]| {
        if let Some(c) = chars.get(*i).copied() {
            *i += 1;
            if c == '\n' {
                *line += 1;
                *col = 1;
            } else {
                *col += 1;
            }
        }
    };

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            advance(&mut i, &mut line, &mut col, &chars);
            continue;
        }
        // Line comment.
        if c == '/' && peek(i + 1, &chars) == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                advance(&mut i, &mut line, &mut col, &chars);
            }
            continue;
        }
        // Nested block comment.
        if c == '/' && peek(i + 1, &chars) == Some('*') {
            let start_span = Span::new(line, col);
            let mut depth = 0usize;
            while i < chars.len() {
                if chars[i] == '/' && peek(i + 1, &chars) == Some('*') {
                    depth += 1;
                    advance(&mut i, &mut line, &mut col, &chars);
                    advance(&mut i, &mut line, &mut col, &chars);
                } else if chars[i] == '*' && peek(i + 1, &chars) == Some('/') {
                    depth -= 1;
                    advance(&mut i, &mut line, &mut col, &chars);
                    advance(&mut i, &mut line, &mut col, &chars);
                    if depth == 0 {
                        break;
                    }
                } else {
                    advance(&mut i, &mut line, &mut col, &chars);
                }
            }
            if depth != 0 {
                return Err(Error::at("unterminated block comment", start_span));
            }
            continue;
        }

        let span = Span::new(line, col);
        if c.is_ascii_digit() {
            let start_i = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                advance(&mut i, &mut line, &mut col, &chars);
            }
            let mut is_float = false;
            if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
                is_float = true;
                advance(&mut i, &mut line, &mut col, &chars);
                while i < chars.len() && chars[i].is_ascii_digit() {
                    advance(&mut i, &mut line, &mut col, &chars);
                }
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let mut j = i + 1;
                if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                    j += 1;
                }
                if j < chars.len() && chars[j].is_ascii_digit() {
                    is_float = true;
                    advance(&mut i, &mut line, &mut col, &chars);
                    if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
                        advance(&mut i, &mut line, &mut col, &chars);
                    }
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        advance(&mut i, &mut line, &mut col, &chars);
                    }
                }
            }
            if i < chars.len() && (chars[i].is_alphabetic() || chars[i] == '_') {
                return Err(Error::at(
                    format!("invalid character `{}` after numeric literal", chars[i]),
                    span,
                ));
            }
            let text: String = chars[start_i..i].iter().collect();
            if is_float {
                let value: f64 = text
                    .parse()
                    .map_err(|_| Error::at("invalid float literal", span))?;
                tokens.push(Token {
                    kind: TokenKind::Float(value),
                    span,
                });
            } else {
                let value: i64 = text
                    .parse()
                    .map_err(|_| Error::at("integer literal is out of range", span))?;
                tokens.push(Token {
                    kind: TokenKind::Int(value),
                    span,
                });
            }
            continue;
        }

        if c.is_alphabetic() || c == '_' {
            let mut name = String::new();
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                name.push(chars[i]);
                advance(&mut i, &mut line, &mut col, &chars);
            }
            tokens.push(Token {
                kind: TokenKind::Ident(name),
                span,
            });
            continue;
        }

        if c == '"' {
            advance(&mut i, &mut line, &mut col, &chars);
            let mut s = String::new();
            let mut closed = false;
            while i < chars.len() {
                let ch = chars[i];
                if ch == '"' {
                    advance(&mut i, &mut line, &mut col, &chars);
                    closed = true;
                    break;
                }
                if ch == '\\' {
                    advance(&mut i, &mut line, &mut col, &chars);
                    if i >= chars.len() {
                        break;
                    }
                    let esc = chars[i];
                    let decoded = match esc {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        '\\' => '\\',
                        '"' => '"',
                        '0' => '\0',
                        other => {
                            return Err(Error::at(
                                format!("unknown escape sequence `\\{}`", other),
                                Span::new(line, col),
                            ));
                        }
                    };
                    s.push(decoded);
                    advance(&mut i, &mut line, &mut col, &chars);
                } else {
                    s.push(ch);
                    advance(&mut i, &mut line, &mut col, &chars);
                }
            }
            if !closed {
                return Err(Error::at("unterminated string literal", span));
            }
            tokens.push(Token {
                kind: TokenKind::Str(s),
                span,
            });
            continue;
        }

        let next = peek(i + 1, &chars);
        let two = match (c, next) {
            ('-', Some('>')) => Some(TokenKind::Arrow),
            ('=', Some('>')) => Some(TokenKind::FatArrow),
            (':', Some(':')) => Some(TokenKind::ColonColon),
            ('=', Some('=')) => Some(TokenKind::EqEq),
            ('!', Some('=')) => Some(TokenKind::NotEq),
            ('<', Some('=')) => Some(TokenKind::Le),
            ('>', Some('=')) => Some(TokenKind::Ge),
            ('&', Some('&')) => Some(TokenKind::AndAnd),
            ('|', Some('|')) => Some(TokenKind::OrOr),
            ('+', Some('+')) => Some(TokenKind::PlusPlus),
            _ => None,
        };
        if let Some(kind) = two {
            advance(&mut i, &mut line, &mut col, &chars);
            advance(&mut i, &mut line, &mut col, &chars);
            tokens.push(Token { kind, span });
            continue;
        }

        let kind = match c {
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            '{' => TokenKind::LBrace,
            '}' => TokenKind::RBrace,
            ',' => TokenKind::Comma,
            ':' => TokenKind::Colon,
            ';' => TokenKind::Semi,
            '.' => TokenKind::Dot,
            '#' => TokenKind::Hash,
            '|' => TokenKind::Pipe,
            '=' => TokenKind::Equals,
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '%' => TokenKind::Percent,
            '!' => TokenKind::Bang,
            '<' => TokenKind::Lt,
            '>' => TokenKind::Gt,
            other => {
                return Err(Error::at(
                    format!("unexpected character `{}`", other),
                    span,
                ));
            }
        };
        advance(&mut i, &mut line, &mut col, &chars);
        tokens.push(Token { kind, span });
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span::new(line, col),
    });
    Ok(tokens)
}
