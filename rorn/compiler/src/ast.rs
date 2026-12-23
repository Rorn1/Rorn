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
    Try(Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
}
