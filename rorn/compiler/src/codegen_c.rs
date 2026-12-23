use crate::ast::{BinOp, EnumVariant, Expr, GenericParam, Param, Program, Stmt, StructField};
use crate::mono::{mangle_name, monomorphize, MonoInstance, MonoKind};
use std::collections::HashMap;
use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CType {
    Int,
    Float,
    Str,
    Bool,
    Tensor,
    Option,
    Result,
    Unknown,
}

impl CType {
    fn from_rorn(name: &str) -> Self {
        match name {
            "i" | "i32" | "i64" => CType::Int,
            "f32" | "f64" => CType::Float,
            "s" | "str" => CType::Str,
            "b" | "bool" => CType::Bool,
            "t" | "bytes" => CType::Tensor,
            ty if ty.starts_with("Option<") => CType::Option,
            ty if ty.starts_with("Result<") => CType::Result,
            _ => CType::Unknown,
        }
    }

    fn as_c(self) -> &'static str {
        match self {
            CType::Int => "long long",
            CType::Float => "double",
            CType::Str => "const char*",
            CType::Bool => "int",
            CType::Tensor => "double*",
            CType::Option => "RornOption",
            CType::Result => "RornResult",
            CType::Unknown => "long long",
        }
    }
}

/// Transpiles a parsed Rorn AST into portable C11.
pub fn emit_c(program: &Program) -> String {
    let instances = monomorphize(program);
    let mut aliases = function_aliases(program, &instances);
    let mut out = String::new();
    out.push_str("#include <stdio.h>\n");
    out.push_str(
        "typedef union { long long i64; double f64; const char *str; void *ptr; } RornPayload;\n\
         typedef struct { int tag; RornPayload value; } RornOption;\n\
         typedef struct { int tag; RornPayload value; } RornResult;\n\
         static inline RornPayload rorn_payload_i64(long long value) { RornPayload payload = {.i64 = value}; return payload; }\n\
         static inline RornPayload rorn_payload_f64(double value) { RornPayload payload = {.f64 = value}; return payload; }\n\
         static inline RornPayload rorn_payload_str(const char *value) { RornPayload payload = {.str = value}; return payload; }\n\
         #define RORN_PAYLOAD(v) _Generic((v), double: rorn_payload_f64, float: rorn_payload_f64, char*: rorn_payload_str, const char*: rorn_payload_str, default: rorn_payload_i64)(v)\n\
         #define rorn_option_some(v) ((RornOption){1, RORN_PAYLOAD(v)})\n\
         #define rorn_option_none() ((RornOption){0, {.i64=0}})\n\
         #define rorn_result_ok(v) ((RornResult){0, RORN_PAYLOAD(v)})\n\
         #define rorn_result_err(v) ((RornResult){1, RORN_PAYLOAD(v)})\n",
    );
    emit_user_types(&mut out, program, &instances, &mut aliases);

    let mut function_decls = Vec::new();
    let mut top_level_stmts = Vec::new();
    let mut has_main = false;
    for stmt in &program.statements {
        match stmt {
            Stmt::FnDecl { name, .. } => {
                has_main |= name == "main";
                function_decls.push(stmt);
            }
            Stmt::ImplDecl { methods, .. } => function_decls.extend(methods.iter()),
            other => top_level_stmts.push(other),
        }
    }

    for stmt in function_decls {
        let Stmt::FnDecl {
            name,
            generics,
            params,
            return_type,
            body,
            ..
        } = stmt
        else {
            continue;
        };
        if generics.is_empty() {
            out.push('\n');
            emit_function(
                &mut out,
                name,
                params,
                return_type.as_deref(),
                body,
                &aliases,
            );
            continue;
        }
        for instance in instances.iter().filter(|instance| {
            instance.kind == MonoKind::Function && instance.function == *name
        }) {
            if let Some(specialized) =
                specialize_function(generics, params, return_type, body, instance)
            {
                if let Stmt::FnDecl {
                    name,
                    params,
                    return_type,
                    body,
                    ..
                } = specialized
                {
                    out.push('\n');
                    emit_function(
                        &mut out,
                        &name,
                        &params,
                        return_type.as_deref(),
                        &body,
                        &aliases,
                    );
                }
            }
        }
    }

    if !top_level_stmts.is_empty() && !has_main {
        out.push_str("\nint main(void) {\n");
        let mut env = HashMap::new();
        let mut temporary_index = 0;
        for stmt in top_level_stmts {
            emit_stmt(
                &mut out,
                stmt,
                &mut env,
                1,
                &aliases,
                None,
                &mut temporary_index,
            );
        }
        out.push_str("    return 0;\n}\n");
    }
    out
}

