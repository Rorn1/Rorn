#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub statements: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub type_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericParam {
    pub name: String,
    pub bounds: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraitMethod {
    pub name: String,
    pub params: Vec<Param>,
    pub return_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructField {
    pub name: String,
    pub type_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumVariant {
    pub name: String,
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    FnDecl {
        name: String,
        generics: Vec<GenericParam>,
        params: Vec<Param>,
        return_type: Option<String>,
        body: Vec<Stmt>,
        line: usize,
        col: usize,
    },
    TraitDecl {
        name: String,
        methods: Vec<TraitMethod>,
        line: usize,
        col: usize,
    },
    ImplDecl {
        trait_name: String,
        type_name: String,
        methods: Vec<Stmt>,
        line: usize,
        col: usize,
    },
    StructDecl {
        name: String,
        generics: Vec<GenericParam>,
        fields: Vec<StructField>,
        line: usize,
        col: usize,
    },
    EnumDecl {
        name: String,
        generics: Vec<GenericParam>,
        variants: Vec<EnumVariant>,
        line: usize,
        col: usize,
    },
    VarDecl {
        name: String,
        type_name: Option<String>,
        value: Expr,
    },
    Return(Option<Expr>),
    Expr(Expr),
    If {
        condition: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
        line: usize,
        col: usize,
    },
    IfLet {
        pattern: Pattern,
        value: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
        line: usize,
        col: usize,
    },
    While {
        label: Option<String>,
        condition: Expr,
        body: Vec<Stmt>,
        line: usize,
        col: usize,
    },
    Loop {
        label: Option<String>,
        body: Vec<Stmt>,
        line: usize,
        col: usize,
    },
    For {
        label: Option<String>,
        binding: String,
        iterator: Expr,
        body: Vec<Stmt>,
        line: usize,
        col: usize,
    },
    Break {
        label: Option<String>,
        value: Option<Expr>,
        line: usize,
        col: usize,
    },
    Continue {
        label: Option<String>,
        line: usize,
        col: usize,
    },
    Block {
        label: Option<String>,
        body: Vec<Stmt>,
        line: usize,
        col: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Located {
        line: usize,
        col: usize,
        expr: Box<Expr>,
    },
    Int(i64),
    Str(String),
    Ident(String),
    Call {
        callee: String,
        args: Vec<Expr>,
    },
    Binary {
        left: Box<Expr>,
        op: BinOp,
        right: Box<Expr>,
    },
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
        inclusive: bool,
    },
    Tuple(Vec<Expr>),
    Match {
        scrutinee: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    Closure {
        params: Vec<Param>,
        body: Box<Expr>,
        move_capture: bool,
    },
    Try(Box<Expr>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: Expr,
    pub line: usize,
    pub col: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pattern {
    Wildcard,
    Binding(String),
    Int(i64),
    Str(String),
    Bool(bool),
    Range {
        start: i64,
        end: i64,
        inclusive: bool,
    },
    Variant { name: String, fields: Vec<Pattern> },
    Tuple(Vec<Pattern>),
    Struct {
        name: String,
        fields: Vec<(String, Pattern)>,
    },
    Or(Vec<Pattern>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    NotEq,
    Less,
    LessEq,
    Greater,
    GreaterEq,
    And,
    Or,
}
