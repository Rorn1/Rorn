use crate::ast::{
    BinOp, Expr, GenericParam, MatchArm, Pattern, Program, Stmt, StructField, TraitMethod,
};
use crate::resolve::{resolve, Diagnostic};
use crate::types::{TyId, Type, TypeStore};
use std::collections::HashMap;

#[derive(Debug, Clone)]
struct FunctionInfo {
    generics: Vec<GenericParam>,
    params: Vec<TyId>,
    return_type: TyId,
}

#[derive(Debug, Clone)]
struct LoopContext {
    label: Option<String>,
    accepts_value: bool,
    is_loop: bool,
    result_type: Option<TyId>,
}

pub fn check_program(program: &Program) -> Result<(), Vec<Diagnostic>> {
    resolve(program)?;
    Checker::new(program).check()
}

struct Checker<'a> {
    program: &'a Program,
    types: TypeStore,
    functions: HashMap<String, FunctionInfo>,
    traits: HashMap<String, Vec<TraitMethod>>,
    structs: HashMap<String, (Vec<GenericParam>, Vec<StructField>)>,
    enum_variants: HashMap<String, (String, Vec<GenericParam>, Vec<String>)>,
    implementations: Vec<(String, String, usize, usize)>,
    substitutions: HashMap<u32, TyId>,
    next_infer: u32,
    next_closure: usize,
    current_function: String,
    loop_stack: Vec<LoopContext>,
    diagnostics: Vec<Diagnostic>,
    current_return: Option<TyId>,
}

impl<'a> Checker<'a> {
    fn new(program: &'a Program) -> Self {
        Self {
            program,
            types: TypeStore::default(),
            functions: HashMap::new(),
            traits: HashMap::new(),
            structs: HashMap::new(),
            enum_variants: HashMap::new(),
            implementations: Vec::new(),
            substitutions: HashMap::new(),
            next_infer: 0,
            next_closure: 0,
            current_function: String::new(),
            loop_stack: Vec::new(),
            diagnostics: Vec::new(),
            current_return: None,
        }
    }

    fn check(mut self) -> Result<(), Vec<Diagnostic>> {
        self.collect_type_definitions();
        self.collect_traits_and_impls();
        self.collect_functions();
        self.validate_implementations();

        for stmt in &self.program.statements {
            match stmt {
                Stmt::FnDecl { .. } => self.check_function(stmt),
                Stmt::ImplDecl { methods, .. } => {
                    for method in methods {
                        self.check_function(method);
                    }
                }
                Stmt::VarDecl { name, type_name, value } => {
                    let mut locals = HashMap::new();
                    let inferred = self.infer_expr(value, &mut locals, &[], 1, 1);
                    if let Some(annotation) = type_name {
                        if let Some(expected) = self.resolve_type(annotation, &[], 1, 1) {
                            self.unify(expected, inferred, 1, 1);
                        }
                    }
                    let _ = name;
                }
                Stmt::Expr(expr) => {
                    self.infer_expr(expr, &mut HashMap::new(), &[], 1, 1);
                }
                _ => {}
            }
        }

        if self.diagnostics.is_empty() {
            Ok(())
        } else {
            Err(self.diagnostics)
        }
    }

