use crate::ast::{
    BinOp, EnumVariant, Expr, GenericParam, Param, Program, Stmt, StructField, TraitMethod,
};
use crate::lexer::{Token, TokenKind};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "parse error at {}:{}: {}",
            self.line, self.col, self.message
        )
    }
}

impl std::error::Error for ParseError {}

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(mut tokens: Vec<Token>) -> Self {
        if tokens.is_empty() {
            tokens.push(Token {
                kind: TokenKind::Eof,
                line: 1,
                col: 1,
            });
        }
        Self { tokens, pos: 0 }
    }

    pub fn parse_program(&mut self) -> Result<Program, ParseError> {
        let mut statements = Vec::new();
        while self.peek().kind != TokenKind::Eof {
            statements.push(self.parse_stmt()?);
        }
        Ok(Program { statements })
    }

    fn peek(&self) -> &Token {
        let idx = self.pos.min(self.tokens.len() - 1);
        &self.tokens[idx]
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        tok
    }

    fn error_here(&self, message: impl Into<String>) -> ParseError {
        let tok = self.peek();
        ParseError {
            line: tok.line,
            col: tok.col,
            message: message.into(),
        }
    }

    fn expect_ident(&mut self, context: &str) -> Result<String, ParseError> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Ident(name) => {
                self.advance();
                Ok(name)
            }
            _ => Err(ParseError {
                line: tok.line,
                col: tok.col,
                message: format!("expected identifier for {}, found {:?}", context, tok.kind),
            }),
        }
    }

    fn expect_punct(&mut self, expected: &TokenKind, display: &str) -> Result<(), ParseError> {
        let tok = self.peek().clone();
        if &tok.kind == expected {
            self.advance();
            Ok(())
        } else {
            Err(ParseError {
                line: tok.line,
                col: tok.col,
                message: format!("expected '{}', found {:?}", display, tok.kind),
            })
        }
    }

    fn parse_stmt(&mut self) -> Result<Stmt, ParseError> {
        match self.peek().kind {
            TokenKind::Fn => self.parse_fn_decl(),
            TokenKind::Trait => self.parse_trait_decl(),
            TokenKind::Impl => self.parse_impl_decl(),
            TokenKind::Struct => self.parse_struct_decl(),
            TokenKind::Enum => self.parse_enum_decl(),
            TokenKind::Var => self.parse_var_decl(),
            TokenKind::Return => self.parse_return_stmt(),
            _ => self.parse_expr_stmt(),
        }
    }

    fn parse_type(&mut self) -> Result<String, ParseError> {
        let name = self.expect_ident("type annotation")?;
        if self.peek().kind != TokenKind::Less {
            return Ok(name);
        }
        self.advance();
        let mut args = Vec::new();
        loop {
            args.push(self.parse_type()?);
            if self.peek().kind == TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_punct(&TokenKind::Greater, ">")?;
        Ok(format!("{}<{}>", name, args.join(",")))
    }

    fn parse_generic_params(&mut self) -> Result<Vec<GenericParam>, ParseError> {
        if self.peek().kind != TokenKind::Less {
            return Ok(Vec::new());
        }
        self.advance();
        let mut generics = Vec::new();
        loop {
            let name = self.expect_ident("generic parameter")?;
            let bounds = if self.peek().kind == TokenKind::Colon {
                self.advance();
                self.parse_bounds()?
            } else {
                Vec::new()
            };
            generics.push(GenericParam { name, bounds });
            if self.peek().kind == TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_punct(&TokenKind::Greater, ">")?;
        Ok(generics)
    }

    fn parse_bounds(&mut self) -> Result<Vec<String>, ParseError> {
        let mut bounds = vec![self.expect_ident("trait bound")?];
        while self.peek().kind == TokenKind::Plus {
            self.advance();
            bounds.push(self.expect_ident("trait bound")?);
        }
        Ok(bounds)
    }

    fn parse_fn_header(
        &mut self,
    ) -> Result<(String, Vec<GenericParam>, Vec<Param>, Option<String>), ParseError> {
        self.expect_punct(&TokenKind::Fn, "f")?;
        let name = self.expect_ident("function name")?;
        let mut generics = self.parse_generic_params()?;
        self.expect_punct(&TokenKind::LParen, "(")?;
        let mut params = Vec::new();
        if self.peek().kind != TokenKind::RParen {
            loop {
                let param_name = self.expect_ident("parameter name")?;
                let type_name = if self.peek().kind == TokenKind::Colon {
                    self.advance();
                    Some(self.parse_type()?)
                } else {
                    None
                };
                params.push(Param {
                    name: param_name,
                    type_name,
                });
                if self.peek().kind == TokenKind::Comma {
                    self.advance();
                    if self.peek().kind == TokenKind::RParen {
                        break;
                    }
                } else {
                    break;
                }
            }
        }
        self.expect_punct(&TokenKind::RParen, ")")?;
        let return_type = if self.peek().kind == TokenKind::Colon {
            self.advance();
            Some(self.parse_type()?)
        } else {
            None
        };
        if self.peek().kind == TokenKind::Where {
            self.advance();
            loop {
                let generic_name = self.expect_ident("where-clause generic parameter")?;
                self.expect_punct(&TokenKind::Colon, ":")?;
                let bounds = self.parse_bounds()?;
                if let Some(generic) = generics.iter_mut().find(|g| g.name == generic_name) {
                    generic.bounds.extend(bounds);
                    generic.bounds.sort();
                    generic.bounds.dedup();
                } else {
                    return Err(self.error_here(format!(
                        "where clause refers to undeclared generic parameter '{}'",
                        generic_name
                    )));
                }
                if self.peek().kind == TokenKind::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        Ok((name, generics, params, return_type))
    }

    fn parse_fn_decl(&mut self) -> Result<Stmt, ParseError> {
        let start = self.peek().clone();
        let (name, generics, params, return_type) = self.parse_fn_header()?;
        let body = self.parse_block()?;
        Ok(Stmt::FnDecl {
            name,
            generics,
            params,
            return_type,
            body,
            line: start.line,
            col: start.col,
        })
    }

    fn parse_trait_decl(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance();
        let name = self.expect_ident("trait name")?;
        self.expect_punct(&TokenKind::LBrace, "{")?;
        let mut methods = Vec::new();
        while self.peek().kind != TokenKind::RBrace && self.peek().kind != TokenKind::Eof {
            let (method_name, generics, params, return_type) = self.parse_fn_header()?;
            if !generics.is_empty() {
                return Err(self.error_here(
                    "generic trait methods are not supported",
                ));
            }
            self.expect_punct(&TokenKind::Semicolon, ";")?;
            methods.push(TraitMethod {
                name: method_name,
                params,
                return_type,
            });
        }
        self.expect_punct(&TokenKind::RBrace, "}")?;
        Ok(Stmt::TraitDecl {
            name,
            methods,
            line: start.line,
            col: start.col,
        })
    }

    fn parse_impl_decl(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance();
        let trait_name = self.expect_ident("implemented trait")?;
        self.expect_punct(&TokenKind::For, "for")?;
        let type_name = self.parse_type()?;
        self.expect_punct(&TokenKind::LBrace, "{")?;
        let mut methods = Vec::new();
        while self.peek().kind != TokenKind::RBrace && self.peek().kind != TokenKind::Eof {
            methods.push(self.parse_fn_decl()?);
        }
        self.expect_punct(&TokenKind::RBrace, "}")?;
        Ok(Stmt::ImplDecl {
            trait_name,
            type_name,
            methods,
            line: start.line,
            col: start.col,
        })
    }

    fn parse_struct_decl(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance();
        let name = self.expect_ident("struct name")?;
        let generics = self.parse_generic_params()?;
        self.expect_punct(&TokenKind::LBrace, "{")?;
        let mut fields = Vec::new();
        while self.peek().kind != TokenKind::RBrace && self.peek().kind != TokenKind::Eof {
            let field_name = self.expect_ident("field name")?;
            self.expect_punct(&TokenKind::Colon, ":")?;
            fields.push(StructField {
                name: field_name,
                type_name: self.parse_type()?,
            });
            if self.peek().kind == TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_punct(&TokenKind::RBrace, "}")?;
        Ok(Stmt::StructDecl {
            name,
            generics,
            fields,
            line: start.line,
            col: start.col,
        })
    }

    fn parse_enum_decl(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance();
        let name = self.expect_ident("enum name")?;
        let generics = self.parse_generic_params()?;
        self.expect_punct(&TokenKind::LBrace, "{")?;
        let mut variants = Vec::new();
        while self.peek().kind != TokenKind::RBrace && self.peek().kind != TokenKind::Eof {
            let variant_name = self.expect_ident("enum variant")?;
            let mut fields = Vec::new();
            if self.peek().kind == TokenKind::LParen {
                self.advance();
                if self.peek().kind != TokenKind::RParen {
                    loop {
                        fields.push(self.parse_type()?);
                        if self.peek().kind == TokenKind::Comma {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                }
                self.expect_punct(&TokenKind::RParen, ")")?;
            }
            variants.push(EnumVariant {
                name: variant_name,
                fields,
            });
            if self.peek().kind == TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_punct(&TokenKind::RBrace, "}")?;
        Ok(Stmt::EnumDecl {
            name,
            generics,
            variants,
            line: start.line,
            col: start.col,
        })
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, ParseError> {
        self.expect_punct(&TokenKind::LBrace, "{")?;
        let mut stmts = Vec::new();
        while !matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
            stmts.push(self.parse_stmt()?);
        }
        self.expect_punct(&TokenKind::RBrace, "}")?;
        Ok(stmts)
    }

    fn parse_var_decl(&mut self) -> Result<Stmt, ParseError> {
        self.advance();
        let name = self.expect_ident("variable name")?;
        let type_name = if self.peek().kind == TokenKind::Colon {
            self.advance();
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect_punct(&TokenKind::Equal, "=")?;
        let value = self.parse_expr()?;
        self.expect_punct(&TokenKind::Semicolon, ";")?;
        Ok(Stmt::VarDecl {
            name,
            type_name,
            value,
        })
    }

    fn parse_return_stmt(&mut self) -> Result<Stmt, ParseError> {
        self.advance();
        if self.peek().kind == TokenKind::Semicolon {
            self.advance();
            return Ok(Stmt::Return(None));
        }
        let expr = self.parse_expr()?;
        self.expect_punct(&TokenKind::Semicolon, ";")?;
        Ok(Stmt::Return(Some(expr)))
    }

    fn parse_expr_stmt(&mut self) -> Result<Stmt, ParseError> {
        let expr = self.parse_expr()?;
        self.expect_punct(&TokenKind::Semicolon, ";")?;
        Ok(Stmt::Expr(expr))
    }

    fn parse_expr(&mut self) -> Result<Expr, ParseError> {
        let token = self.peek().clone();
        Ok(Expr::Located {
            line: token.line,
            col: token.col,
            expr: Box::new(self.parse_additive()?),
        })
    }

    fn parse_additive(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_multiplicative()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_multiplicative()?;
            left = Expr::Binary {
                left: Box::new(left),
                op,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_postfix()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                _ => break,
            };
            self.advance();
            let right = self.parse_postfix()?;
            left = Expr::Binary {
                left: Box::new(left),
                op,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_postfix(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.parse_primary()?;
        while self.peek().kind == TokenKind::Question {
            self.advance();
            expr = Expr::Try(Box::new(expr));
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Int(n) => {
                self.advance();
                Ok(Expr::Int(n))
            }
            TokenKind::Str(s) => {
                self.advance();
                Ok(Expr::Str(s))
            }
            TokenKind::Ident(name) => {
                self.advance();
                if self.peek().kind == TokenKind::LParen {
                    self.parse_call(name)
                } else {
                    Ok(Expr::Ident(name))
                }
            }
            TokenKind::Minus => {
                self.advance();
                let rhs = self.parse_primary()?;
                match rhs {
                    Expr::Int(n) => {
                        if let Some(neg) = n.checked_neg() {
                            Ok(Expr::Int(neg))
                        } else {
                            Ok(Expr::Binary {
                                left: Box::new(Expr::Int(0)),
                                op: BinOp::Sub,
                                right: Box::new(Expr::Int(n)),
                            })
                        }
                    }
                    other => Ok(Expr::Binary {
                        left: Box::new(Expr::Int(0)),
                        op: BinOp::Sub,
                        right: Box::new(other),
                    }),
                }
            }
            TokenKind::LParen => {
                self.advance();
                let expr = self.parse_expr()?;
                self.expect_punct(&TokenKind::RParen, ")")?;
                Ok(expr)
            }
            _ => Err(self.error_here(format!("expected expression, found {:?}", tok.kind))),
        }
    }

    fn parse_call(&mut self, callee: String) -> Result<Expr, ParseError> {
        self.expect_punct(&TokenKind::LParen, "(")?;
        let mut args = Vec::new();
        if self.peek().kind != TokenKind::RParen {
            loop {
                args.push(self.parse_expr()?);
                if self.peek().kind == TokenKind::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        self.expect_punct(&TokenKind::RParen, ")")?;
        Ok(Expr::Call { callee, args })
    }
}
