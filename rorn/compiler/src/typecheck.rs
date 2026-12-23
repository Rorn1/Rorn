use crate::ast::{
    BinOp, Expr, GenericParam, Program, Stmt, StructField, TraitMethod,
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
            match inner {
                Stmt::VarDecl {
                    name,
                    type_name,
                    value,
                } => {
                    let (value_line, value_col) = expr_location(value, *line, *col);
                    let value_ty = self.infer_expr(value, &mut locals, &bounds, *line, *col);
                    let var_ty = if let Some(annotation) = type_name {
                        self.resolve_type(annotation, &generic_names, *line, *col)
                            .unwrap_or_else(|| self.types.error())
                    } else {
                        value_ty
                    };
                    self.unify(var_ty, value_ty, value_line, value_col);
                    locals.insert(name.clone(), var_ty);
                }
                Stmt::Return(expr) => {
                    let (return_line, return_col) =
                        expr.as_ref().map_or((*line, *col), |expr| expr_location(expr, *line, *col));
                    let result_ty = if let Some(expr) = expr {
                        self.infer_expr(expr, &mut locals, &bounds, *line, *col)
                    } else {
                        self.types.unit()
                    };
                    self.unify(info.return_type, result_ty, return_line, return_col);
                }
                Stmt::Expr(expr) => {
                    self.infer_expr(expr, &mut locals, &bounds, *line, *col);
                }
                Stmt::FnDecl { .. } | Stmt::TraitDecl { .. } | Stmt::ImplDecl { .. }
                | Stmt::StructDecl { .. } | Stmt::EnumDecl { .. } => {}
            }
        }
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
                let trait_name = match op {
                    BinOp::Add => "Add",
                    BinOp::Sub => "Sub",
                    BinOp::Mul => "Mul",
                    BinOp::Div => "Div",
                };
                self.require_trait(left_ty, trait_name, bounds, line, col);
                left_ty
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

fn numeric_type(ty: &Type) -> bool {
    matches!(ty, Type::I32 | Type::I64 | Type::F32 | Type::F64)
}

fn builtin_numeric_trait(name: &str) -> bool {
    matches!(name, "Add" | "Sub" | "Mul" | "Div")
}