use crate::ast::{
    BinOp, EnumVariant, Expr, GenericParam, MatchArm, Param, Pattern, Program, Stmt, StructField,
    TraitMethod,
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
    errors: Vec<ParseError>,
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
        Self {
            tokens,
            pos: 0,
            errors: Vec::new(),
        }
    }

    pub fn parse_program(&mut self) -> Result<Program, ParseError> {
        let (program, errors) = self.parse_program_recovering();
        if let Some(error) = errors.into_iter().next() {
            return Err(error);
        }
        Ok(program)
    }

    pub fn parse_program_recovering(&mut self) -> (Program, Vec<ParseError>) {
        self.errors.clear();
        let mut statements = Vec::new();
        while self.peek().kind != TokenKind::Eof {
            let start = self.pos;
            match self.parse_stmt() {
                Ok(statement) => statements.push(statement),
                Err(error) => {
                    self.errors.push(error);
                    self.recover_statement(start, false);
                }
            }
        }
        (Program { statements }, std::mem::take(&mut self.errors))
    }

    fn recover_statement(&mut self, start: usize, in_block: bool) {
        if self.pos == start && self.peek().kind != TokenKind::Eof {
            self.advance();
        }
        loop {
            let token = self.peek();
            if token.kind == TokenKind::Eof || (in_block && token.kind == TokenKind::RBrace) {
                return;
            }
            if token.kind == TokenKind::Semicolon {
                self.advance();
                return;
            }
            let statement_start = matches!(
                token.kind,
                TokenKind::Fn
                    | TokenKind::Trait
                    | TokenKind::Impl
                    | TokenKind::Struct
                    | TokenKind::Enum
                    | TokenKind::Var
                    | TokenKind::Return
                    | TokenKind::If
                    | TokenKind::While
                    | TokenKind::Loop
                    | TokenKind::For
                    | TokenKind::Break
                    | TokenKind::Continue
            );
            if statement_start && self.pos > start {
                return;
            }
            self.advance();
        }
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
        if let TokenKind::Label(label) = self.peek().kind.clone() {
            let start = self.advance();
            self.expect_punct(&TokenKind::Colon, ":")?;
            return self.parse_labeled_stmt(label, start.line, start.col);
        }
        match self.peek().kind {
            TokenKind::Fn => self.parse_fn_decl(),
            TokenKind::Trait => self.parse_trait_decl(),
            TokenKind::Impl => self.parse_impl_decl(),
            TokenKind::Struct => self.parse_struct_decl(),
            TokenKind::Enum => self.parse_enum_decl(),
            TokenKind::Var => self.parse_var_decl(),
            TokenKind::Return => self.parse_return_stmt(),
            TokenKind::If => self.parse_if_stmt(),
            TokenKind::While => self.parse_while_stmt(None),
            TokenKind::Loop => self.parse_loop_stmt(None),
            TokenKind::For => self.parse_for_stmt(None),
            TokenKind::Break => self.parse_break_stmt(),
            TokenKind::Continue => self.parse_continue_stmt(),
            _ => self.parse_expr_stmt(),
        }
    }

    fn parse_labeled_stmt(
        &mut self,
        label: String,
        line: usize,
        col: usize,
    ) -> Result<Stmt, ParseError> {
        match self.peek().kind {
            TokenKind::Loop => self.parse_loop_stmt(Some((label, line, col))),
            TokenKind::While => self.parse_while_stmt(Some((label, line, col))),
            TokenKind::For => self.parse_for_stmt(Some((label, line, col))),
            TokenKind::LBrace => Ok(Stmt::Block {
                label: Some(label),
                body: self.parse_block()?,
                line,
                col,
            }),
            _ => Err(self.error_here("a label must precede a loop or block")),
        }
    }

    fn parse_if_stmt(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance();
        if self.peek().kind == TokenKind::Let {
            self.advance();
            let pattern = self.parse_pattern()?;
            self.expect_punct(&TokenKind::Equal, "=")?;
            let value = self.parse_expr()?;
            let then_body = self.parse_block()?;
            let else_body = if self.peek().kind == TokenKind::Else {
                self.advance();
                self.parse_block()?
            } else {
                Vec::new()
            };
            return Ok(Stmt::IfLet {
                pattern,
                value,
                then_body,
                else_body,
                line: start.line,
                col: start.col,
            });
        }
        let condition = self.parse_expr()?;
        let then_body = self.parse_block()?;
        let else_body = if self.peek().kind == TokenKind::Else {
            self.advance();
            if self.peek().kind == TokenKind::If {
                vec![self.parse_if_stmt()?]
            } else {
                self.parse_block()?
            }
        } else {
            Vec::new()
        };
        Ok(Stmt::If {
            condition,
            then_body,
            else_body,
            line: start.line,
            col: start.col,
        })
    }

    fn parse_while_stmt(
        &mut self,
        label: Option<(String, usize, usize)>,
    ) -> Result<Stmt, ParseError> {
        let start = self.advance();
        let condition = self.parse_expr()?;
        let body = self.parse_block()?;
        let (label, line, col) =
            label.map_or((None, start.line, start.col), |(name, line, col)| {
                (Some(name), line, col)
            });
        Ok(Stmt::While {
            label,
            condition,
            body,
            line,
            col,
        })
    }

    fn parse_loop_stmt(
        &mut self,
        label: Option<(String, usize, usize)>,
    ) -> Result<Stmt, ParseError> {
        let start = self.advance();
        let body = self.parse_block()?;
        let (label, line, col) =
            label.map_or((None, start.line, start.col), |(name, line, col)| {
                (Some(name), line, col)
            });
        Ok(Stmt::Loop {
            label,
            body,
            line,
            col,
        })
    }

    fn parse_for_stmt(
        &mut self,
        label: Option<(String, usize, usize)>,
    ) -> Result<Stmt, ParseError> {
        let start = self.advance();
        let binding = self.expect_ident("for-loop binding")?;
        self.expect_punct(&TokenKind::In, "in")?;
        let iterator = self.parse_expr()?;
        let body = self.parse_block()?;
        let (label, line, col) =
            label.map_or((None, start.line, start.col), |(name, line, col)| {
                (Some(name), line, col)
            });
        Ok(Stmt::For {
            label,
            binding,
            iterator,
            body,
            line,
            col,
        })
    }

    fn parse_break_stmt(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance();
        let label = match self.peek().kind.clone() {
            TokenKind::Label(name) => {
                self.advance();
                Some(name)
            }
            _ => None,
        };
        let value = if self.peek().kind == TokenKind::Semicolon {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.expect_punct(&TokenKind::Semicolon, ";")?;
        Ok(Stmt::Break {
            label,
            value,
            line: start.line,
            col: start.col,
        })
    }

    fn parse_continue_stmt(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance();
        let label = match self.peek().kind.clone() {
            TokenKind::Label(name) => {
                self.advance();
                Some(name)
            }
            _ => None,
        };
        self.expect_punct(&TokenKind::Semicolon, ";")?;
        Ok(Stmt::Continue {
            label,
            line: start.line,
            col: start.col,
        })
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
            let start = self.pos;
            match self.parse_stmt() {
                Ok(statement) => stmts.push(statement),
                Err(error) => {
                    self.errors.push(error);
                    self.recover_statement(start, true);
                }
            }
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
            expr: Box::new(self.parse_logical_or()?),
        })
    }

    fn parse_logical_or(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_logical_and()?;
        while self.peek().kind == TokenKind::OrOr {
            self.advance();
            left = Expr::Binary {
                left: Box::new(left),
                op: BinOp::Or,
                right: Box::new(self.parse_logical_and()?),
            };
        }
        Ok(left)
    }

    fn parse_logical_and(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_equality()?;
        while self.peek().kind == TokenKind::AndAnd {
            self.advance();
            left = Expr::Binary {
                left: Box::new(left),
                op: BinOp::And,
                right: Box::new(self.parse_equality()?),
            };
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_comparison()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::EqualEqual => BinOp::Eq,
                TokenKind::BangEqual => BinOp::NotEq,
                _ => break,
            };
            self.advance();
            left = Expr::Binary {
                left: Box::new(left),
                op,
                right: Box::new(self.parse_comparison()?),
            };
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_range()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Less => BinOp::Less,
                TokenKind::LessEq => BinOp::LessEq,
                TokenKind::Greater => BinOp::Greater,
                TokenKind::GreaterEq => BinOp::GreaterEq,
                _ => break,
            };
            self.advance();
            left = Expr::Binary {
                left: Box::new(left),
                op,
                right: Box::new(self.parse_range()?),
            };
        }
        Ok(left)
    }

    fn parse_range(&mut self) -> Result<Expr, ParseError> {
        let start = self.parse_additive()?;
        let inclusive = match self.peek().kind {
            TokenKind::DotDot => false,
            TokenKind::DotDotEq => true,
            _ => return Ok(start),
        };
        self.advance();
        Ok(Expr::Range {
            start: Box::new(start),
            end: Box::new(self.parse_additive()?),
            inclusive,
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
            TokenKind::Match => self.parse_match_expr(),
            TokenKind::Pipe => self.parse_closure_expr(false),
            TokenKind::Move => {
                self.advance();
                self.parse_closure_expr(true)
            }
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
                let first = self.parse_expr()?;
                if self.peek().kind == TokenKind::Comma {
                    let mut items = vec![first];
                    while self.peek().kind == TokenKind::Comma {
                        self.advance();
                        if self.peek().kind == TokenKind::RParen {
                            break;
                        }
                        items.push(self.parse_expr()?);
                    }
                    self.expect_punct(&TokenKind::RParen, ")")?;
                    return Ok(Expr::Tuple(items));
                }
                self.expect_punct(&TokenKind::RParen, ")")?;
                Ok(first)
            }
            _ => Err(self.error_here(format!("expected expression, found {:?}", tok.kind))),
        }
    }

    fn parse_closure_expr(&mut self, move_capture: bool) -> Result<Expr, ParseError> {
            self.expect_punct(&TokenKind::Pipe, "|")?;
            let mut params = Vec::new();
            while self.peek().kind != TokenKind::Pipe {
                let name = self.expect_ident("closure parameter")?;
                let type_name = if self.peek().kind == TokenKind::Colon {
                    self.advance();
                    Some(self.parse_type()?)
                } else {
                    None
                };
                params.push(Param { name, type_name });
                if self.peek().kind == TokenKind::Comma {
                    self.advance();
                } else if self.peek().kind != TokenKind::Pipe {
                    return Err(self.error_here("expected ',' or closing '|' in closure parameters"));
                }
            }
            self.expect_punct(&TokenKind::Pipe, "|")?;
            let body = self.parse_expr()?;
            Ok(Expr::Closure {
                params,
                body: Box::new(body),
                move_capture,
            })
        }

    fn parse_match_expr(&mut self) -> Result<Expr, ParseError> {
            self.advance();
            let scrutinee = self.parse_expr()?;
            self.expect_punct(&TokenKind::LBrace, "{")?;
            let mut arms = Vec::new();
            while self.peek().kind != TokenKind::RBrace && self.peek().kind != TokenKind::Eof {
                let start = self.peek().clone();
                let pattern = self.parse_pattern()?;
                let guard = if self.peek().kind == TokenKind::If {
                    self.advance();
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                self.expect_punct(&TokenKind::FatArrow, "=>")?;
                let body = self.parse_expr()?;
                arms.push(MatchArm {
                    pattern,
                    guard,
                    body,
                    line: start.line,
                    col: start.col,
                });
                if self.peek().kind == TokenKind::Comma {
                    self.advance();
                } else if self.peek().kind != TokenKind::RBrace {
                    return Err(self.error_here("expected ',' between match arms"));
                }
            }
            self.expect_punct(&TokenKind::RBrace, "}")?;
            if arms.is_empty() {
                return Err(self.error_here("match expression requires at least one arm"));
            }
            Ok(Expr::Match {
                scrutinee: Box::new(scrutinee),
                arms,
            })
        }

    fn parse_pattern(&mut self) -> Result<Pattern, ParseError> {
            let mut first = self.parse_pattern_atom()?;
            if matches!(self.peek().kind, TokenKind::DotDot | TokenKind::DotDotEq) {
                let inclusive = self.peek().kind == TokenKind::DotDotEq;
                if let Pattern::Int(start) = first {
                    self.advance();
                    let end_token = self.advance();
                    let TokenKind::Int(end) = end_token.kind else {
                        return Err(ParseError {
                            line: end_token.line,
                            col: end_token.col,
                            message: "expected integer at end of range pattern".to_string(),
                        });
                    };
                    first = Pattern::Range {
                        start,
                        end,
                        inclusive,
                    };
                } else {
                    return Err(self.error_here("range patterns must start with an integer literal"));
                }
            }
            let mut alternatives = vec![first];
            while self.peek().kind == TokenKind::Pipe {
                self.advance();
                alternatives.push(self.parse_pattern_atom()?);
            }
            Ok(if alternatives.len() == 1 {
                alternatives.pop().unwrap()
            } else {
                Pattern::Or(alternatives)
            })
        }

    fn parse_pattern_atom(&mut self) -> Result<Pattern, ParseError> {
            let token = self.advance();
            match token.kind {
                TokenKind::Int(value) => Ok(Pattern::Int(value)),
                TokenKind::Str(value) => Ok(Pattern::Str(value)),
                TokenKind::Ident(name) if name == "_" => Ok(Pattern::Wildcard),
                TokenKind::Ident(name) if name == "true" => Ok(Pattern::Bool(true)),
                TokenKind::Ident(name) if name == "false" => Ok(Pattern::Bool(false)),
                TokenKind::Ident(name) if self.peek().kind == TokenKind::LParen => {
                    self.advance();
                    let mut fields = Vec::new();
                    if self.peek().kind != TokenKind::RParen {
                        loop {
                            fields.push(self.parse_pattern()?);
                            if self.peek().kind == TokenKind::Comma {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                    }
                    self.expect_punct(&TokenKind::RParen, ")")?;
                    Ok(Pattern::Variant { name, fields })
                }
                TokenKind::Ident(name) if self.peek().kind == TokenKind::LBrace => {
                    self.advance();
                    let mut fields = Vec::new();
                    while self.peek().kind != TokenKind::RBrace && self.peek().kind != TokenKind::Eof {
                        let field = self.expect_ident("struct pattern field")?;
                        let pattern = if self.peek().kind == TokenKind::Colon {
                            self.advance();
                            self.parse_pattern()?
                        } else {
                            Pattern::Binding(field.clone())
                        };
                        fields.push((field, pattern));
                        if self.peek().kind == TokenKind::Comma {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    self.expect_punct(&TokenKind::RBrace, "}")?;
                    Ok(Pattern::Struct { name, fields })
                }
                TokenKind::Ident(name)
                    if name.chars().next().is_some_and(char::is_uppercase) =>
                {
                    Ok(Pattern::Variant {
                        name,
                        fields: Vec::new(),
                    })
                }
                TokenKind::Ident(name) => Ok(Pattern::Binding(name)),
                TokenKind::LParen => {
                    let mut items = Vec::new();
                    if self.peek().kind != TokenKind::RParen {
                        loop {
                            items.push(self.parse_pattern()?);
                            if self.peek().kind == TokenKind::Comma {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                    }
                    self.expect_punct(&TokenKind::RParen, ")")?;
                    Ok(Pattern::Tuple(items))
                }
                _ => Err(ParseError {
                    line: token.line,
                    col: token.col,
                    message: format!("expected pattern, found {:?}", token.kind),
                }),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer;

    #[test]
    fn recovering_parser_reports_multiple_statement_errors_and_continues() {
        let tokens = lexer::tokenize(
            "f main(): i {\n v first = ;\n v second = ;\n r 0;\n}\nf next(): i { r 1; }",
        )
        .expect("fixture should lex");
        let (program, errors) = Parser::new(tokens).parse_program_recovering();
        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0].line, 2);
        assert_eq!(errors[1].line, 3);
        assert_eq!(program.statements.len(), 2);
    }

    #[test]
    fn fail_fast_parser_remains_compatible_with_existing_callers() {
        let tokens = lexer::tokenize("f main() { v item = ; }").expect("fixture should lex");
        let error = Parser::new(tokens)
            .parse_program()
            .expect_err("fail-fast API should return first error");
        assert_eq!(error.line, 1);
    }
}
