use crate::ast::{Expr, Program, Stmt};
use std::collections::{BTreeMap, HashMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonoKind {
    Function,
    Struct,
    Enum,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MonoInstance {
    pub kind: MonoKind,
    pub function: String,
    pub type_arguments: Vec<String>,
    pub mangled_name: String,
}

pub fn monomorphize(program: &Program) -> Vec<MonoInstance> {
    let functions = program
        .statements
        .iter()
        .filter_map(|stmt| match stmt {
            Stmt::FnDecl { name, .. } => Some((name.clone(), stmt)),
            _ => None,
        })
        .collect::<HashMap<_, _>>();
    let type_definitions = program
        .statements
        .iter()
        .filter_map(|stmt| match stmt {
            Stmt::StructDecl { name, .. } => Some((name.clone(), MonoKind::Struct)),
            Stmt::EnumDecl { name, .. } => Some((name.clone(), MonoKind::Enum)),
            _ => None,
        })
        .collect::<HashMap<_, _>>();
    let mut instances = BTreeMap::new();
    if functions.is_empty() {
        return instances.into_values().collect();
    }

    let roots = if functions.contains_key("main") {
        vec!["main".to_string()]
    } else {
        let mut names = functions.keys().cloned().collect::<Vec<_>>();
        names.sort();
        names
    };
    let mut queue = VecDeque::from(roots);
    let mut visited = Vec::new();
    while let Some(function_name) = queue.pop_front() {
        if visited.contains(&function_name) {
            continue;
        }
        visited.push(function_name.clone());
        let Some(stmt) = functions.get(&function_name).copied() else {
            continue;
        };
        let Stmt::FnDecl {
            generics,
            body,
            ..
        } = stmt
        else {
            continue;
        };
        let generic_names = generics
            .iter()
            .map(|generic| generic.name.as_str())
            .collect::<Vec<_>>();
        for type_name in types_in_function(stmt) {
            collect_type_instances(
                &type_name,
                &generic_names,
                &type_definitions,
                &mut instances,
            );
        }
        for call in calls_in_body(body, &functions) {
            if let Some(target) = functions.get(&call.callee) {
                if let Stmt::FnDecl {
                    name: target_name,
                    generics: target_generics,
                    params: target_params,
                    ..
                } = target
                {
                    let type_arguments = infer_type_arguments(target_generics, target_params, &call.argument_types);
                    if !target_generics.is_empty() && type_arguments.len() == target_generics.len() {
                        let instance = MonoInstance {
                            kind: MonoKind::Function,
                            function: target_name.clone(),
                            mangled_name: mangle_name(target_name, &type_arguments),
                            type_arguments,
                        };
                        instances.insert(
                            (MonoKind::Function, instance.mangled_name.clone()),
                            instance,
                        );
                    }
                }
                queue.push_back(call.callee);
            }
        }
    }
    instances.into_values().collect()
}

fn types_in_function(stmt: &Stmt) -> Vec<String> {
    let Stmt::FnDecl {
        params,
        return_type,
        body,
        ..
    } = stmt
    else {
        return Vec::new();
    };
    let mut types = params
        .iter()
        .filter_map(|param| param.type_name.clone())
        .collect::<Vec<_>>();
    types.extend(return_type.iter().cloned());
    for stmt in body {
        if let Stmt::VarDecl {
            type_name: Some(type_name),
            ..
        } = stmt
        {
            types.push(type_name.clone());
        }
    }
    types
}

fn collect_type_instances(
    type_name: &str,
    generic_names: &[&str],
    definitions: &HashMap<String, MonoKind>,
    instances: &mut BTreeMap<(MonoKind, String), MonoInstance>,
) {
    let (base, args) = split_type(type_name);
    for arg in &args {
        collect_type_instances(arg, generic_names, definitions, instances);
    }
    let kind = definitions.get(base).copied().or_else(|| match base {
        "Option" | "Result" => Some(MonoKind::Enum),
        _ => None,
    });
    if args.is_empty() || args.iter().any(|arg| generic_names.contains(arg)) {
        return;
    }
    if let Some(kind) = kind {
        let mangled_name = mangle_name(base, &args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>());
        let instance = MonoInstance {
            kind,
            function: base.to_string(),
            type_arguments: args.iter().map(|arg| arg.to_string()).collect(),
            mangled_name: mangled_name.clone(),
        };
        instances.insert((kind, mangled_name), instance);
    }
}

fn split_type(input: &str) -> (&str, Vec<&str>) {
    if let (Some(open), Some(close)) = (input.find('<'), input.rfind('>')) {
        let base = input[..open].trim();
        (base, split_args(&input[open + 1..close]))
    } else {
        (input.trim(), Vec::new())
    }
}

struct Call {
    callee: String,
    argument_types: Vec<Option<String>>,
}

fn calls_in_body(body: &[Stmt], functions: &HashMap<String, &Stmt>) -> Vec<Call> {
    let mut calls = Vec::new();
    let mut locals = HashMap::new();
    for stmt in body {
        match stmt {
            Stmt::VarDecl {
                name,
                type_name,
                value,
            } => {
                let inferred = type_name
                    .clone()
                    .or_else(|| infer_expr_type(value, &locals, functions));
                if let Some(ty) = inferred {
                    locals.insert(name.clone(), ty);
                }
                collect_calls(value, &locals, functions, &mut calls);
            }
            Stmt::Return(Some(expr)) | Stmt::Expr(expr) => {
                collect_calls(expr, &locals, functions, &mut calls);
            }
            _ => {}
        }
    }
    calls
}

fn collect_calls(
    expr: &Expr,
    locals: &HashMap<String, String>,
    functions: &HashMap<String, &Stmt>,
    calls: &mut Vec<Call>,
) {
    match expr {
        Expr::Located { expr, .. } => collect_calls(expr, locals, functions, calls),
        Expr::Call { callee, args } => {
            let argument_types = args
                .iter()
                .map(|arg| infer_expr_type(arg, locals, functions))
                .collect();
            calls.push(Call {
                callee: callee.clone(),
                argument_types,
            });
            for arg in args {
                collect_calls(arg, locals, functions, calls);
            }
        }
        Expr::Binary { left, right, .. } => {
            collect_calls(left, locals, functions, calls);
            collect_calls(right, locals, functions, calls);
        }
        Expr::Range { start, end, .. } => {
            collect_calls(start, locals, functions, calls);
            collect_calls(end, locals, functions, calls);
        }
        Expr::Tuple(items) => {
            for item in items {
                collect_calls(item, locals, functions, calls);
            }
        }
        Expr::Match { scrutinee, arms } => {
            collect_calls(scrutinee, locals, functions, calls);
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    collect_calls(guard, locals, functions, calls);
                }
                collect_calls(&arm.body, locals, functions, calls);
            }
        }
        Expr::Closure { body, .. } => collect_calls(body, locals, functions, calls),
        Expr::Try(inner) => collect_calls(inner, locals, functions, calls),
        Expr::Int(_) | Expr::Str(_) | Expr::Ident(_) => {}
    }
}