    fn collect_type_definitions(&mut self) {
        for stmt in &self.program.statements {
            match stmt {
                Stmt::StructDecl {
                    name, generics, ..
                } => {
                    self.types
                        .register_struct_with_arity(name, generics.len());
                }
                Stmt::EnumDecl {
                    name, generics, ..
                } => {
                    self.types.register_enum_with_arity(name, generics.len());
                }
                _ => {}
            }
        }
        for stmt in &self.program.statements {
            match stmt {
                Stmt::StructDecl {
                    name,
                    generics,
                    fields,
                    line,
                    col,
                } => {
                    if matches!(name.as_str(), "Option" | "Result") {
                        self.diagnostics.push(Diagnostic::new(
                            *line,
                            *col,
                            format!("'{}' is a reserved built-in enum name", name),
                        ));
                    }
                    let generic_names = generic_names(generics);
                    self.structs
                        .insert(name.clone(), (generics.clone(), fields.clone()));
                    check_duplicate_generics(generics, *line, *col, &mut self.diagnostics);
                    let mut field_names = std::collections::HashSet::new();
                    for field in fields {
                        if !field_names.insert(&field.name) {
                            self.diagnostics.push(Diagnostic::new(
                                *line,
                                *col,
                                format!("duplicate field '{}' in struct '{}'", field.name, name),
                            ));
                        }
                        self.resolve_type(&field.type_name, &generic_names, *line, *col);
                    }
                }
                Stmt::EnumDecl {
                    name,
                    generics,
                    variants,
                    line,
                    col,
                } => {
                    if matches!(name.as_str(), "Option" | "Result") {
                        self.diagnostics.push(Diagnostic::new(
                            *line,
                            *col,
                            format!("'{}' is a reserved built-in enum name", name),
                        ));
                    }
                    let generic_names = generic_names(generics);
                    check_duplicate_generics(generics, *line, *col, &mut self.diagnostics);
                    let mut variant_names = std::collections::HashSet::new();
                    for variant in variants {
                        if !variant_names.insert(&variant.name) {
                            self.diagnostics.push(Diagnostic::new(
                                *line,
                                *col,
                                format!(
                                    "duplicate variant '{}' in enum '{}'",
                                    variant.name, name
                                ),
                            ));
                        }
                        for field_type in &variant.fields {
                            self.resolve_type(field_type, &generic_names, *line, *col);
                        }
                        if self
                            .enum_variants
                            .insert(
                                variant.name.clone(),
                                (
                                    name.clone(),
                                    generics.clone(),
                                    variant.fields.clone(),
                                ),
                            )
                            .is_some()
                        {
                            self.diagnostics.push(Diagnostic::new(
                                *line,
                                *col,
                                format!(
                                    "enum variant '{}' is declared by multiple enums",
                                    variant.name
                                ),
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn collect_traits_and_impls(&mut self) {
        for stmt in &self.program.statements {
            match stmt {
                Stmt::TraitDecl {
                    name,
                    methods,
                    line,
                    col,
                } => {
                    self.traits.insert(name.clone(), methods.clone());
                    for method in methods {
                        for param in &method.params {
                            if let Some(type_name) = &param.type_name {
                                self.resolve_type(type_name, &[], *line, *col);
                            }
                        }
                        if let Some(return_type) = &method.return_type {
                            self.resolve_type(return_type, &[], *line, *col);
                        }
                    }
                }
                Stmt::ImplDecl {
                    trait_name,
                    type_name,
                    line,
                    col,
                    ..
                } => {
                    if self.implementations.iter().any(
                        |(known_trait, known_type, _, _)| {
                            known_trait == trait_name && known_type == type_name
                        },
                    ) {
                        self.diagnostics.push(Diagnostic::new(
                            *line,
                            *col,
                            format!(
                                "duplicate implementation of trait '{}' for '{}'",
                                trait_name, type_name
                            ),
                        ));
                    } else {
                        self.implementations.push((
                            trait_name.clone(),
                            type_name.clone(),
                            *line,
                            *col,
                        ));
                    }
                }
                _ => {}
            }
        }
    }

    fn collect_functions(&mut self) {
        let declarations: Vec<&Stmt> = self
            .program
            .statements
            .iter()
            .flat_map(|stmt| match stmt {
                Stmt::FnDecl { .. } => vec![stmt],
                Stmt::ImplDecl { methods, .. } => methods.iter().collect(),
                _ => Vec::new(),
            })
            .collect();

        for stmt in declarations {
            if let Stmt::FnDecl {
                name,
                generics,
                params,
                return_type,
                line,
                col,
                ..
            } = stmt
            {
                check_duplicate_generics(generics, *line, *col, &mut self.diagnostics);
                for generic in generics {
                    for bound in &generic.bounds {
                        if !self.traits.contains_key(bound) && !builtin_numeric_trait(bound) {
                            self.diagnostics.push(Diagnostic::new(
                                *line,
                                *col,
                                format!("generic bound refers to undefined trait '{}'", bound),
                            ));
                        }
                    }
                }
                let generic_names = generics
                    .iter()
                    .map(|generic| generic.name.clone())
                    .collect::<Vec<_>>();
                let param_types = params
                    .iter()
                    .map(|param| {
                        param
                            .type_name
                            .as_deref()
                            .and_then(|type_name| self.resolve_type(type_name, &generic_names, *line, *col))
                            .unwrap_or_else(|| self.fresh_var())
                    })
                    .collect::<Vec<_>>();
                let result = return_type
                    .as_deref()
                    .and_then(|type_name| self.resolve_type(type_name, &generic_names, *line, *col))
                    .unwrap_or_else(|| self.fresh_var());
                self.functions.insert(
                    name.clone(),
                    FunctionInfo {
                        generics: generics.clone(),
                        params: param_types,
                        return_type: result,
                    },
                );
            }
        }
    }

    fn validate_implementations(&mut self) {
        let impls = self.implementations.clone();
        for (trait_name, type_name, line, col) in impls {
            let Some(methods) = self.traits.get(&trait_name).cloned() else {
                self.diagnostics.push(Diagnostic::new(
                    line,
                    col,
                    format!("implementation refers to undefined trait '{}'", trait_name),
                ));
                continue;
            };
            if self.resolve_type(&type_name, &[], line, col).is_none() {
                continue;
            }
            let impl_methods = self.program.statements.iter().find_map(|stmt| match stmt {
                Stmt::ImplDecl {
                    trait_name: candidate_trait,
                    type_name: candidate_type,
                    methods,
                    ..
                } if candidate_trait == &trait_name && candidate_type == &type_name => {
                    Some(methods)
                }
                _ => None,
            });
            let Some(impl_methods) = impl_methods else {
                continue;
            };
            for required in methods {
                let implementation = impl_methods.iter().find_map(|method| match method {
                    Stmt::FnDecl { name, params, return_type, .. } if name == &required.name => {
                        Some((params, return_type))
                    }
                    _ => None,
                });
                let Some((params, return_type)) = implementation else {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!(
                            "impl {} for {} is missing method '{}'",
                            trait_name, type_name, required.name
                        ),
                    ));
                    continue;
                };
                if params.len() != required.params.len() {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!(
                            "method '{}': expected {} parameters, found {}",
                            required.name,
                            required.params.len(),
                            params.len()
                        ),
                    ));
                    continue;
                }
                if return_type != &required.return_type {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("method '{}' return type does not match trait", required.name),
                    ));
                }
                for (expected, actual) in required.params.iter().zip(params) {
                    if expected.name != "self" && expected.type_name != actual.type_name {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            format!("method '{}' parameter type does not match trait", required.name),
                        ));
                        break;
                    }
                }
            }
        }
    }

    fn check_function(&mut self, stmt: &Stmt) {
        let Stmt::FnDecl {
            name,
            generics,
            params,
            body,
            line,
            col,
            ..
        } = stmt
        else {
            return;
        };
        let info = self.functions.get(name).cloned();
        let Some(info) = info else {
            return;
        };
        self.current_function = name.clone();
        self.next_closure = 0;
        self.current_return = Some(info.return_type);
        let mut locals = HashMap::new();
        for (param, ty) in params.iter().zip(info.params.iter()) {
            locals.insert(param.name.clone(), *ty);
        }
        let generic_names = generics
            .iter()
            .map(|generic| generic.name.clone())
            .collect::<Vec<_>>();
        let bounds = generic_bounds(generics);
        for inner in body {
            self.check_stmt(inner, &mut locals, &bounds, &generic_names, *line, *col);
        }
    }

