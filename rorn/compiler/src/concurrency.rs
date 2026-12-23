use crate::ast::{Expr, Program, Stmt};
use crate::resolve::Diagnostic;
use std::collections::{HashMap, HashSet};

pub fn check_program(program: &Program) -> Result<(), Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    for statement in &program.statements {
        if let Stmt::FnDecl { name, body, .. } = statement {
            let mut checker = Checker {
                function: name,
                tasks: HashMap::new(),
                non_send: HashSet::new(),
                diagnostics: Vec::new(),
            };
            checker.check_scope(body);
            diagnostics.extend(checker.diagnostics);
        }
    }
    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(diagnostics)
    }
}

struct Checker<'a> {
    function: &'a str,
    tasks: HashMap<String, (usize, usize)>,
    non_send: HashSet<String>,
    diagnostics: Vec<Diagnostic>,
}

impl Checker<'_> {
    fn check_scope(&mut self, statements: &[Stmt]) {
        let task_snapshot = self.tasks.clone();
        let non_send_snapshot = self.non_send.clone();
        for statement in statements {
            self.check_statement(statement);
        }
        let escaped = self
            .tasks
            .iter()
            .filter(|(name, _)| !task_snapshot.contains_key(*name))
            .map(|(name, location)| (name.clone(), *location))
            .collect::<Vec<_>>();
        for (task, (line, col)) in escaped {
            self.diagnostics.push(Diagnostic::new(
                line,
                col,
                format!(
                    "task handle '{}' is not joined before its structured scope exits in function '{}'",
                    task, self.function
                ),
            ));
            self.tasks.remove(&task);
        }
        self.non_send = non_send_snapshot;
    }

    fn check_statement(&mut self, statement: &Stmt) {
        match statement {
            Stmt::VarDecl {
                name,
                type_name,
                value,
            } => {
                if type_name.as_deref().is_some_and(is_non_send_type) {
                    self.non_send.insert(name.clone());
                }
                if contains_call(value, "non_send") {
                    self.non_send.insert(name.clone());
                }
                if let Some((args, line, col)) = direct_call(value, "spawn") {
                    if args.len() != 1 {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            "spawn expects exactly one Send value",
                        ));
                    } else if !self.is_send(&args[0]) {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            "spawn cannot transfer a non-Send value across a task boundary",
                        ));
                    } else if self.tasks.contains_key(name) {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            format!("task handle '{}' is already active", name),
                        ));
                    } else {
                        self.tasks.insert(name.clone(), (line, col));
                    }
                } else if contains_call(value, "spawn") {
                    let (line, col) = expr_location(value);
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        "spawn result must be stored in a task handle and joined",
                    ));
                }
            }
            Stmt::Expr(expr) => self.check_expression_statement(expr),
            Stmt::Return(Some(expr)) => {
                if let Some(name) = direct_ident(expr) {
                    if self.tasks.contains_key(name) {
                        let (line, col) = expr_location(expr);
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            format!("task handle '{}' cannot escape its structured scope", name),
                        ));
                    }
                }
                self.check_untracked_spawn(expr);
                self.check_channel_send(expr);
            }
            Stmt::If {
                condition,
                then_body,
                else_body,
                ..
            } => {
                self.check_untracked_spawn(condition);
                self.check_channel_send(condition);
                self.check_branches(then_body, else_body);
            }
            Stmt::IfLet {
                value,
                then_body,
                else_body,
                ..
            } => {
                self.check_untracked_spawn(value);
                self.check_channel_send(value);
                self.check_branches(then_body, else_body);
            }
            Stmt::While {
                condition, body, ..
            } => {
                self.check_untracked_spawn(condition);
                self.check_channel_send(condition);
                let tasks_before = self.tasks.clone();
                self.check_scope(body);
                self.tasks = tasks_before;
            }
            Stmt::For {
                iterator, body, ..
            } => {
                self.check_untracked_spawn(iterator);
                self.check_channel_send(iterator);
                let tasks_before = self.tasks.clone();
                self.check_scope(body);
                self.tasks = tasks_before;
            }
            Stmt::Loop { body, .. } => {
                let tasks_before = self.tasks.clone();
                self.check_scope(body);
                self.tasks = tasks_before;
            }
            Stmt::Block { body, .. } => self.check_scope(body),
            Stmt::Break {
                value: Some(value), ..
            } => {
                self.check_untracked_spawn(value);
                self.check_channel_send(value);
            }
            Stmt::FnDecl { .. }
            | Stmt::TraitDecl { .. }
            | Stmt::ImplDecl { .. }
            | Stmt::StructDecl { .. }
            | Stmt::EnumDecl { .. }
            | Stmt::Return(None)
            | Stmt::Break { value: None, .. }
            | Stmt::Continue { .. } => {}
        }
    }

    fn check_branches(&mut self, then_body: &[Stmt], else_body: &[Stmt]) {
        let tasks_before = self.tasks.clone();
        self.check_scope(then_body);
        let then_tasks = self.tasks.clone();
        self.tasks = tasks_before.clone();
        self.check_scope(else_body);
        let else_tasks = self.tasks.clone();
        self.tasks = then_tasks.into_iter().chain(else_tasks).collect();
    }

    fn check_expression_statement(&mut self, expr: &Expr) {
        if let Some((args, line, col)) = direct_call(expr, "join") {
            if let Some(name) = args.first().and_then(direct_ident) {
                if self.tasks.remove(name).is_none() {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("join requires an active task handle, found '{}'", name),
                    ));
                }
            }
            return;
        }
        if contains_call(expr, "spawn") {
            let (line, col) = expr_location(expr);
            self.diagnostics.push(Diagnostic::new(
                line,
                col,
                "spawn result must be stored in a task handle and joined",
            ));
        }
        self.check_channel_send(expr);
    }

    fn check_untracked_spawn(&mut self, expr: &Expr) {
        if contains_call(expr, "spawn") {
            let (line, col) = expr_location(expr);
            self.diagnostics.push(Diagnostic::new(
                line,
                col,
                "spawn result must be stored in a task handle and joined",
            ));
        }
    }

    fn check_channel_send(&mut self, expr: &Expr) {
        let Some((args, line, col)) = direct_call(expr, "send") else {
            return;
        };
        if args.len() >= 2 && !self.is_send(&args[1]) {
            self.diagnostics.push(Diagnostic::new(
                line,
                col,
                "channel send requires a Send value",
            ));
        }
    }

    fn is_send(&self, expr: &Expr) -> bool {
        if contains_call(expr, "non_send") {
            return false;
        }
        if let Some(name) = direct_ident(expr) {
            return !self.non_send.contains(name);
        }
        match expr {
            Expr::Located { expr, .. } | Expr::Try(expr) => self.is_send(expr),
            Expr::Closure { body, .. } => {
                let mut identifiers = HashSet::new();
                collect_identifiers(body, &mut identifiers);
                !identifiers.iter().any(|name| self.non_send.contains(name))
            }
            Expr::Tuple(items) => items.iter().all(|item| self.is_send(item)),
            _ => true,
        }
    }
}