fn function_aliases(
    program: &Program,
    instances: &[MonoInstance],
) -> HashMap<String, String> {
    let mut aliases = HashMap::new();
    for stmt in &program.statements {
        if let Stmt::FnDecl { name, generics, .. } = stmt {
            if generics.is_empty() {
                continue;
            }
            let specialized = instances
                .iter()
                .filter(|instance| {
                    instance.kind == MonoKind::Function && instance.function == *name
                })
                .collect::<Vec<_>>();
            if specialized.len() == 1 {
                aliases.insert(name.clone(), specialized[0].mangled_name.clone());
            }
        }
    }
    aliases
}

fn emit_user_types(
    out: &mut String,
    program: &Program,
    instances: &[MonoInstance],
    aliases: &mut HashMap<String, String>,
) {
    for stmt in &program.statements {
        match stmt {
            Stmt::StructDecl {
                name,
                generics,
                fields,
                ..
            } => {
                if generics.is_empty() {
                    emit_struct_type(out, name, generics, fields, &[]);
                    aliases.insert(name.clone(), format!("rorn_make_{}", name));
                    emit_struct_constructor(out, name, name, generics, fields, &[]);
                } else {
                    let specialized = instances
                        .iter()
                        .filter(|instance| {
                            instance.kind == MonoKind::Struct && instance.function == *name
                        })
                        .collect::<Vec<_>>();
                    for instance in &specialized {
                        emit_struct_type(
                            out,
                            &instance.mangled_name,
                            generics,
                            fields,
                            &instance.type_arguments,
                        );
                        emit_struct_constructor(
                            out,
                            &instance.mangled_name,
                            &format!("rorn_make_{}", instance.mangled_name),
                            generics,
                            fields,
                            &instance.type_arguments,
                        );
                    }
                    if specialized.len() == 1 {
                        aliases.insert(
                            name.clone(),
                            format!("rorn_make_{}", specialized[0].mangled_name),
                        );
                    }
                }
            }
            Stmt::EnumDecl {
                name,
                generics,
                variants,
                ..
            } => {
                let specialized = if generics.is_empty() {
                    vec![None]
                } else {
                    instances
                        .iter()
                        .filter(|instance| {
                            instance.kind == MonoKind::Enum && instance.function == *name
                        })
                        .map(Some)
                        .collect()
                };
                for instance in &specialized {
                    let c_name = instance.map_or_else(
                        || name.clone(),
                        |instance| instance.mangled_name.clone(),
                    );
                    let type_args = instance.map_or(&[][..], |instance| {
                        instance.type_arguments.as_slice()
                    });
                    emit_enum_type(out, &c_name, generics, variants, type_args);
                    emit_enum_constructors(out, &c_name, generics, variants, type_args);
                }
                if specialized.len() == 1 {
                    let c_name = specialized[0]
                        .map_or_else(|| name.clone(), |instance| instance.mangled_name.clone());
                    for variant in variants {
                        aliases.insert(
                            variant.name.clone(),
                            format!("rorn_make_{}_{}", c_name, variant.name),
                        );
                    }
                }
            }
            _ => {}
        }
    }
}