    fn check_stmt(
        &mut self,
        stmt: &Stmt,
        locals: &mut HashMap<String, TyId>,
        bounds: &[Vec<String>],
        generic_names: &[String],
        line: usize,
        col: usize,
    ) {
        match stmt {
            Stmt::VarDecl {
                name,
                type_name,
                value,
            } => {
                let (value_line, value_col) = expr_location(value, line, col);
                let value_ty = self.infer_expr(value, locals, bounds, line, col);
                let var_ty = type_name
                    .as_deref()
                    .and_then(|annotation| self.resolve_type(annotation, generic_names, line, col))
                    .unwrap_or(value_ty);
                self.unify(var_ty, value_ty, value_line, value_col);
                locals.insert(name.clone(), var_ty);
            }
            Stmt::Return(expr) => {
                let (return_line, return_col) =
                    expr.as_ref().map_or((line, col), |expr| expr_location(expr, line, col));
                let result_ty = if let Some(expr) = expr {
                    self.infer_expr(expr, locals, bounds, line, col)
                } else {
                    self.types.unit()
                };
                if self.contains_closure_type(result_ty) {
                    self.diagnostics.push(Diagnostic::new(
                        return_line,
                        return_col,
                        "returning a closure is not supported because captures must not outlive their scope",
                    ));
                }
                if let Some(expected) = self.current_return {
                    self.unify(expected, result_ty, return_line, return_col);
                }
            }
            Stmt::Expr(expr) => {
                self.infer_expr(expr, locals, bounds, line, col);
            }
            Stmt::If {
                condition,
                then_body,
                else_body,
                ..
            } => {
                let condition_ty = self.infer_expr(condition, locals, bounds, line, col);
                let bool_ty = self.types.intern(Type::Bool);
                self.unify(condition_ty, bool_ty, line, col);
                self.check_scoped_stmts(then_body, locals, bounds, generic_names, line, col);
                self.check_scoped_stmts(else_body, locals, bounds, generic_names, line, col);
            }
            Stmt::IfLet {
                pattern,
                value,
                then_body,
                else_body,
                ..
            } => {
                let value_ty = self.infer_expr(value, locals, bounds, line, col);
                let mut branch = locals.clone();
                self.check_pattern(pattern, value_ty, &mut branch, line, col);
                self.check_scoped_stmts(then_body, &branch, bounds, generic_names, line, col);
                self.check_scoped_stmts(else_body, locals, bounds, generic_names, line, col);
            }
            Stmt::While {
                label,
                condition,
                body,
                ..
            } => {
                let condition_ty = self.infer_expr(condition, locals, bounds, line, col);
                let bool_ty = self.types.intern(Type::Bool);
                self.unify(condition_ty, bool_ty, line, col);
                self.loop_stack.push(LoopContext {
                    label: label.clone(),
                    accepts_value: false,
                    is_loop: true,
                    result_type: None,
                });
                self.check_scoped_stmts(body, locals, bounds, generic_names, line, col);
                self.loop_stack.pop();
            }
            Stmt::Loop { label, body, .. } => {
                self.loop_stack.push(LoopContext {
                    label: label.clone(),
                    accepts_value: true,
                    is_loop: true,
                    result_type: None,
                });
                self.check_scoped_stmts(body, locals, bounds, generic_names, line, col);
                self.loop_stack.pop();
            }
            Stmt::For {
                label,
                binding,
                iterator,
                body,
                ..
            } => {
                let iterator_ty = self.infer_expr(iterator, locals, bounds, line, col);
                let element_ty = match unlocated_expr(iterator) {
                    Expr::Range { start, end, .. } => {
                        let start_ty = self.infer_expr(start, locals, bounds, line, col);
                        let end_ty = self.infer_expr(end, locals, bounds, line, col);
                        let int_ty = self.types.intern(Type::I64);
                        self.unify(start_ty, int_ty, line, col);
                        self.unify(end_ty, int_ty, line, col);
                        self.types.intern(Type::I64)
                    }
                    _ => {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            "for loops currently require an integer range iterator",
                        ));
                        iterator_ty
                    }
                };
                let mut loop_locals = locals.clone();
                loop_locals.insert(binding.clone(), element_ty);
                self.loop_stack.push(LoopContext {
                    label: label.clone(),
                    accepts_value: false,
                    is_loop: true,
                    result_type: None,
                });
                self.check_scoped_stmts(body, &loop_locals, bounds, generic_names, line, col);
                self.loop_stack.pop();
            }
            Stmt::Break {
                label, value, line, col,
            } => {
                let target = self.break_target(label.as_deref());
                if let Some(index) = target {
                    if let Some(value) = value {
                        let value_ty = self.infer_expr(value, locals, bounds, *line, *col);
                        if !self.loop_stack[index].accepts_value {
                            self.diagnostics.push(Diagnostic::new(
                                *line,
                                *col,
                                "this loop does not accept a break value",
                            ));
                        } else if let Some(expected) = self.loop_stack[index].result_type {
                            self.unify(expected, value_ty, *line, *col);
                        } else {
                            self.loop_stack[index].result_type = Some(value_ty);
                        }
                    }
                } else {
                    self.diagnostics.push(Diagnostic::new(
                        *line,
                        *col,
                        "break is not inside a matching loop or labeled block",
                    ));
                }
            }
            Stmt::Continue { label, line, col } => {
                if self.continue_target(label.as_deref()).is_none() {
                    self.diagnostics.push(Diagnostic::new(
                        *line,
                        *col,
                        "continue is not inside a matching loop",
                    ));
                }
            }
            Stmt::Block {
                label,
                body,
                line,
                col,
            } => {
                if let Some(label) = label {
                    self.loop_stack.push(LoopContext {
                        label: Some(label.clone()),
                        accepts_value: true,
                        is_loop: false,
                        result_type: None,
                    });
                }
                self.check_scoped_stmts(body, locals, bounds, generic_names, *line, *col);
                if label.is_some() {
                    self.loop_stack.pop();
                }
            }
            Stmt::FnDecl { .. }
            | Stmt::TraitDecl { .. }
            | Stmt::ImplDecl { .. }
            | Stmt::StructDecl { .. }
            | Stmt::EnumDecl { .. } => {}
        }
    }

    fn check_scoped_stmts(
        &mut self,
        stmts: &[Stmt],
        locals: &HashMap<String, TyId>,
        bounds: &[Vec<String>],
        generic_names: &[String],
        line: usize,
        col: usize,
    ) {
        let mut scoped = locals.clone();
        for stmt in stmts {
            self.check_stmt(stmt, &mut scoped, bounds, generic_names, line, col);
        }
    }

    fn break_target(&self, label: Option<&str>) -> Option<usize> {
        self.loop_stack.iter().rposition(|context| match label {
            Some(label) => context.label.as_deref() == Some(label),
            None => context.is_loop,
        })
    }

    fn continue_target(&self, label: Option<&str>) -> Option<usize> {
        self.loop_stack.iter().rposition(|context| {
            context.is_loop
                && label.map_or(true, |label| context.label.as_deref() == Some(label))
        })
    }

    fn infer_expr(
        &mut self,
        expr: &Expr,
        locals: &mut HashMap<String, TyId>,
        bounds: &[Vec<String>],
        line: usize,
        col: usize,
    ) -> TyId {
        match expr {
            Expr::Located {
                line: expr_line,
                col: expr_col,
                expr,
            } => self.infer_expr(expr, locals, bounds, *expr_line, *expr_col),
            Expr::Int(_) => self.types.intern(Type::I64),
            Expr::Str(_) => self.types.intern(Type::Str),
            Expr::Ident(name) if name == "true" || name == "false" => {
                self.types.intern(Type::Bool)
            }
            Expr::Ident(name) => match locals.get(name) {
                Some(ty) => *ty,
                None => {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("undefined identifier '{}'", name),
                    ));
                    self.types.error()
                }
            },
            Expr::Binary { left, op, right } => {
                let left_ty = self.infer_expr(left, locals, bounds, line, col);
                let right_ty = self.infer_expr(right, locals, bounds, line, col);
                self.unify(left_ty, right_ty, line, col);
                match op {
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => {
                        let trait_name = match op {
                            BinOp::Add => "Add",
                            BinOp::Sub => "Sub",
                            BinOp::Mul => "Mul",
                            BinOp::Div => "Div",
                            _ => unreachable!(),
                        };
                        self.require_trait(left_ty, trait_name, bounds, line, col);
                        left_ty
                    }
                    BinOp::And | BinOp::Or => {
                        let bool_ty = self.types.intern(Type::Bool);
                        self.unify(left_ty, bool_ty, line, col);
                        bool_ty
                    }
                    BinOp::Eq | BinOp::NotEq => self.types.intern(Type::Bool),
                    BinOp::Less | BinOp::LessEq | BinOp::Greater | BinOp::GreaterEq => {
                        self.require_trait(left_ty, "Ord", bounds, line, col);
                        self.types.intern(Type::Bool)
                    }
                }
            }
            Expr::Range { start, end, .. } => {
                let start_ty = self.infer_expr(start, locals, bounds, line, col);
                let end_ty = self.infer_expr(end, locals, bounds, line, col);
                self.unify(start_ty, end_ty, line, col);
                let int_ty = self.types.intern(Type::I64);
                self.unify(start_ty, int_ty, line, col);
                int_ty
            }
            Expr::Tuple(items) => {
                let item_types = items
                    .iter()
                    .map(|item| self.infer_expr(item, locals, bounds, line, col))
                    .collect();
                self.types.intern(Type::Tuple(item_types))
            }
            Expr::Match { scrutinee, arms } => {
                self.check_match_expr(scrutinee, arms, locals, bounds, line, col)
            }
            Expr::Closure {
                params,
                body,
                move_capture,
            } => {
                let mut closure_locals = locals.clone();
                let param_types = params
                    .iter()
                    .map(|param| {
                        let ty = param
                            .type_name
                            .as_deref()
                            .and_then(|type_name| self.resolve_type(type_name, &[], line, col))
                            .unwrap_or_else(|| self.fresh_var());
                        closure_locals.insert(param.name.clone(), ty);
                        ty
                    })
                    .collect::<Vec<_>>();
                let closure_index = self.next_closure;
                self.next_closure += 1;
                let mode = if *move_capture {
                    crate::closures::CaptureMode::Move
                } else {
                    crate::closures::CaptureMode::ByReference
                };
                let _closure = crate::closures::analyze_closure_with_mode(
                    &self.current_function,
                    closure_index,
                    params,
                    body,
                    &closure_locals,
                    mode,
                );
                let return_ty = self.infer_expr(body, &mut closure_locals, bounds, line, col);
                self.types.intern(Type::Fn(param_types, return_ty))
            }
            Expr::Try(inner) => {
                let result_type = self.infer_expr(inner, locals, bounds, line, col);
                let Type::Enum(def_id, args) = self.types.get(result_type).clone() else {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        "the '?' operator requires an Option<T> or Result<T, E> value",
                    ));
                    return self.types.error();
                };
                let enum_name = self.types.name_of(def_id);
                let is_option = enum_name == Some("Option") && args.len() == 1;
                let is_result = enum_name == Some("Result") && args.len() == 2;
                if !is_option && !is_result {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        "the '?' operator requires an Option<T> or Result<T, E> value",
                    ));
                    return self.types.error();
                }
                if let Some(return_ty) = self.current_return {
                    let return_ty = self.resolve_ty(return_ty);
                    match self.types.get(return_ty).clone() {
                        Type::Enum(return_def, return_args)
                            if return_def == def_id && return_args.len() == args.len() =>
                        {
                            let propagated = if is_result { args[1] } else { args[0] };
                            let destination = if is_result { return_args[1] } else { return_args[0] };
                            self.unify(propagated, destination, line, col);
                        }
                        _ => self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            "the '?' operator's enclosing function must return the same enum type",
                        )),
                    }
                } else {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        "the '?' operator can only be used inside a function",
                    ));
                }
                args[0]
            }
            Expr::Call { callee, args } => {
                let arg_types = args
                    .iter()
                    .map(|arg| self.infer_expr(arg, locals, bounds, line, col))
                    .collect::<Vec<_>>();
                match callee.as_str() {
                    "print" => return self.types.unit(),
                    "move_value" | "borrow" | "borrow_mut" | "non_send" | "arena_scope"
                        if arg_types.len() == 1 =>
                    {
                        return arg_types[0];
                    }
                    "drop" | "join" | "close" if arg_types.len() == 1 => {
                        return self.types.unit();
                    }
                    "spawn" if arg_types.len() == 1 => return arg_types[0],
                    "channel" if arg_types.len() == 1 => {
                        return self.types.intern(Type::I64);
                    }
                    "send" if arg_types.len() == 2 => return self.types.unit(),
                    "recv" if arg_types.len() == 1 => {
                        return self.types.intern(Type::I64);
                    }
                    "move_value" | "borrow" | "borrow_mut" | "non_send" | "arena_scope"
                    | "drop" | "join" | "close" | "spawn" | "channel" | "send" | "recv" => {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            format!(
                                "incorrect number of arguments for built-in '{}'",
                                callee
                            ),
                        ));
                        return self.types.error();
                    }
                    "Some" if arg_types.len() == 1 => {
                        return self.types.enum_type("Option", vec![arg_types[0]]).unwrap();
                    }
                    "None" if arg_types.is_empty() => {
                        let inner = self.fresh_var();
                        return self.types.enum_type("Option", vec![inner]).unwrap();
                    }
                    "Ok" if arg_types.len() == 1 => {
                        let error = self.fresh_var();
                        return self
                            .types
                            .enum_type("Result", vec![arg_types[0], error])
                            .unwrap();
                    }
                    "Err" if arg_types.len() == 1 => {
                        let success = self.fresh_var();
                        return self
                            .types
                            .enum_type("Result", vec![success, arg_types[0]])
                            .unwrap();
                    }
                    "Some" | "None" | "Ok" | "Err" => {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            format!("incorrect number of arguments for '{}'", callee),
                        ));
                        return self.types.error();
                    }
                    _ => {}
                }
                if let Some(callee_ty) = locals.get(callee).copied() {
                    let callee_ty = self.resolve_ty(callee_ty);
                    if let Type::Fn(params, result) = self.types.get(callee_ty).clone() {
                        if params.len() != arg_types.len() {
                            self.diagnostics.push(Diagnostic::new(
                                line,
                                col,
                                format!(
                                    "closure '{}' expects {} arguments, found {}",
                                    callee,
                                    params.len(),
                                    arg_types.len()
                                ),
                            ));
                            return self.types.error();
                        }
                        for (expected, actual) in params.into_iter().zip(arg_types) {
                            self.unify(expected, actual, line, col);
                        }
                        return result;
                    }
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("value '{}' is not callable", callee),
                    ));
                    return self.types.error();
                }
                if let Some((generics, fields)) = self.structs.get(callee).cloned() {
                    if fields.len() != arg_types.len() {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            format!(
                                "struct constructor '{}' expects {} arguments, found {}",
                                callee,
                                fields.len(),
                                arg_types.len()
                            ),
                        ));
                        return self.types.error();
                    }
                    let names = generic_names(&generics);
                    let substitutions = self.fresh_generic_substitutions(&generics);
                    for (field, arg_ty) in fields.iter().zip(arg_types.iter().copied()) {
                        if let Some(field_ty) =
                            self.resolve_type(&field.type_name, &names, line, col)
                        {
                            let field_ty = self.instantiate(field_ty, &substitutions);
                            self.unify(field_ty, arg_ty, line, col);
                        }
                    }
                    let Some(def_id) = self.types.definition_id(callee) else {
                        return self.types.error();
                    };
                    let type_args = (0..generics.len())
                        .filter_map(|index| substitutions.get(&(index as u32)).copied())
                        .collect();
                    return self.types.intern(Type::Struct(def_id, type_args));
                }
                if let Some((enum_name, generics, fields)) =
                    self.enum_variants.get(callee).cloned()
                {
                    if fields.len() != arg_types.len() {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            format!(
                                "enum variant '{}' expects {} arguments, found {}",
                                callee,
                                fields.len(),
                                arg_types.len()
                            ),
                        ));
                        return self.types.error();
                    }
                    let names = generic_names(&generics);
                    let substitutions = self.fresh_generic_substitutions(&generics);
                    for (field_type, arg_ty) in fields.iter().zip(arg_types.iter().copied()) {
                        if let Some(field_ty) =
                            self.resolve_type(field_type, &names, line, col)
                        {
                            let field_ty = self.instantiate(field_ty, &substitutions);
                            self.unify(field_ty, arg_ty, line, col);
                        }
                    }
                    let Some(def_id) = self.types.definition_id(&enum_name) else {
                        return self.types.error();
                    };
                    let type_args = (0..generics.len())
                        .filter_map(|index| substitutions.get(&(index as u32)).copied())
                        .collect();
                    return self.types.intern(Type::Enum(def_id, type_args));
                }
                let Some(function) = self.functions.get(callee).cloned() else {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("undefined function '{}'", callee),
                    ));
                    return self.types.error();
                };
                if function.params.len() != arg_types.len() {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!(
                            "function '{}' expects {} arguments, found {}",
                            callee,
                            function.params.len(),
                            arg_types.len()
                        ),
                    ));
                    return self.types.error();
                }
                let generic_substitutions =
                    self.fresh_generic_substitutions(&function.generics);
                for (param_ty, arg_ty) in function.params.iter().zip(arg_types) {
                    let instantiated = self.instantiate(*param_ty, &generic_substitutions);
                    self.unify(instantiated, arg_ty, line, col);
                }
                for (index, generic) in function.generics.iter().enumerate() {
                    if let Some(actual) = generic_substitutions.get(&(index as u32)).copied() {
                        for bound in &generic.bounds {
                            self.require_trait(actual, bound, bounds, line, col);
                        }
                    }
                }
                self.instantiate(function.return_type, &generic_substitutions)
            }
        }
    }

    fn check_match_expr(
        &mut self,
        scrutinee: &Expr,
        arms: &[MatchArm],
        locals: &mut HashMap<String, TyId>,
        bounds: &[Vec<String>],
        line: usize,
        col: usize,
    ) -> TyId {
        let scrutinee_ty = self.infer_expr(scrutinee, locals, bounds, line, col);
        let variants = self.variant_names(scrutinee_ty);
        let resolved_scrutinee = self.resolve_ty(scrutinee_ty);
        let type_name = self.types.display(resolved_scrutinee);
        let (pattern_diagnostics, exhaustive) =
            crate::patterns::check_match(&variants, arms);
        for diagnostic in pattern_diagnostics {
            let arm = &arms[diagnostic.arm_index];
            self.diagnostics.push(Diagnostic::new(
                arm.line,
                arm.col,
                diagnostic.message,
            ));
        }
        if !exhaustive {
            let (arm_line, arm_col) = arms.last().map_or((line, col), |arm| (arm.line, arm.col));
            self.diagnostics.push(Diagnostic::new(
                arm_line,
                arm_col,
                format!("non-exhaustive match for '{}'", type_name),
            ));
        }

        let result_ty = self.fresh_var();
        for arm in arms {
            let mut arm_locals = locals.clone();
            self.check_pattern(&arm.pattern, scrutinee_ty, &mut arm_locals, arm.line, arm.col);
            if let Some(guard) = &arm.guard {
                let guard_ty = self.infer_expr(guard, &mut arm_locals, bounds, arm.line, arm.col);
                let bool_ty = self.types.intern(Type::Bool);
                self.unify(guard_ty, bool_ty, arm.line, arm.col);
            }
            let body_ty = self.infer_expr(&arm.body, &mut arm_locals, bounds, arm.line, arm.col);
            self.unify(result_ty, body_ty, arm.line, arm.col);
        }
        result_ty
    }

    fn variant_names(&self, ty: TyId) -> Vec<String> {
        let Type::Enum(def_id, _) = self.types.get(ty) else {
            return Vec::new();
        };
        let Some(enum_name) = self.types.name_of(*def_id) else {
            return Vec::new();
        };
        match enum_name {
            "Option" => vec!["Some".into(), "None".into()],
            "Result" => vec!["Ok".into(), "Err".into()],
            name => self
                .program
                .statements
                .iter()
                .find_map(|stmt| match stmt {
                    Stmt::EnumDecl {
                        name: declared,
                        variants,
                        ..
                    } if declared == name => {
                        Some(variants.iter().map(|variant| variant.name.clone()).collect())
                    }

                    _ => None,
                })
                .unwrap_or_default(),
        }
    }

    fn contains_closure_type(&mut self, ty: TyId) -> bool {
        let resolved = self.resolve_ty(ty);
        match self.types.get(resolved).clone() {
            Type::Fn(_, _) => true,
            Type::Enum(_, args) | Type::Struct(_, args) | Type::Tuple(args) => args
                .into_iter()
                .any(|arg| self.contains_closure_type(arg)),
            _ => false,
        }
    }

    fn check_pattern(
        &mut self,
        pattern: &Pattern,
        expected: TyId,
        locals: &mut HashMap<String, TyId>,
        line: usize,
        col: usize,
    ) {
        match pattern {
            Pattern::Wildcard => {}
            Pattern::Binding(name) => {
                locals.insert(name.clone(), expected);
            }
            Pattern::Int(_) => {
                let int_ty = self.types.intern(Type::I64);
                self.unify(expected, int_ty, line, col);
            }
            Pattern::Str(_) => {
                let str_ty = self.types.intern(Type::Str);
                self.unify(expected, str_ty, line, col);
            }
            Pattern::Bool(_) => {
                let bool_ty = self.types.intern(Type::Bool);
                self.unify(expected, bool_ty, line, col);
            }
            Pattern::Range { .. } => {
                let int_ty = self.types.intern(Type::I64);
                self.unify(expected, int_ty, line, col);
            }
            Pattern::Or(patterns) => {
                let mut first_bindings: Option<HashMap<String, TyId>> = None;
                for pattern in patterns {
                    let mut alternative = locals.clone();
                    self.check_pattern(pattern, expected, &mut alternative, line, col);
                    let names = alternative
                        .iter()
                        .filter(|(name, _)| !locals.contains_key(*name))
                        .map(|(name, ty)| (name.clone(), *ty))
                        .collect::<HashMap<_, _>>();
                    if let Some(previous) = &mut first_bindings {
                        if previous.keys().collect::<std::collections::HashSet<_>>()
                            != names.keys().collect::<std::collections::HashSet<_>>()
                        {
                            self.diagnostics.push(Diagnostic::new(
                                line,
                                col,
                                "all alternatives in an or-pattern must bind the same names",
                            ));
                        } else {
                            for (name, ty) in &names {
                                if let Some(expected_ty) = previous.get(name).copied() {
                                    self.unify(expected_ty, *ty, line, col);
                                }
                            }
                        }
                    } else {
                        first_bindings = Some(names);
                    }
                }
                if let Some(bindings) = first_bindings {
                    locals.extend(bindings);
                }
            }
            Pattern::Variant { name, fields } => {
                let Type::Enum(def_id, type_args) = self.types.get(expected).clone() else {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("variant pattern '{}' requires an enum value", name),
                    ));
                    return;
                };
                let Some(enum_name) = self.types.name_of(def_id).map(str::to_string) else {
                    return;
                };
                let (generic_params, field_types) = match (enum_name.as_str(), name.as_str()) {
                    ("Option", "Some") => (vec![], vec!["$0".to_string()]),
                    ("Option", "None") => (vec![], vec![]),
                    ("Result", "Ok") => (vec![], vec!["$0".to_string()]),
                    ("Result", "Err") => (vec![], vec!["$1".to_string()]),
                    ("Option" | "Result", _) => {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            format!("unknown variant '{}' for {}", name, enum_name),
                        ));
                        return;
                    }
                    _ => match self.enum_variants.get(name).cloned() {
                        Some((owner, generics, field_types)) if owner == enum_name => {
                            (generics, field_types)
                        }
                        _ => {
                            self.diagnostics.push(Diagnostic::new(
                                line,
                                col,
                                format!("unknown variant '{}' for {}", name, enum_name),
                            ));
                            return;
                        }
                    },
                };
                if field_types.len() != fields.len() {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!(
                            "variant '{}' expects {} pattern fields, found {}",
                            name,
                            field_types.len(),
                            fields.len()
                        ),
                    ));
                    return;
                }
                for (index, (field_type, pattern)) in
                    field_types.iter().zip(fields).enumerate()
                {
                    let field_ty = if field_type.starts_with('$') {
                        let type_index = field_type[1..].parse::<usize>().unwrap_or(0);
                        type_args
                            .get(type_index)
                            .copied()
                            .unwrap_or_else(|| self.types.error())
                    } else {
                        let generic_names = generic_names(&generic_params);
                        let field_ty = self.resolve_type(field_type, &generic_names, line, col);
                        let substitutions = generic_params
                            .iter()
                            .enumerate()
                            .filter_map(|(index, _)| {
                                type_args.get(index).copied().map(|ty| (index as u32, ty))
                            })
                            .collect::<HashMap<_, _>>();
                        field_ty
                            .map(|ty| self.instantiate(ty, &substitutions))
                            .unwrap_or_else(|| self.types.error())
                    };
                    let _ = index;
                    self.check_pattern(pattern, field_ty, locals, line, col);
                }
            }
            Pattern::Struct { name, fields } => {
                let Some((generics, struct_fields)) = self.structs.get(name).cloned() else {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("unknown struct pattern '{}'", name),
                    ));
                    return;
                };
                let Type::Struct(def_id, type_args) = self.types.get(expected).clone() else {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("struct pattern '{}' requires a struct value", name),
                    ));
                    return;
                };
                if self.types.definition_id(name) != Some(def_id) {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("struct pattern '{}' does not match the scrutinee type", name),
                    ));
                    return;
                }
                for (field_name, pattern) in fields {
                    let Some(field) = struct_fields.iter().find(|field| &field.name == field_name)
                    else {
                        self.diagnostics.push(Diagnostic::new(
                            line,
                            col,
                            format!("unknown field '{}' in pattern for {}", field_name, name),
                        ));
                        continue;
                    };
                    let names = generic_names(&generics);
                    if let Some(field_ty) = self.resolve_type(&field.type_name, &names, line, col) {
                        let substitutions = generics
                            .iter()
                            .enumerate()
                            .filter_map(|(index, _)| {
                                type_args.get(index).copied().map(|ty| (index as u32, ty))
                            })
                            .collect::<HashMap<_, _>>();
                        let field_ty = self.instantiate(field_ty, &substitutions);
                        self.check_pattern(pattern, field_ty, locals, line, col);
                    }
                }
            }
            Pattern::Tuple(patterns) => {
                let Type::Tuple(item_types) = self.types.get(expected).clone() else {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        "tuple pattern requires a tuple value",
                    ));
                    return;
                };
                if patterns.len() != item_types.len() {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!(
                            "tuple pattern expects {} fields, found {}",
                            item_types.len(),
                            patterns.len()
                        ),
                    ));
                    return;
                }
                for (pattern, ty) in patterns.iter().zip(item_types) {
                    self.check_pattern(pattern, ty, locals, line, col);
                }
            }
        }
    }

    fn instantiate(&mut self, ty: TyId, generic_substitutions: &HashMap<u32, TyId>) -> TyId {
        match self.types.get(ty).clone() {
            Type::GenericParam(index) => generic_substitutions
                .get(&index)
                .copied()
                .unwrap_or_else(|| self.types.error()),
            Type::Struct(def, args) => {
                let args = args
                    .into_iter()
                    .map(|arg| self.instantiate(arg, generic_substitutions))
                    .collect();
                self.types.intern(Type::Struct(def, args))
            }

            Type::Enum(def, args) => {
                let args = args
                    .into_iter()
                    .map(|arg| self.instantiate(arg, generic_substitutions))
                    .collect();
                self.types.intern(Type::Enum(def, args))
            }
            Type::Tuple(items) => {
                let items = items
                    .into_iter()
                    .map(|item| self.instantiate(item, generic_substitutions))
                    .collect();
                self.types.intern(Type::Tuple(items))
            }
            other => self.types.intern(other),
        }
    }

    fn fresh_generic_substitutions(
        &mut self,
        generics: &[GenericParam],
    ) -> HashMap<u32, TyId> {
        generics
            .iter()
            .enumerate()
            .map(|(index, _)| (index as u32, self.fresh_var()))
            .collect()
    }

    fn require_trait(
        &mut self,
        ty: TyId,
        trait_name: &str,
        bounds: &[Vec<String>],
        line: usize,
        col: usize,
    ) {
        let resolved = self.resolve_ty(ty);
        match self.types.get(resolved).clone() {
            Type::InferVar(_) | Type::Error => {}
            Type::GenericParam(index) => {
                let required = bounds
                    .get(index as usize)
                    .is_some_and(|traits| traits.iter().any(|bound| bound == trait_name));
                if !required {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("generic type T{} requires trait bound '{}'", index, trait_name),
                    ));
                }
            }
            other if numeric_type(&other) && builtin_numeric_trait(trait_name) => {}
            _ => {
                let concrete = self.types.display(resolved);
                let implemented = self
                    .implementations
                    .iter()
                    .any(|(implemented_trait, target, _, _)| {
                        implemented_trait == trait_name && target == &concrete
                    });
                if !implemented {
                    self.diagnostics.push(Diagnostic::new(
                        line,
                        col,
                        format!("type '{}' does not implement trait '{}'", concrete, trait_name),
                    ));
                }
            }
        }
    }

    fn resolve_type(
        &mut self,
        type_name: &str,
        generic_names: &[String],
        line: usize,
        col: usize,
    ) -> Option<TyId> {
        match self.types.parse_name(type_name, generic_names) {
            Ok(ty) => Some(ty),
            Err(message) => {
                self.diagnostics.push(Diagnostic::new(line, col, message));
                None
            }
        }
    }

    fn fresh_var(&mut self) -> TyId {
        let id = self.next_infer;
        self.next_infer += 1;
        self.types.infer_var(id)
    }

    fn resolve_ty(&mut self, ty: TyId) -> TyId {
        match self.types.get(ty).clone() {
            Type::InferVar(index) => {
                if let Some(bound) = self.substitutions.get(&index).copied() {
                    let resolved = self.resolve_ty(bound);
                    self.substitutions.insert(index, resolved);
                    resolved
                } else {
                    ty
                }
            }
            _ => ty,
        }
    }

    fn unify(&mut self, left: TyId, right: TyId, line: usize, col: usize) {
        let left = self.resolve_ty(left);
        let right = self.resolve_ty(right);
        if left == right || matches!(self.types.get(left), Type::Error) || matches!(self.types.get(right), Type::Error) {
            return;
        }
        match (self.types.get(left).clone(), self.types.get(right).clone()) {
            (Type::InferVar(index), _) => {
                self.substitutions.insert(index, right);
            }
            (_, Type::InferVar(index)) => {
                self.substitutions.insert(index, left);
            }
            (Type::Struct(left_def, left_args), Type::Struct(right_def, right_args))
            | (Type::Enum(left_def, left_args), Type::Enum(right_def, right_args))
                if left_def == right_def && left_args.len() == right_args.len() =>
            {
                for (left_arg, right_arg) in left_args.into_iter().zip(right_args) {
                    self.unify(left_arg, right_arg, line, col);
                }
            }
            (Type::Fn(left_args, left_ret), Type::Fn(right_args, right_ret))
                if left_args.len() == right_args.len() =>
            {
                for (left_arg, right_arg) in left_args.into_iter().zip(right_args) {
                    self.unify(left_arg, right_arg, line, col);
                }
                self.unify(left_ret, right_ret, line, col);
            }
            (Type::Tuple(left_items), Type::Tuple(right_items))
                if left_items.len() == right_items.len() =>
            {
                for (left_item, right_item) in left_items.into_iter().zip(right_items) {
                    self.unify(left_item, right_item, line, col);
                }
            }
            _ => self.diagnostics.push(Diagnostic::new(
                line,
                col,
                format!(
                    "type mismatch: expected {}, found {}",
                    self.types.display(left),
                    self.types.display(right)
                ),
            )),
        }
    }
}