fn is_non_send_type(type_name: &str) -> bool {
    ["Rc<", "Cell<", "NonSend", "*const", "*mut"]
        .iter()
        .any(|marker| type_name.contains(marker))
}

fn direct_call<'a>(expr: &'a Expr, expected: &str) -> Option<(&'a [Expr], usize, usize)> {
    match expr {
        Expr::Located { line, col, expr } => match expr.as_ref() {
            Expr::Call { callee, args } if callee == expected => Some((args, *line, *col)),
            _ => direct_call(expr, expected),
        },
        Expr::Call { callee, args } if callee == expected => Some((args, 1, 1)),
        _ => None,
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

fn contains_call(expr: &Expr, expected: &str) -> bool {
    match expr {
        Expr::Located { expr, .. } | Expr::Try(expr) => contains_call(expr, expected),
        Expr::Call { callee, args } => {
            callee == expected || args.iter().any(|arg| contains_call(arg, expected))
        }
        Expr::Binary { left, right, .. } => {
            contains_call(left, expected) || contains_call(right, expected)
        }
        Expr::Range { start, end, .. } => {
            contains_call(start, expected) || contains_call(end, expected)
        }
        Expr::Tuple(items) => items.iter().any(|item| contains_call(item, expected)),
        Expr::Match { scrutinee, arms } => {
            contains_call(scrutinee, expected)
                || arms.iter().any(|arm| {
                    arm.guard
                        .as_ref()
                        .is_some_and(|guard| contains_call(guard, expected))
                        || contains_call(&arm.body, expected)
                })
        }
        Expr::Closure { body, .. } => contains_call(body, expected),
        Expr::Int(_) | Expr::Str(_) | Expr::Ident(_) => false,
    }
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
