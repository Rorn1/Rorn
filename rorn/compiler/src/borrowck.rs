use crate::ast::{Expr, Program, Stmt};
use crate::resolve::Diagnostic;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueState {
    Owned,
    Moved,
    BorrowedShared,
    BorrowedMut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cleanup {
    pub function: String,
    pub scope_depth: usize,
    pub variables: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CleanupPlan {
    pub scopes: Vec<Cleanup>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct BorrowRef {
    origin: usize,
    mutable: bool,
}

struct Binding {
    name: String,
    state: ValueState,
    copyable: bool,
    borrows: Vec<bool>,
    references: Vec<BorrowRef>,
}

struct Checker {
    function: String,
    scopes: Vec<Vec<usize>>,
    bindings: Vec<Binding>,
    names: HashMap<String, usize>,
    diagnostics: Vec<Diagnostic>,
    plan: CleanupPlan,
}

pub fn check_program(program: &Program) -> Result<CleanupPlan, Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    let mut plan = CleanupPlan::default();
    for statement in &program.statements {
        if let Stmt::FnDecl {
            name, params, body, ..
        } = statement
        {
            let mut checker = Checker::new(name);
            checker.begin_scope();
            for param in params {
                let index = checker.declare(&param.name);
                checker.bindings[index].copyable = param
                    .type_name
                    .as_deref()
                    .is_some_and(is_copy_type);
            }
            checker.check_scope_body(body);
            checker.end_scope();
            diagnostics.extend(checker.diagnostics);
            plan.scopes.extend(checker.plan.scopes);
        }
    }
    if diagnostics.is_empty() {
        Ok(plan)
    } else {
        Err(diagnostics)
    }
}

impl Checker {
    fn new(function: &str) -> Self {
        Self {
            function: function.to_string(),
            scopes: Vec::new(),
            bindings: Vec::new(),
            names: HashMap::new(),
            diagnostics: Vec::new(),
            plan: CleanupPlan::default(),
        }
    }

    fn begin_scope(&mut self) {
        self.scopes.push(Vec::new());
    }

    fn declare(&mut self, name: &str) -> usize {
        let index = self.bindings.len();
        self.bindings.push(Binding {
            name: name.to_string(),
            state: ValueState::Owned,
            copyable: false,
            borrows: Vec::new(),
            references: Vec::new(),
        });
        self.names.insert(name.to_string(), index);
        if let Some(scope) = self.scopes.last_mut() {
            scope.push(index);
        }
        index
    }

    fn end_scope(&mut self) {
        let depth = self.scopes.len().saturating_sub(1);
        let locals = self.scopes.pop().unwrap_or_default();
        let mut cleanup = Vec::new();
        for index in locals.into_iter().rev() {
            let references = self.bindings[index].references.clone();
            self.release(&references);
            if self.bindings[index].state == ValueState::Owned {
                cleanup.push(self.bindings[index].name.clone());
            }
            self.names.remove(&self.bindings[index].name);
        }
        if !cleanup.is_empty() {
            self.plan.scopes.push(Cleanup {
                function: self.function.clone(),
                scope_depth: depth,
                variables: cleanup,
            });
        }
    }

    fn check_scope_body(&mut self, body: &[Stmt]) {
        self.begin_scope();
        for statement in body {
            self.check_statement(statement);
        }
        self.end_scope();
    }

    fn check_statement(&mut self, statement: &Stmt) {
        match statement {
            Stmt::VarDecl {
                name,
                type_name,
                value,
            } => {
                let references = self.check_expr(value, 1, 1);
                let index = self.declare(name);
                self.bindings[index].copyable = type_name
                    .as_deref()
                    .map(is_copy_type)
                    .unwrap_or_else(|| is_copy_expr(value));
                self.bindings[index].references = references;
                if !self.bindings[index].references.is_empty() {
                    self.bindings[index].state = ValueState::Owned;
                }
            }
            Stmt::Expr(expr) => {
                let references = self.check_expr(expr, 1, 1);
                self.release(&references);
            }
            Stmt::Return(Some(expr)) => {
                let references = self.check_expr(expr, 1, 1);
                if !references.is_empty() {
                    let (line, col) = expr_location(expr);
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        "borrowed reference cannot escape its owning scope",
                    ));
                }
                self.release(&references);
            }
            Stmt::Return(None) => {}
            Stmt::If {
                condition,
                then_body,
                else_body,
                ..
            } => {
                let references = self.check_expr(condition, 1, 1);
                self.release(&references);
                self.check_scope_body(then_body);
                self.check_scope_body(else_body);
            }
            Stmt::IfLet {
                value,
                then_body,
                else_body,
                ..
            } => {
                let references = self.check_expr(value, 1, 1);
                self.release(&references);
                self.check_scope_body(then_body);
                self.check_scope_body(else_body);
            }
            Stmt::While {
                condition, body, ..
            } => {
                let references = self.check_expr(condition, 1, 1);
                self.release(&references);
                self.check_scope_body(body);
            }
            Stmt::For {
                binding,
                iterator,
                body,
                ..
            } => {
                let references = self.check_expr(iterator, 1, 1);
                self.release(&references);
                self.begin_scope();
                self.declare(binding);
                for inner in body {
                    self.check_statement(inner);
                }
                self.end_scope();
            }
            Stmt::Loop { body, .. } | Stmt::Block { body, .. } => {
                self.check_scope_body(body)
            }
            Stmt::Break { value, .. } => {
                if let Some(value) = value {
                    let refs = self.check_expr(value, 1, 1);
                    self.release(&refs);
                }
            }
            Stmt::Continue { .. }
            | Stmt::FnDecl { .. }
            | Stmt::TraitDecl { .. }
            | Stmt::ImplDecl { .. }
            | Stmt::StructDecl { .. }
            | Stmt::EnumDecl { .. } => {}
        }
    }

    fn check_expr(&mut self, expr: &Expr, line: usize, col: usize) -> Vec<BorrowRef> {
        match expr {
            Expr::Located {
                line: expr_line,
                col: expr_col,
                expr,
            } => self.check_expr(expr, *expr_line, *expr_col),
            Expr::Ident(name) => {
                if let Some(index) = self.names.get(name).copied() {
                    if self.bindings[index].state == ValueState::Moved {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            format!("use of moved value '{}'", name),
                        ));
                    }
                    if self.bindings[index].borrows.iter().any(|is_mut| *is_mut) {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            format!("cannot read '{}' while it is mutably borrowed", name),
                        ));
                    }
                    self.bindings[index].references.clone()
                } else {
                    Vec::new()
                }
            }
            Expr::Call { callee, args } if callee == "borrow" || callee == "borrow_mut" => {
                if args.len() != 1 {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("{} expects exactly one local value", callee),
                    ));
                    return Vec::new();
                }
                let Some(name) = direct_ident(&args[0]) else {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("{} currently requires a local identifier", callee),
                    ));
                    return Vec::new();
                };
                let Some(index) = self.names.get(name).copied() else {
                    return Vec::new();
                };
                let mutable = callee == "borrow_mut";
                let conflict = if mutable {
                    !self.bindings[index].borrows.is_empty()
                } else {
                    self.bindings[index].borrows.iter().any(|is_mut| *is_mut)
                };
                if conflict {
                    let kind = if mutable { "mutable" } else { "shared" };
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("overlapping {} borrow of '{}'", kind, name),
                    ));
                    return Vec::new();
                }
                if self.bindings[index].state == ValueState::Moved {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("cannot borrow moved value '{}'", name),
                    ));
                    return Vec::new();
                }
                self.bindings[index].borrows.push(mutable);
                vec![BorrowRef {
                    origin: index,
                    mutable,
                }]
            }
            Expr::Call { callee, args } if callee == "move_value" => {
                if args.len() == 1 {
                    if let Some(name) = direct_ident(&args[0]) {
                        if let Some(index) = self.names.get(name).copied() {
                            if !self.bindings[index].borrows.is_empty() {
                                self.diagnostics.push(Diagnostic::new(
                                    line,
                                    col,
                                    format!("cannot move '{}' while it is borrowed", name),
                                ));
                            } else if self.bindings[index].state == ValueState::Moved {
                                self.diagnostics.push(Diagnostic::new(
                                    line,
                                    col,
                                    format!("value '{}' was already moved", name),
                                ));
                            } else if !self.bindings[index].copyable {
                                self.bindings[index].state = ValueState::Moved;
                            }
                        }
                    } else {
                        self.check_expr(&args[0], line, col);
                    }
                }
                Vec::new()
            }
            Expr::Call { callee, args } if callee == "drop" => {
                if let Some(arg) = args.first() {
                    if let Some(name) = direct_ident(arg) {
                        if let Some(index) = self.names.get(name).copied() {
                            let refs = self.bindings[index].references.clone();
                            if !refs.is_empty() {
                                self.release(&refs);
                            } else if !self.bindings[index].borrows.is_empty() {
                                self.diagnostics.push(Diagnostic::new(
                                    line,
                                    col,
                                    format!("cannot drop '{}' while it is borrowed", name),
                                ));
                            }
                            self.bindings[index].state = ValueState::Moved;
                        }
                    } else {
                        self.check_expr(arg, line, col);
                    }
                }
                Vec::new()
            }
            Expr::Call { callee, args } => {
                if let Some(index) = self.names.get(callee).copied() {
                    if self.bindings[index].state == ValueState::Moved {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            format!("use of moved value '{}'", callee),
                        ));
                    }
                    if self.bindings[index].borrows.iter().any(|is_mut| *is_mut) {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            format!("cannot call '{}' while it is mutably borrowed", callee),
                        ));
                    }
                }
                let mut temporary = Vec::new();
                for arg in args {
                    temporary.extend(self.check_expr(arg, line, col));
                }
                self.release(&temporary);
                Vec::new()
            }
            Expr::Closure {
                params,
                body,
                move_capture,
            } => {
                let mut captures = HashSet::new();
                collect_identifiers(body, &mut captures);
                for param in params {
                    captures.remove(&param.name);
                }
                let mut references = Vec::new();
                let mut ordered = captures.into_iter().collect::<Vec<_>>();
                ordered.sort();
                for name in ordered {
                    let Some(index) = self.names.get(&name).copied() else {
                        continue;
                    };
                    if *move_capture {
                        if self.bindings[index].copyable {
                            continue;
                        } else if self.bindings[index].borrows.is_empty()
                            && self.bindings[index].state == ValueState::Owned
                        {
                            self.bindings[index].state = ValueState::Moved;
                        } else {
                            self.diagnostics.push(Diagnostic::new(
                                line,
                                col,
                                format!("cannot move captured value '{}' while borrowed", name),
                            ));
                        }
                    } else if !self.bindings[index].borrows.iter().any(|is_mut| *is_mut) {
                        self.bindings[index].borrows.push(false);
                        references.push(BorrowRef {
                            origin: index,
                            mutable: false,
                        });
                    } else {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            format!("cannot capture '{}' while it is mutably borrowed", name),
                        ));
                    }
                }
                references
            }
            Expr::Binary { left, right, .. } => {
                let mut refs = self.check_expr(left, line, col);
                refs.extend(self.check_expr(right, line, col));
                self.release(&refs);
                Vec::new()
            }
            Expr::Range { start, end, .. } => {
                let mut refs = self.check_expr(start, line, col);
                refs.extend(self.check_expr(end, line, col));
                self.release(&refs);
                Vec::new()
            }
            Expr::Tuple(items) => {
                let mut refs = Vec::new();
                for item in items {
                    refs.extend(self.check_expr(item, line, col));
                }
                refs
            }
            Expr::Match { scrutinee, arms } => {
                let refs = self.check_expr(scrutinee, line, col);
                self.release(&refs);
                for arm in arms {
                    if let Some(guard) = &arm.guard {
                        let refs = self.check_expr(guard, arm.line, arm.col);
                        self.release(&refs);
                    }
                    let refs = self.check_expr(&arm.body, arm.line, arm.col);
                    self.release(&refs);
                }
                Vec::new()
            }
            Expr::Try(inner) => self.check_expr(inner, line, col),
            Expr::Int(_) | Expr::Str(_) => Vec::new(),
        }
    }

    fn release(&mut self, refs: &[BorrowRef]) {
        for reference in refs.iter().rev() {
            if let Some(position) = self.bindings[reference.origin]
                .borrows
                .iter()
                .rposition(|is_mut| *is_mut == reference.mutable)
            {
                self.bindings[reference.origin].borrows.remove(position);
            }
        }
    }
}