fn generic_bounds(generics: &[GenericParam]) -> Vec<Vec<String>> {
    generics
        .iter()
        .map(|generic| generic.bounds.clone())
        .collect()
}

fn generic_names(generics: &[GenericParam]) -> Vec<String> {
    generics
        .iter()
        .map(|generic| generic.name.clone())
        .collect()
}

fn check_duplicate_generics(
    generics: &[GenericParam],
    line: usize,
    col: usize,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut names = std::collections::HashSet::new();
    for generic in generics {
        if !names.insert(&generic.name) {
            diagnostics.push(Diagnostic::new(
                line,
                col,
                format!("duplicate generic parameter '{}'", generic.name),
            ));
        }
    }
}

fn expr_location(expr: &Expr, fallback_line: usize, fallback_col: usize) -> (usize, usize) {
    match expr {
        Expr::Located { line, col, .. } => (*line, *col),
        _ => (fallback_line, fallback_col),
    }
}

fn unlocated_expr(expr: &Expr) -> &Expr {
    match expr {
        Expr::Located { expr, .. } => unlocated_expr(expr),
        other => other,
    }
}

fn numeric_type(ty: &Type) -> bool {
    matches!(ty, Type::I32 | Type::I64 | Type::F32 | Type::F64)
}

fn builtin_numeric_trait(name: &str) -> bool {
    matches!(name, "Add" | "Sub" | "Mul" | "Div" | "Ord")
}