fn emit_struct_type(
    out: &mut String,
    name: &str,
    generics: &[GenericParam],
    fields: &[StructField],
    type_arguments: &[String],
) {
    let substitutions = generic_substitutions(generics, type_arguments);
    let _ = writeln!(out, "\ntypedef struct {} {{", name);
    for field in fields {
        let _ = writeln!(
            out,
            "    {} {};",
            c_type_for(&field.type_name, &substitutions),
            field.name
        );
    }
    let _ = writeln!(out, "}} {};", name);
}

fn emit_struct_constructor(
    out: &mut String,
    type_name: &str,
    constructor: &str,
    generics: &[GenericParam],
    fields: &[StructField],
    type_arguments: &[String],
) {
    let substitutions = generic_substitutions(generics, type_arguments);
    let params = fields
        .iter()
        .enumerate()
        .map(|(index, field)| {
            format!(
                "{} field{}",
                c_type_for(&field.type_name, &substitutions),
                index
            )
        })
        .collect::<Vec<_>>();
    let _ = writeln!(
        out,
        "static inline {} {}({}) {{",
        type_name,
        constructor,
        if params.is_empty() {
            "void".to_string()
        } else {
            params.join(", ")
        }
    );
    let _ = writeln!(out, "    {} value = {{0}};", type_name);
    for (index, field) in fields.iter().enumerate() {
        let _ = writeln!(out, "    value.{} = field{};", field.name, index);
    }
    out.push_str("    return value;\n}\n");
}

fn emit_enum_type(
    out: &mut String,
    name: &str,
    generics: &[GenericParam],
    variants: &[EnumVariant],
    type_arguments: &[String],
) {
    let substitutions = generic_substitutions(generics, type_arguments);
    let _ = writeln!(out, "\ntypedef struct {} {{", name);
    out.push_str("    int tag;\n    union {\n");
    for variant in variants {
        if variant.fields.is_empty() {
            let _ = writeln!(out, "        unsigned char {};", variant.name);
        } else {
            out.push_str("        struct {\n");
            for (index, field_type) in variant.fields.iter().enumerate() {
                let _ = writeln!(
                    out,
                    "            {} field{};",
                    c_type_for(field_type, &substitutions),
                    index
                );
            }
            let _ = writeln!(out, "        }} {};", variant.name);
        }
    }
    if variants.is_empty() {
        out.push_str("        unsigned char unit;\n");
    }
    let _ = writeln!(out, "    }} data;\n}} {};", name);
}

fn emit_enum_constructors(
    out: &mut String,
    type_name: &str,
    generics: &[GenericParam],
    variants: &[EnumVariant],
    type_arguments: &[String],
) {
    let substitutions = generic_substitutions(generics, type_arguments);
    for (tag, variant) in variants.iter().enumerate() {
        let params = variant
            .fields
            .iter()
            .enumerate()
            .map(|(index, field_type)| {
                format!("{} field{}", c_type_for(field_type, &substitutions), index)
            })
            .collect::<Vec<_>>();
        let constructor = format!("rorn_make_{}_{}", type_name, variant.name);
        let _ = writeln!(
            out,
            "static inline {} {}({}) {{",
            type_name,
            constructor,
            if params.is_empty() {
                "void".to_string()
            } else {
                params.join(", ")
            }
        );
        let _ = writeln!(out, "    {} value = {{0}};", type_name);
        let _ = writeln!(out, "    value.tag = {};", tag);
        if variant.fields.is_empty() {
            let _ = writeln!(out, "    value.data.{} = 0;", variant.name);
        } else {
            for index in 0..variant.fields.len() {
                let _ = writeln!(
                    out,
                    "    value.data.{}.field{} = field{};",
                    variant.name, index, index
                );
            }
        }
        out.push_str("    return value;\n}\n");
    }
}

fn generic_substitutions(
    generics: &[GenericParam],
    type_arguments: &[String],
) -> HashMap<String, String> {
    generics
        .iter()
        .zip(type_arguments)
        .map(|(generic, argument)| (generic.name.clone(), argument.clone()))
        .collect()
}

