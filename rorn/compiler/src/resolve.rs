use crate::ast::{Program, Stmt};
use std::collections::{HashMap, HashSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

impl Diagnostic {
    pub fn new(line: usize, col: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            col,
            message: message.into(),
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "type error at {}:{}: {}",
            self.line, self.col, self.message
        )
    }
}

#[derive(Debug, Clone, Default)]
pub struct Symbols {
    pub functions: HashMap<String, usize>,
    pub structs: HashSet<String>,
    pub enums: HashSet<String>,
    pub traits: HashMap<String, usize>,
}

pub fn resolve(program: &Program) -> Result<Symbols, Vec<Diagnostic>> {
    let mut symbols = Symbols::default();
    let mut diagnostics = Vec::new();
    for (index, stmt) in program.statements.iter().enumerate() {
        match stmt {
            Stmt::FnDecl {
                name, line, col, ..
            } => {
                if symbols.functions.insert(name.clone(), index).is_some() {
                    diagnostics.push(Diagnostic::new(
                        *line,
                        *col,
                        format!("duplicate function declaration '{}'", name),
                    ));
                }
            }
            Stmt::StructDecl {
                name, line, col, ..
            } => {
                if symbols.enums.contains(name) || !symbols.structs.insert(name.clone()) {
                    diagnostics.push(Diagnostic::new(
                        *line,
                        *col,
                        format!("duplicate type declaration '{}'", name),
                    ));
                }
            }
            Stmt::EnumDecl {
                name, line, col, ..
            } => {
                if symbols.structs.contains(name) || !symbols.enums.insert(name.clone()) {
                    diagnostics.push(Diagnostic::new(
                        *line,
                        *col,
                        format!("duplicate type declaration '{}'", name),
                    ));
                }
            }
            Stmt::TraitDecl {
                name,
                methods,
                line,
                col,
            } => {
                if symbols.traits.insert(name.clone(), methods.len()).is_some() {
                    diagnostics.push(Diagnostic::new(
                        *line,
                        *col,
                        format!("duplicate trait declaration '{}'", name),
                    ));
                }
            }
            _ => {}
        }
    }

    for stmt in &program.statements {
        if let Stmt::FnDecl {
            name,
            params,
            body,
            line,
            col,
            ..
        } = stmt
        {
            let mut locals = HashSet::new();
            for param in params {
                if !locals.insert(param.name.clone()) {
                    diagnostics.push(Diagnostic::new(
                        *line,
                        *col,
                        format!(
                            "duplicate parameter '{}' in function '{}'",
                            param.name, name
                        ),
                    ));
                }
            }
            for inner in body {
                collect_locals(inner, &mut locals, *line, *col, &mut diagnostics);
            }
        }
    }
    if diagnostics.is_empty() {
        Ok(symbols)
    } else {
        Err(diagnostics)
    }
}

fn collect_locals(
    stmt: &Stmt,
    locals: &mut HashSet<String>,
    line: usize,
    col: usize,
    diagnostics: &mut Vec<Diagnostic>,
) {
    match stmt {
        Stmt::VarDecl { name, .. } => {
            if !locals.insert(name.clone()) {
                diagnostics.push(Diagnostic::new(
                    line,
                    col,
                    format!("duplicate local declaration '{}'", name),
                ));
            }
        }
        Stmt::FnDecl { name, .. } => {
            if !locals.insert(name.clone()) {
                diagnostics.push(Diagnostic::new(
                    line,
                    col,
                    format!("duplicate local declaration '{}'", name),
                ));
            }
        }
        Stmt::ImplDecl { methods, .. } => {
            for method in methods {
                collect_locals(method, locals, line, col, diagnostics);
            }
        }
        _ => {}
    }
}