fn direct_ident(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Located { expr, .. } => direct_ident(expr),
        Expr::Ident(name) => Some(name),
        _ => None,
    }
}

fn expr_location(expr: &Expr) -> (usize, usize) {
    match expr {
        Expr::Located { line, col, .. } => (*line, *col),
        _ => (1, 1),
    }
}

fn is_copy_expr(expr: &Expr) -> bool {
    match expr {
        Expr::Located { expr, .. } => is_copy_expr(expr),
        Expr::Int(_) | Expr::Str(_) => true,
        Expr::Binary { left, right, .. } => is_copy_expr(left) && is_copy_expr(right),
        _ => false,
    }
}

fn is_copy_type(type_name: &str) -> bool {
    matches!(
        type_name,
        "i" | "i32" | "i64" | "f32" | "f64" | "b" | "bool" | "s" | "str"
    )
}

fn collect_identifiers(expr: &Expr, names: &mut HashSet<String>) {
    match expr {
        Expr::Located { expr, .. } | Expr::Try(expr) => collect_identifiers(expr, names),
        Expr::Ident(name) => {
            names.insert(name.clone());
        }
        Expr::Call { callee, args } => {
            names.insert(callee.clone());
            for arg in args {
                collect_identifiers(arg, names);
            }
        }
        Expr::Binary { left, right, .. } => {
            collect_identifiers(left, names);
            collect_identifiers(right, names);
        }
        Expr::Range { start, end, .. } => {
            collect_identifiers(start, names);
            collect_identifiers(end, names);
        }
        Expr::Tuple(items) => {
            for item in items {
                collect_identifiers(item, names);
            }
        }
        Expr::Match { scrutinee, arms } => {
            collect_identifiers(scrutinee, names);
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    collect_identifiers(guard, names);
                }
                collect_identifiers(&arm.body, names);
            }
        }
        Expr::Closure { params, body, .. } => {
            collect_identifiers(body, names);
            for param in params {
                names.remove(&param.name);
            }
        }
        Expr::Int(_) | Expr::Str(_) => {}
    }
}