fn c_type_for(type_name: &str, substitutions: &HashMap<String, String>) -> String {
    let replaced = substitute_type(type_name, substitutions);
    if let (Some(open), Some(close)) = (replaced.find('<'), replaced.rfind('>')) {
        let base = replaced[..open].trim();
        let args = split_type_arguments(&replaced[open + 1..close]);
        return match base {
            "Option" => "RornOption".to_string(),
            "Result" => "RornResult".to_string(),
            _ => mangle_name(
                base,
                &args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>(),
            ),
        };
    }
    CType::from_rorn(&replaced).as_c().to_string()
}

fn substitute_type(type_name: &str, substitutions: &HashMap<String, String>) -> String {
    if let Some(replacement) = substitutions.get(type_name) {
        return substitute_type(replacement, &HashMap::new());
    }
    let Some(open) = type_name.find('<') else {
        return type_name.to_string();
    };
    let Some(close) = type_name.rfind('>') else {
        return type_name.to_string();
    };
    let base = type_name[..open].trim();
    let args = split_type_arguments(&type_name[open + 1..close])
        .iter()
        .map(|arg| substitute_type(arg, substitutions))
        .collect::<Vec<_>>();
    format!("{}<{}>", base, args.join(","))
}

fn split_type_arguments(input: &str) -> Vec<&str> {
    let mut args = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (index, ch) in input.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                args.push(input[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if start < input.len() {
        args.push(input[start..].trim());
    }
    args
}

fn specialize_function(
    generics: &[GenericParam],
    params: &[Param],
    return_type: &Option<String>,
    body: &[Stmt],
    instance: &MonoInstance,
) -> Option<Stmt> {
    if generics.len() != instance.type_arguments.len() {
        return None;
    }
    let substitutions = generic_substitutions(generics, &instance.type_arguments);
    let params = params
        .iter()
        .map(|param| Param {
            name: param.name.clone(),
            type_name: param
                .type_name
                .as_deref()
                .map(|type_name| substitute_type(type_name, &substitutions)),
        })
        .collect();
    let return_type = return_type
        .as_deref()
        .map(|type_name| substitute_type(type_name, &substitutions));
    let body: Vec<Stmt> = body
        .iter()
        .map(|stmt| specialize_stmt(stmt, &substitutions))
        .collect();
    Some(Stmt::FnDecl {
        name: instance.mangled_name.clone(),
        generics: Vec::new(),
        params,
        return_type,
        body,
        line: 1,
        col: 1,
    })
}

fn specialize_stmt(stmt: &Stmt, substitutions: &HashMap<String, String>) -> Stmt {
    match stmt {
        Stmt::VarDecl {
            name,
            type_name,
            value,
        } => Stmt::VarDecl {
            name: name.clone(),
            type_name: type_name
                .as_deref()
                .map(|type_name| substitute_type(type_name, substitutions)),
            value: value.clone(),
        },
        other => other.clone(),
    }
}

fn emit_function(
    out: &mut String,
    name: &str,
    params: &[Param],
    return_type: Option<&str>,
    body: &[Stmt],
    aliases: &HashMap<String, String>,
) {
    let ret_c = if name == "main" {
        "int".to_string()
    } else {
        return_type
            .map(|type_name| c_type_for(type_name, &HashMap::new()))
            .unwrap_or_else(|| "long long".to_string())
    };
    let mut env = HashMap::new();
    let params_c = if params.is_empty() {
        "void".to_string()
    } else {
        params
            .iter()
            .map(|param| {
                let c_type = param
                    .type_name
                    .as_deref()
                    .map(|type_name| c_type_for(type_name, &HashMap::new()))
                    .unwrap_or_else(|| "long long".to_string());
                env.insert(
                    param.name.clone(),
                    param
                        .type_name
                        .as_deref()
                        .map(CType::from_rorn)
                        .unwrap_or(CType::Int),
                );
                format!("{} {}", c_type, param.name)
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let _ = writeln!(out, "{} {}({}) {{", ret_c, name, params_c);
    let mut temporary_index = 0;
    for stmt in body {
        emit_stmt(
            out,
            stmt,
            &mut env,
            1,
            aliases,
            return_type,
            &mut temporary_index,
        );
    }
    out.push_str("}\n");
}

fn emit_stmt(
    out: &mut String,
    stmt: &Stmt,
    env: &mut HashMap<String, CType>,
    indent: usize,
    aliases: &HashMap<String, String>,
    function_return_type: Option<&str>,
    temporary_index: &mut usize,
) {
    let pad = "    ".repeat(indent);
    match stmt {
        Stmt::FnDecl {
            name,
            params,
            return_type,
            body,
            ..
        } => emit_function(out, name, params, return_type.as_deref(), body, aliases),
        Stmt::TraitDecl { .. }
        | Stmt::ImplDecl { .. }
        | Stmt::StructDecl { .. }
        | Stmt::EnumDecl { .. } => {}
        Stmt::VarDecl {
            name,
            type_name,
            value,
        } => {
            let ty = type_name
                .as_deref()
                .map(CType::from_rorn)
                .unwrap_or_else(|| infer_expr_type(value, env));
            let c_type = type_name
                .as_deref()
                .map(|type_name| c_type_for(type_name, &HashMap::new()))
                .unwrap_or_else(|| ty.as_c().to_string());
            if let Some(inner) = try_inner(value) {
                let temp = format!("__rorn_try_{}", *temporary_index);
                *temporary_index += 1;
                let container_type = match infer_expr_type(inner, env) {
                    CType::Option => CType::Option,
                    CType::Result => CType::Result,
                    _ => function_return_type
                        .map(CType::from_rorn)
                        .filter(|kind| matches!(kind, CType::Option | CType::Result))
                        .unwrap_or(CType::Result),
                };
                let container_c = container_type.as_c();
                let rendered_inner = emit_expr(inner, env, aliases);
                let _ = writeln!(out, "{}{} {} = {};", pad, container_c, temp, rendered_inner);
                let failure_check = if container_type == CType::Option {
                    "== 0"
                } else {
                    "!= 0"
                };
                let _ = writeln!(
                    out,
                    "{}if ({}.tag {}) return {};",
                    pad, temp, failure_check, temp
                );
                let payload_type = type_name
                    .as_deref()
                    .map(CType::from_rorn)
                    .unwrap_or(CType::Int);
                let payload_field = match payload_type {
                    CType::Str => "str",
                    CType::Float => "f64",
                    CType::Tensor | CType::Option | CType::Result => "ptr",
                    CType::Int | CType::Bool | CType::Unknown => "i64",
                };
                let _ = writeln!(
                    out,
                    "{}{} {} = {}.value.{};",
                    pad,
                    type_name
                        .as_deref()
                        .map(|name| c_type_for(name, &HashMap::new()))
                        .unwrap_or_else(|| payload_type.as_c().to_string()),
                    name,
                    temp,
                    payload_field
                );
                env.insert(name.clone(), ty);
                return;
            }
            let rendered = emit_expr(value, env, aliases);
            env.insert(name.clone(), ty);
            let _ = writeln!(out, "{}{} {} = {};", pad, c_type, name, rendered);
        }
        Stmt::Return(Some(expr)) => {
            let rendered = emit_expr(expr, env, aliases);
            let _ = writeln!(out, "{}return {};", pad, rendered);
        }
        Stmt::Return(None) => {
            let _ = writeln!(out, "{}return;", pad);
        }
        Stmt::Expr(expr) => {
            let rendered = emit_expr(expr, env, aliases);
            let _ = writeln!(out, "{}{};", pad, rendered);
        }
    }
}

fn try_inner(expr: &Expr) -> Option<&Expr> {
    match expr {
        Expr::Located { expr, .. } => try_inner(expr),
        Expr::Try(inner) => Some(inner),
        _ => None,
    }
}

fn emit_expr(
    expr: &Expr,
    env: &HashMap<String, CType>,
    aliases: &HashMap<String, String>,
) -> String {
    match expr {
        Expr::Located { expr, .. } => emit_expr(expr, env, aliases),
        Expr::Int(n) => n.to_string(),
        Expr::Str(s) => format!("\"{}\"", escape_c_string(s)),
        Expr::Ident(name) => name.clone(),
        Expr::Call { callee, args } if callee == "Some" && args.len() == 1 => {
            format!("rorn_option_some({})", emit_expr(&args[0], env, aliases))
        }
        Expr::Call { callee, args } if callee == "None" && args.is_empty() => {
            "rorn_option_none()".to_string()
        }
        Expr::Call { callee, args } if callee == "Ok" && args.len() == 1 => {
            format!("rorn_result_ok({})", emit_expr(&args[0], env, aliases))
        }
        Expr::Call { callee, args } if callee == "Err" && args.len() == 1 => {
            format!("rorn_result_err({})", emit_expr(&args[0], env, aliases))
        }
        Expr::Call { callee, args } if callee == "print" => {
            emit_print_call(args, env, aliases)
        }
        Expr::Call { callee, args } => {
            let rendered_args = args
                .iter()
                .map(|arg| emit_expr(arg, env, aliases))
                .collect::<Vec<_>>()
                .join(", ");
            let emitted_name = aliases
                .get(callee)
                .map(String::as_str)
                .unwrap_or_else(|| callee.as_str());
            format!("{}({})", emitted_name, rendered_args)
        }
        Expr::Binary { left, op, right } => {
            let symbol = match op {
                BinOp::Add => "+",
                BinOp::Sub => "-",
                BinOp::Mul => "*",
                BinOp::Div => "/",
            };
            format!(
                "({} {} {})",
                emit_expr(left, env, aliases),
                symbol,
                emit_expr(right, env, aliases)
            )
        }
        Expr::Try(inner) => emit_expr(inner, env, aliases),
    }
}

fn emit_print_call(
    args: &[Expr],
    env: &HashMap<String, CType>,
    aliases: &HashMap<String, String>,
) -> String {
    if args.is_empty() {
        return "printf(\"\\n\")".to_string();
    }
    let mut formats = Vec::with_capacity(args.len());
    let mut rendered_args = Vec::with_capacity(args.len());
    for arg in args {
        let ty = infer_expr_type(arg, env);
        let code = emit_expr(arg, env, aliases);
        match ty {
            CType::Str => {
                formats.push("%s");
                rendered_args.push(code);
            }
            CType::Float => {
                formats.push("%f");
                rendered_args.push(format!("(double)({})", code));
            }
            CType::Tensor => {
                formats.push("%p");
                rendered_args.push(format!("(void*)({})", code));
            }
            CType::Option | CType::Result => {
                formats.push("%p");
                rendered_args.push(format!("(void*)(&({}))", code));
            }
            CType::Int | CType::Bool | CType::Unknown => {
                formats.push("%lld");
                rendered_args.push(format!("(long long)({})", code));
            }
        }
    }
    format!(
        "printf(\"{}\\n\", {})",
        formats.join(" "),
        rendered_args.join(", ")
    )
}

fn infer_expr_type(expr: &Expr, env: &HashMap<String, CType>) -> CType {
    match expr {
        Expr::Located { expr, .. } => infer_expr_type(expr, env),
        Expr::Int(_) => CType::Int,
        Expr::Str(_) => CType::Str,
        Expr::Ident(name) => env.get(name).copied().unwrap_or(CType::Unknown),
        Expr::Call { .. } => CType::Int,
        Expr::Binary { .. } => CType::Int,
        Expr::Try(inner) => infer_expr_type(inner, env),
    }
}

fn escape_c_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}