fn infer_expr_type(
    expr: &Expr,
    locals: &HashMap<String, String>,
    functions: &HashMap<String, &Stmt>,
) -> Option<String> {
    match expr {
        Expr::Located { expr, .. } => infer_expr_type(expr, locals, functions),
        Expr::Int(_) => Some("i64".into()),
        Expr::Str(_) => Some("str".into()),
        Expr::Ident(name) => locals.get(name).cloned(),
        Expr::Binary { left, .. } => infer_expr_type(left, locals, functions),
        Expr::Range { .. } => Some("i64".into()),
        Expr::Tuple(_) => Some("Tuple".into()),
        Expr::Match { arms, .. } => arms
            .first()
            .and_then(|arm| infer_expr_type(&arm.body, locals, functions)),
        Expr::Closure { .. } => Some("Fn".into()),
        Expr::Call { callee, args } => match callee.as_str() {
            "Some" => args
                .first()
                .and_then(|arg| infer_expr_type(arg, locals, functions))
                .map(|inner| format!("Option<{}>", inner)),
            "Ok" => args
                .first()
                .and_then(|arg| infer_expr_type(arg, locals, functions))
                .map(|inner| format!("Result<{},_>", inner)),
            _ => {
                let function = functions.get(callee)?;
                let Stmt::FnDecl {
                    generics,
                    params,
                    return_type,
                    ..
                } = function
                else {
                    return None;
                };
                let mapping = infer_type_arguments(
                    generics,
                    params,
                    &args
                        .iter()
                        .map(|arg| infer_expr_type(arg, locals, functions))
                        .collect::<Vec<_>>(),
                );
                if mapping.len() != generics.len() {
                    return None;
                }
                let substitutions = generics
                    .iter()
                    .zip(mapping)
                    .map(|(generic, ty)| (generic.name.clone(), ty))
                    .collect::<HashMap<_, _>>();
                return_type
                    .as_deref()
                    .map(|return_type| substitute_type(return_type, &substitutions))
            }
        },
        Expr::Try(inner) => infer_expr_type(inner, locals, functions),
    }
}

fn infer_type_arguments(
    generics: &[crate::ast::GenericParam],
    params: &[crate::ast::Param],
    argument_types: &[Option<String>],
) -> Vec<String> {
    let mut mapping = HashMap::new();
    for (param, argument_type) in params.iter().zip(argument_types) {
        if let (Some(param_type), Some(argument_type)) = (&param.type_name, argument_type) {
            bind_generic(param_type, argument_type, &mut mapping);
        }
    }
    generics
        .iter()
        .filter_map(|generic| mapping.get(&generic.name).cloned())
        .collect()
}

fn bind_generic(pattern: &str, concrete: &str, mapping: &mut HashMap<String, String>) {
    if pattern.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        && pattern
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_uppercase())
    {
        mapping.entry(pattern.to_string()).or_insert_with(|| concrete.to_string());
    } else if let (Some(open), Some(close)) = (pattern.find('<'), pattern.rfind('>')) {
        let pattern_inner = &pattern[open + 1..close];
        let concrete_inner = concrete
            .split_once('<')
            .and_then(|(_, rest)| rest.strip_suffix('>'));
        if let Some(concrete_inner) = concrete_inner {
            for (pattern_arg, concrete_arg) in
                split_args(pattern_inner).into_iter().zip(split_args(concrete_inner))
            {
                bind_generic(pattern_arg, concrete_arg, mapping);
            }
        }
    }
}

fn substitute_type(type_name: &str, substitutions: &HashMap<String, String>) -> String {
    if let Some(replacement) = substitutions.get(type_name) {
        return replacement.clone();
    }
    let (base, args) = split_type(type_name);
    if args.is_empty() {
        return type_name.to_string();
    }
    format!(
        "{}<{}>",
        base,
        args.iter()
            .map(|arg| substitute_type(arg, substitutions))
            .collect::<Vec<_>>()
            .join(",")
    )
}

fn split_args(input: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (index, ch) in input.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(input[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if start < input.len() {
        out.push(input[start..].trim());
    }
    out
}

pub fn mangle_name(function: &str, type_arguments: &[String]) -> String {
    let suffix = type_arguments
        .iter()
        .map(|ty| {
            ty.replace('<', "__")
                .replace('>', "")
                .replace(',', "__")
                .chars()
                .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
                .collect::<String>()
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("__");
    format!("{}__{}", function, suffix)
}