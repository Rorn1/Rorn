use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    // Keywords
    Fn,     // f
    Var,    // v
    Return, // r
    Trait,
    Impl,
    For,
    Struct,
    Enum,
    Where,
    Match,
    If,
    Else,
    Loop,
    While,
    Break,
    Continue,
    In,
    Let,
    Move,

    // Identifiers and literals
    Ident(String),
    Int(i64),
    Str(String),

    // Punctuation and operators
    LParen,    // (
    RParen,    // )
    LBrace,    // {
    RBrace,    // }
    Colon,     // :
    Semicolon, // ;
    Comma,     // ,
    Equal,     // =
    Plus,      // +
    Minus,     // -
    Star,      // *
    Slash,     // /
    Less,      // <
    Greater,   // >
    ColonColon, // ::
    Question,  // ?
    FatArrow,  // =>
    Pipe,      // |
    DotDot,    // ..
    DotDotEq,  // ..=
    LessEq,    // <=
    GreaterEq, // >=
    EqualEqual, // ==
    BangEqual, // !=
    AndAnd,    // &&
    OrOr,      // ||
    Label(String), // 'name

    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub col: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "lex error at {}:{}: {}", self.line, self.col, self.message)
    }
}

impl std::error::Error for LexError {}

struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
}

impl Lexer {
    fn new(source: &str) -> Self {
        Self {
            chars: source.chars().collect(),
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.pos + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.chars.get(self.pos).copied()?;
        self.pos += 1;
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn skip_whitespace_and_comments(&mut self) -> Result<(), LexError> {
        loop {
            match self.peek() {
                Some(' ' | '\t' | '\r' | '\n') => {
                    self.advance();
                }
                Some('/') if self.peek_next() == Some('/') => {
                    while let Some(ch) = self.advance() {
                        if ch == '\n' {
                            break;
                        }
                    }
                }
                Some('/') if self.peek_next() == Some('*') => {
                    let line = self.line;
                    let col = self.col;
                    self.advance();
                    self.advance();
                    let mut nesting = 1usize;
                    while nesting > 0 {
                        match (self.peek(), self.peek_next()) {
                            (Some('/'), Some('*')) => {
                                self.advance();
                                self.advance();
                                nesting += 1;
                            }
                            (Some('*'), Some('/')) => {
                                self.advance();
                                self.advance();
                                nesting -= 1;
                            }
                            (Some(_), _) => {
                                self.advance();
                            }
                            (None, _) => {
                                return Err(LexError {
                                    line,
                                    col,
                                    message: "unterminated block comment".to_string(),
                                });
                            }
                        }
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn lex_string(&mut self, start_line: usize, start_col: usize) -> Result<String, LexError> {
        let mut value = String::new();
        while let Some(ch) = self.advance() {
            match ch {
                '"' => return Ok(value),
                '\\' => {
                    let esc_line = self.line;
                    let esc_col = self.col;
                    match self.advance() {
                        Some('"') => value.push('"'),
                        Some('\\') => value.push('\\'),
                        Some('n') => value.push('\n'),
                        Some('r') => value.push('\r'),
                        Some('t') => value.push('\t'),
                        Some(other) => {
                            return Err(LexError {
                                line: esc_line,
                                col: esc_col,
                                message: format!("unknown escape sequence '\\{}'", other),
                            });
                        }
                        None => {
                            return Err(LexError {
                                line: start_line,
                                col: start_col,
                                message: "unterminated string literal".to_string(),
                            });
                        }
                    }
                }
                '\n' => {
                    return Err(LexError {
                        line: start_line,
                        col: start_col,
                        message: "unterminated string literal before newline".to_string(),
                    });
                }
                other => value.push(other),
            }
        }

        Err(LexError {
            line: start_line,
            col: start_col,
            message: "unterminated string literal".to_string(),
        })
    }

    fn lex_number(
        &mut self,
        first: char,
        start_line: usize,
        start_col: usize,
    ) -> Result<i64, LexError> {
        let mut text = String::new();
        text.push(first);

        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() {
                text.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        text.parse::<i64>().map_err(|_| LexError {
            line: start_line,
            col: start_col,
            message: format!("invalid integer literal '{}'", text),
        })
    }

    fn lex_ident_or_keyword(&mut self, first: char) -> TokenKind {
        let mut ident = String::new();
        ident.push(first);

        while let Some(ch) = self.peek() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                ident.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        match ident.as_str() {
            "f" => TokenKind::Fn,
            "v" => TokenKind::Var,
            "r" => TokenKind::Return,
            "trait" => TokenKind::Trait,
            "impl" => TokenKind::Impl,
            "for" => TokenKind::For,
            "struct" => TokenKind::Struct,
            "enum" => TokenKind::Enum,
            "where" => TokenKind::Where,
            "match" => TokenKind::Match,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "loop" => TokenKind::Loop,
            "while" => TokenKind::While,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "in" => TokenKind::In,
            "let" => TokenKind::Let,
            "move" => TokenKind::Move,
            _ => TokenKind::Ident(ident),
        }
    }

    fn next_tokens(&mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();

        loop {
            self.skip_whitespace_and_comments()?;
            let line = self.line;
            let col = self.col;

            let Some(ch) = self.advance() else {
                tokens.push(Token {
                    kind: TokenKind::Eof,
                    line,
                    col,
                });
                return Ok(tokens);
            };

            let kind = match ch {
                '(' => TokenKind::LParen,
                ')' => TokenKind::RParen,
                '{' => TokenKind::LBrace,
                '}' => TokenKind::RBrace,
                ':' if self.peek() == Some(':') => {
                    self.advance();
                    TokenKind::ColonColon
                }
                ':' => TokenKind::Colon,
                ';' => TokenKind::Semicolon,
                ',' => TokenKind::Comma,
                '=' if self.peek() == Some('=') => {
                    self.advance();
                    TokenKind::EqualEqual
                }
                '=' if self.peek() == Some('>') => {
                    self.advance();
                    TokenKind::FatArrow
                }
                '=' => TokenKind::Equal,
                '!' if self.peek() == Some('=') => {
                    self.advance();
                    TokenKind::BangEqual
                }
                '&' if self.peek() == Some('&') => {
                    self.advance();
                    TokenKind::AndAnd
                }
                '|' if self.peek() == Some('|') => {
                    self.advance();
                    TokenKind::OrOr
                }
                '|' => TokenKind::Pipe,
                '+' => TokenKind::Plus,
                '-' => TokenKind::Minus,
                '*' => TokenKind::Star,
                '/' => TokenKind::Slash,
                '<' if self.peek() == Some('=') => {
                    self.advance();
                    TokenKind::LessEq
                }
                '<' => TokenKind::Less,
                '>' if self.peek() == Some('=') => {
                    self.advance();
                    TokenKind::GreaterEq
                }
                '>' => TokenKind::Greater,
                '.' if self.peek() == Some('.') => {
                    self.advance();
                    if self.peek() == Some('=') {
                        self.advance();
                        TokenKind::DotDotEq
                    } else {
                        TokenKind::DotDot
                    }
                }
                '\'' => {
                    let mut label = String::new();
                    while let Some(next) = self.peek() {
                        if next.is_ascii_alphanumeric() || next == '_' {
                            label.push(next);
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    if label.is_empty() {
                        return Err(LexError {
                            line,
                            col,
                            message: "expected label name after apostrophe".to_string(),
                        });
                    }
                    TokenKind::Label(label)
                }
                '?' => TokenKind::Question,
                '"' => TokenKind::Str(self.lex_string(line, col)?),
                c if c.is_ascii_digit() => TokenKind::Int(self.lex_number(c, line, col)?),
                c if c.is_ascii_alphabetic() || c == '_' => self.lex_ident_or_keyword(c),
                other => {
                    return Err(LexError {
                        line,
                        col,
                        message: format!("unexpected character '{}'", other),
                    });
                }
            };

            tokens.push(Token { kind, line, col });
        }
    }
}

pub fn tokenize(source: &str) -> Result<Vec<Token>, LexError> {
    Lexer::new(source).next_tokens()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_nested_block_comments_and_rejects_unterminated_comments() {
        let tokens = tokenize("/* outer /* nested */ done */ f main() {}")
            .expect("closed comments should be skipped");
        assert_eq!(tokens[0].kind, TokenKind::Fn);
        let error = tokenize("f main() {} /* open").expect_err("open comment should fail");
        assert_eq!(error.message, "unterminated block comment");
    }
}
