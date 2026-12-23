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
    Closure,
    Tuple,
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
            ty if ty == "Fn" || ty.starts_with("Fn<") => CType::Closure,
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
            CType::Closure => "RornClosure",
            CType::Tuple => "RornTuple",
            CType::Unknown => "long long",
        }
    }
}

struct ClosureDef<'a> {
    environment_name: String,
    function_name: String,
    captures: Vec<(String, CType, crate::closures::CaptureMode)>,
    params: &'a [Param],
    body: &'a Expr,
    parameter_types: Vec<CType>,
}

/// Transpiles a parsed Rorn AST into portable C11.
pub fn emit_c(program: &Program) -> String {
    let instances = monomorphize(program);
    let mut aliases = function_aliases(program, &instances);
    let mut out = String::new();
    out.push_str("#include <stdio.h>\n");
    out.push_str("#include <string.h>\n");
    out.push_str("#include <stddef.h>\n");
    out.push_str(
        "typedef union { long long i64; double f64; const char *str; void *ptr; } RornPayload;\n\
         typedef struct { int tag; RornPayload value; } RornOption;\n\
         typedef struct { int tag; RornPayload value; } RornResult;\n\
         typedef struct { void *env; RornPayload (*call)(void *, size_t, const RornPayload *); } RornClosure;\n\
         typedef struct { size_t len; RornPayload *items; } RornTuple;\n\
         static inline RornPayload rorn_payload_i64(long long value) { RornPayload payload = {.i64 = value}; return payload; }\n\
         static inline RornPayload rorn_payload_f64(double value) { RornPayload payload = {.f64 = value}; return payload; }\n\
         static inline RornPayload rorn_payload_str(const char *value) { RornPayload payload = {.str = value}; return payload; }\n\
         static inline RornPayload rorn_call0(RornClosure closure) { return closure.call(closure.env, 0, NULL); }\n\
         #define RORN_PAYLOAD(v) _Generic((v), double: rorn_payload_f64, float: rorn_payload_f64, char*: rorn_payload_str, const char*: rorn_payload_str, default: rorn_payload_i64)(v)\n\
         #define rorn_option_some(v) ((RornOption){1, RORN_PAYLOAD(v)})\n\
         #define rorn_option_none() ((RornOption){0, {.i64=0}})\n\
         #define rorn_result_ok(v) ((RornResult){0, RORN_PAYLOAD(v)})\n\
         #define rorn_result_err(v) ((RornResult){1, RORN_PAYLOAD(v)})\n",
    );
    emit_user_types(&mut out, program, &instances, &mut aliases);
    emit_closure_liftings(&mut out, program, &mut aliases);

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

    for stmt in &function_decls {
        let Stmt::FnDecl {
            name,
            generics,
            params,
            return_type,
            ..
        } = stmt
        else {
            continue;
        };
        if !generics.is_empty() {
            continue;
        }
        let ret_c = if name == "main" {
            "int".to_string()
        } else {
            return_type
                .as_deref()
                .map(|ty| c_type_for(ty, &HashMap::new()))
                .unwrap_or_else(|| "long long".to_string())
        };
        let params_c = if params.is_empty() {
            "void".to_string()
        } else {
            params
                .iter()
                .map(|param| {
                    param
                        .type_name
                        .as_deref()
                        .map(|ty| c_type_for(ty, &HashMap::new()))
                        .unwrap_or_else(|| "long long".to_string())
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let _ = writeln!(out, "{} {}({});", ret_c, name, params_c);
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
                    aliases.insert(format!("@type:{}", name), name.clone());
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
                            format!("@type:{}", name),
                            specialized[0].mangled_name.clone(),
                        );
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
                    if instance.is_none() {
                        aliases.insert(format!("@type:{}", name), c_name.clone());
                    } else if specialized.len() == 1 {
                        aliases.insert(format!("@type:{}", name), c_name.clone());
                    }
                }
                if specialized.len() == 1 {
                    let c_name = specialized[0]
                        .map_or_else(|| name.clone(), |instance| instance.mangled_name.clone());
                    for variant in variants {
                        aliases.insert(
                            variant.name.clone(),
                            format!("rorn_make_{}_{}", c_name, variant.name),
                        );
                        aliases.insert(format!("@type:{}", variant.name), c_name.clone());
                    }
                }
                for (tag, variant) in variants.iter().enumerate() {
                    aliases.insert(format!("@tag:{}", variant.name), tag.to_string());
                }
            }
            _ => {}
        }
    }
}

fn emit_closure_liftings<'a>(
    out: &mut String,
    program: &'a Program,
    aliases: &mut HashMap<String, String>,
) -> Vec<ClosureDef<'a>> {
    let mut definitions = Vec::new();
    for stmt in &program.statements {
        if let Stmt::FnDecl {
            name, params, body, ..
        } = stmt
        {
            let mut env = params
                .iter()
                .map(|param| {
                    (
                        param.name.clone(),
                        param
                            .type_name
                            .as_deref()
                            .map(CType::from_rorn)
                            .unwrap_or(CType::Int),
                    )
                })
                .collect::<HashMap<_, _>>();
            let mut index = 0;
            collect_closure_stmts(
                body,
                name,
                &mut index,
                &mut env,
                aliases,
                &mut definitions,
            );
        }
    }

    for definition in &definitions {
        let _ = writeln!(
            out,
            "\ntypedef struct {} {{",
            definition.environment_name
        );
        if definition.captures.is_empty() {
            out.push_str("    unsigned char __empty;\n");
        } else {
            for (name, ty, mode) in &definition.captures {
                let c_type = if *mode == crate::closures::CaptureMode::ByReference {
                    format!("{} *", ty.as_c())
                } else {
                    ty.as_c().to_string()
                };
                let _ = writeln!(out, "    {} {};", c_type, name);
            }
        }
        let _ = writeln!(out, "}} {};", definition.environment_name);
        let _ = writeln!(
            out,
            "static RornPayload {}(void *__context, size_t __argc, const RornPayload *__args) {{",
            definition.function_name
        );
        let _ = writeln!(
            out,
            "    {} *__env = ({} *)__context;",
            definition.environment_name, definition.environment_name
        );
        out.push_str("    (void)__argc;\n");
        for (index, param) in definition.params.iter().enumerate() {
            let ty = definition.parameter_types[index];
            let _ = writeln!(
                out,
                "    {} {} = __args[{}].{};",
                ty.as_c(),
                param.name,
                index,
                payload_field(ty)
            );
        }
        let mut closure_env = definition
            .captures
            .iter()
            .map(|(name, ty, _)| (name.clone(), *ty))
            .collect::<HashMap<_, _>>();
        for (index, param) in definition.params.iter().enumerate() {
            closure_env.insert(param.name.clone(), definition.parameter_types[index]);
        }
        let mut closure_aliases = aliases.clone();
        for (name, _, mode) in &definition.captures {
            let captured = if *mode == crate::closures::CaptureMode::ByReference {
                format!("(*__env->{})", name)
            } else {
                format!("__env->{}", name)
            };
            closure_aliases.insert(format!("@capture:{}", name), captured);
        }
        let result = emit_expr(definition.body, &closure_env, &closure_aliases);
        let _ = writeln!(out, "    return RORN_PAYLOAD({});", result);
        out.push_str("}\n");
    }
    definitions
}

fn collect_closure_stmts<'a>(
    stmts: &'a [Stmt],
    function_name: &str,
    next_index: &mut usize,
    env: &mut HashMap<String, CType>,
    aliases: &mut HashMap<String, String>,
    definitions: &mut Vec<ClosureDef<'a>>,
) {
    for stmt in stmts {
        match stmt {
            Stmt::VarDecl {
                name,
                type_name,
                value,
            } => {
                collect_closure_expr(
                    value,
                    function_name,
                    next_index,
                    env,
                    aliases,
                    definitions,
                );
                env.insert(
                    name.clone(),
                    type_name
                        .as_deref()
                        .map(CType::from_rorn)
                        .unwrap_or_else(|| infer_expr_type(value, env)),
                );
            }
            Stmt::If {
                condition,
                then_body,
                else_body,
                ..
            } => {
                collect_closure_expr(condition, function_name, next_index, env, aliases, definitions);
                collect_closure_branch(then_body, function_name, next_index, env, aliases, definitions);
                collect_closure_branch(else_body, function_name, next_index, env, aliases, definitions);
            }
            Stmt::IfLet {
                value,
                then_body,
                else_body,
                ..
            } => {
                collect_closure_expr(value, function_name, next_index, env, aliases, definitions);
                collect_closure_branch(then_body, function_name, next_index, env, aliases, definitions);
                collect_closure_branch(else_body, function_name, next_index, env, aliases, definitions);
            }
            Stmt::While {
                condition, body, ..
            } => {
                collect_closure_expr(condition, function_name, next_index, env, aliases, definitions);
                collect_closure_branch(body, function_name, next_index, env, aliases, definitions);
            }
            Stmt::For {
                iterator, body, ..
            } => {
                collect_closure_expr(iterator, function_name, next_index, env, aliases, definitions);
                collect_closure_branch(body, function_name, next_index, env, aliases, definitions);
            }
            Stmt::Loop { body, .. } | Stmt::Block { body, .. } => {
                collect_closure_branch(body, function_name, next_index, env, aliases, definitions);
            }
            Stmt::Return(Some(expr)) | Stmt::Expr(expr) => {
                collect_closure_expr(expr, function_name, next_index, env, aliases, definitions);
            }
            Stmt::Break { value: Some(expr), .. } => {
                collect_closure_expr(expr, function_name, next_index, env, aliases, definitions);
            }
            _ => {}
        }
    }
}

fn collect_closure_branch<'a>(
    stmts: &'a [Stmt],
    function_name: &str,
    next_index: &mut usize,
    env: &HashMap<String, CType>,
    aliases: &mut HashMap<String, String>,
    definitions: &mut Vec<ClosureDef<'a>>,
) {
    let mut branch = env.clone();
    collect_closure_stmts(
        stmts,
        function_name,
        next_index,
        &mut branch,
        aliases,
        definitions,
    );
}

fn collect_closure_expr<'a>(
    expr: &'a Expr,
    function_name: &str,
    next_index: &mut usize,
    env: &HashMap<String, CType>,
    aliases: &mut HashMap<String, String>,
    definitions: &mut Vec<ClosureDef<'a>>,
) {
    match unlocated(expr) {
        Expr::Closure {
            params,
            body,
            move_capture,
        } => {
            let mut visible_names = env.keys().collect::<Vec<_>>();
            visible_names.sort();
            let visible = visible_names
                .into_iter()
                .enumerate()
                .map(|(index, name)| (name.to_string(), crate::types::TyId(index as u32)))
                .collect::<HashMap<_, _>>();
            let mode = if *move_capture {
                crate::closures::CaptureMode::Move
            } else {
                crate::closures::CaptureMode::ByReference
            };
            let info = crate::closures::analyze_closure_with_mode(
                function_name,
                *next_index,
                params,
                body,
                &visible,
                mode,
            );
            let captures = info
                .captures
                .iter()
                .filter_map(|capture| {
                    env.get(&capture.name)
                        .copied()
                        .map(|ty| (capture.name.clone(), ty, capture.mode))
                })
                .collect::<Vec<_>>();
            let parameter_types = params
                .iter()
                .map(|param| {
                    param
                        .type_name
                        .as_deref()
                        .map(CType::from_rorn)
                        .unwrap_or(CType::Int)
                })
                .collect::<Vec<_>>();
            let key = body_closure_key(unlocated(expr));
            aliases.insert(format!("@closure:{}:env", key), info.environment_name.clone());
            aliases.insert(format!("@closure:{}:fn", key), info.lifted_function_name.clone());
            aliases.insert(
                format!("@closure:{}:captures", key),
                captures
                    .iter()
                    .map(|(name, _, capture_mode)| {
                        format!(
                            "{}:{}",
                            name,
                            if *capture_mode == crate::closures::CaptureMode::ByReference {
                                "ref"
                            } else {
                                "value"
                            }
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(","),
            );
            definitions.push(ClosureDef {
                environment_name: info.environment_name,
                function_name: info.lifted_function_name,
                captures: captures.clone(),
                params,
                body,
                parameter_types: parameter_types.clone(),
            });
            *next_index += 1;
            let mut closure_env = captures
                .iter()
                .map(|(name, ty, _)| (name.clone(), *ty))
                .collect::<HashMap<_, _>>();
            for (param, ty) in params.iter().zip(parameter_types) {
                closure_env.insert(param.name.clone(), ty);
            }
            collect_closure_expr(
                body,
                function_name,
                next_index,
                &closure_env,
                aliases,
                definitions,
            );
        }
        Expr::Call { args, .. } | Expr::Tuple(args) => {
            for arg in args {
                collect_closure_expr(arg, function_name, next_index, env, aliases, definitions);
            }
        }
        Expr::Binary { left, right, .. } => {
            collect_closure_expr(left, function_name, next_index, env, aliases, definitions);
            collect_closure_expr(right, function_name, next_index, env, aliases, definitions);
        }
        Expr::Range { start, end, .. } => {
            collect_closure_expr(start, function_name, next_index, env, aliases, definitions);
            collect_closure_expr(end, function_name, next_index, env, aliases, definitions);
        }
        Expr::Match { scrutinee, arms } => {
            collect_closure_expr(scrutinee, function_name, next_index, env, aliases, definitions);
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    collect_closure_expr(guard, function_name, next_index, env, aliases, definitions);
                }
                collect_closure_expr(&arm.body, function_name, next_index, env, aliases, definitions);
            }
        }
        Expr::Try(inner) => {
            collect_closure_expr(inner, function_name, next_index, env, aliases, definitions)
        }
        Expr::Int(_) | Expr::Str(_) | Expr::Ident(_) => {}
        Expr::Located { .. } => unreachable!(),
    }
}

fn body_closure_key(expr: &Expr) -> usize {
    expr as *const Expr as usize
}

fn payload_field(ty: CType) -> &'static str {
    match ty {
        CType::Str => "str",
        CType::Float => "f64",
        CType::Tensor | CType::Option | CType::Result | CType::Closure => "ptr",
        CType::Int | CType::Bool | CType::Unknown | CType::Tuple => "i64",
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
            "Fn" => "RornClosure".to_string(),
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
                .map(|type_name| {
                    aliases
                        .get(&format!("@type:{}", type_name))
                        .cloned()
                        .unwrap_or_else(|| c_type_for(type_name, &HashMap::new()))
                })
                .or_else(|| {
                    if let Expr::Call { callee, .. } = unlocated(value) {
                        aliases.get(&format!("@type:{}", callee)).cloned()
                    } else {
                        None
                    }
                })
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
                                CType::Int | CType::Bool | CType::Unknown | CType::Closure | CType::Tuple => "i64",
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
        Stmt::If {
            condition,
            then_body,
            else_body,
            ..
        } => {
            let _ = writeln!(out, "{}if ({}) {{", pad, emit_expr(condition, env, aliases));
            let mut then_env = env.clone();
            for inner in then_body {
                emit_stmt(out, inner, &mut then_env, indent + 1, aliases, function_return_type, temporary_index);
            }
            if else_body.is_empty() {
                out.push_str(&format!("{}}}\n", pad));
            } else {
                let _ = writeln!(out, "{}}} else {{", pad);
                let mut else_env = env.clone();
                for inner in else_body {
                    emit_stmt(out, inner, &mut else_env, indent + 1, aliases, function_return_type, temporary_index);
                }
                out.push_str(&format!("{}}}\n", pad));
            }
        }
        Stmt::IfLet {
            pattern,
            value,
            then_body,
            else_body,
            ..
        } => {
            let condition = emit_pattern_condition(pattern, &emit_expr(value, env, aliases), aliases);
            let _ = writeln!(out, "{}if ({}) {{", pad, condition);
            emit_pattern_bindings(out, pattern, &emit_expr(value, env, aliases), indent + 1);
            let mut then_env = env.clone();
            for inner in then_body {
                emit_stmt(out, inner, &mut then_env, indent + 1, aliases, function_return_type, temporary_index);
            }
            if else_body.is_empty() {
                out.push_str(&format!("{}}}\n", pad));
            } else {
                let _ = writeln!(out, "{}}} else {{", pad);
                let mut else_env = env.clone();
                for inner in else_body {
                    emit_stmt(out, inner, &mut else_env, indent + 1, aliases, function_return_type, temporary_index);
                }
                out.push_str(&format!("{}}}\n", pad));
            }
        }
        Stmt::While {
            label,
            condition,
            body,
            ..
        } => {
            let start = label.as_deref().map(c_label).unwrap_or_default();
            let end = format!("__rorn_end_{}", start);
            if label.is_some() {
                let _ = writeln!(out, "{}if (0) goto {};", pad, start);
                let _ = writeln!(out, "{}{}: ;", pad, start);
            }
            let _ = writeln!(out, "{}while ({}) {{", pad, emit_expr(condition, env, aliases));
            let mut loop_env = env.clone();
            for inner in body {
                emit_stmt(out, inner, &mut loop_env, indent + 1, aliases, function_return_type, temporary_index);
            }
            out.push_str(&format!("{}}}\n", pad));
            if label.is_some() {
                let _ = writeln!(out, "{}{}: ;", pad, end);
            }
        }
        Stmt::Loop { label, body, .. } => {
            let start = label.as_deref().map(c_label).unwrap_or_default();
            let end = format!("__rorn_end_{}", start);
            if label.is_some() {
                let _ = writeln!(out, "{}if (0) goto {};", pad, start);
                let _ = writeln!(out, "{}{}: ;", pad, start);
            }
            let _ = writeln!(out, "{}for (;;) {{", pad);
            let mut loop_env = env.clone();
            for inner in body {
                emit_stmt(out, inner, &mut loop_env, indent + 1, aliases, function_return_type, temporary_index);
            }
            out.push_str(&format!("{}}}\n", pad));
            if label.is_some() {
                let _ = writeln!(out, "{}{}: ;", pad, end);
            }
        }
        Stmt::For {
            label,
            binding,
            iterator,
            body,
            ..
        } => {
            if let Expr::Range { start, end, inclusive } = unlocated(iterator) {
                let start_label = label.as_deref().map(c_label);
                if let Some(start_label) = &start_label {
                    let _ = writeln!(out, "{}if (0) goto {};", pad, start_label);
                    let _ = writeln!(out, "{}{}: ;", pad, start_label);
                }
                let cmp = if *inclusive { "<=" } else { "<" };
                let _ = writeln!(
                    out,
                    "{}for (long long {} = {}; {} {} {}; ++{}) {{",
                    pad,
                    binding,
                    emit_expr(start, env, aliases),
                    binding,
                    cmp,
                    emit_expr(end, env, aliases),
                    binding
                );
                let mut loop_env = env.clone();
                loop_env.insert(binding.clone(), CType::Int);
                for inner in body {
                    emit_stmt(out, inner, &mut loop_env, indent + 1, aliases, function_return_type, temporary_index);
                }
                out.push_str(&format!("{}}}\n", pad));
                if let Some(start_label) = start_label {
                    let _ = writeln!(out, "{}__rorn_end_{}: ;", pad, start_label);
                }
            }
        }
        Stmt::Break { label, .. } => {
            if let Some(label) = label {
                let _ = writeln!(out, "{}goto __rorn_end_{};", pad, c_label(label));
            } else {
                let _ = writeln!(out, "{}break;", pad);
            }
        }
        Stmt::Continue { label, .. } => {
            if let Some(label) = label {
                let _ = writeln!(out, "{}goto {};", pad, c_label(label));
            } else {
                let _ = writeln!(out, "{}continue;", pad);
            }
        }
        Stmt::Block { label, body, .. } => {
            let end = label.as_deref().map(|label| format!("__rorn_end_{}", c_label(label)));
            out.push_str(&format!("{}{{\n", pad));
            let mut block_env = env.clone();
            for inner in body {
                emit_stmt(out, inner, &mut block_env, indent + 1, aliases, function_return_type, temporary_index);
            }
            out.push_str(&format!("{}}}\n", pad));
            if let Some(end) = end {
                let _ = writeln!(out, "{}{}: ;", pad, end);
            }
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
        Expr::Ident(name) if name == "true" => "1".to_string(),
        Expr::Ident(name) if name == "false" => "0".to_string(),
        Expr::Ident(name) => aliases
            .get(&format!("@capture:{}", name))
            .cloned()
            .unwrap_or_else(|| name.clone()),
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
        Expr::Call { callee, args }
            if matches!(callee.as_str(), "move_value" | "borrow" | "borrow_mut" | "non_send")
                && args.len() == 1 =>
        {
            emit_expr(&args[0], env, aliases)
        }
        Expr::Call { callee, args } if callee == "drop" && args.len() == 1 => {
            format!("((void)({}))", emit_expr(&args[0], env, aliases))
        }
        Expr::Call { callee, args } if callee == "arena_scope" && args.len() == 1 => {
            let value = emit_expr(&args[0], env, aliases);
            if is_closure(&args[0]) {
                format!("rorn_call0({}).i64", value)
            } else {
                value
            }
        }
        Expr::Call { callee, args } if env.get(callee) == Some(&CType::Closure) => {
            let rendered_args = if args.is_empty() {
                "NULL".to_string()
            } else {
                format!(
                    "(RornPayload[]){{{}}}",
                    args.iter()
                        .map(|arg| format!("RORN_PAYLOAD({})", emit_expr(arg, env, aliases)))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            format!(
                "({}.call({}.env, {}, {}).i64)",
                callee,
                callee,
                args.len(),
                rendered_args
            )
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
                BinOp::Eq => "==",
                BinOp::NotEq => "!=",
                BinOp::Less => "<",
                BinOp::LessEq => "<=",
                BinOp::Greater => ">",
                BinOp::GreaterEq => ">=",
                BinOp::And => "&&",
                BinOp::Or => "||",
            };
            format!(
                "({} {} {})",
                emit_expr(left, env, aliases),
                symbol,
                emit_expr(right, env, aliases)
            )
        }
        Expr::Range { .. } => "0".to_string(),
        Expr::Tuple(items) => {
            if items.is_empty() {
                "(RornTuple){.len = 0, .items = NULL}".to_string()
            } else {
                format!(
                    "(RornTuple){{.len = {}, .items = (RornPayload[]){{{}}}}}",
                    items.len(),
                    items
                        .iter()
                        .map(|item| format!("RORN_PAYLOAD({})", emit_expr(item, env, aliases)))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
        Expr::Match { scrutinee, arms } => {
            let value = emit_expr(scrutinee, env, aliases);
            let mut result = "0".to_string();
            for arm in arms.iter().rev() {
                let mut arm_aliases = aliases.clone();
                bind_pattern_names(&arm.pattern, &value, &mut arm_aliases);
                let mut condition = emit_pattern_condition(&arm.pattern, &value, &arm_aliases);
                if let Some(guard) = &arm.guard {
                    condition = format!(
                        "({} && {})",
                        condition,
                        emit_expr(guard, env, &arm_aliases)
                    );
                }
                result = format!(
                    "(({}) ? ({}) : ({}))",
                    condition,
                    emit_expr(&arm.body, env, &arm_aliases),
                    result
                );
            }
            result
        }
        Expr::Closure { .. } => {
            let key = body_closure_key(expr);
            let environment = aliases
                .get(&format!("@closure:{}:env", key))
                .cloned()
                .unwrap_or_else(|| "RornClosureEnv".to_string());
            let function = aliases
                .get(&format!("@closure:{}:fn", key))
                .cloned()
                .unwrap_or_else(|| "NULL".to_string());
            let captures = aliases
                .get(&format!("@closure:{}:captures", key))
                .map(|names| {
                    names
                        .split(',')
                        .filter(|name| !name.is_empty())
                        .map(|capture| {
                            let (name, mode) = capture
                                .split_once(':')
                                .unwrap_or((capture, "value"));
                            let value = aliases
                                .get(&format!("@capture:{}", name))
                                .cloned()
                                .unwrap_or_else(|| name.to_string());
                            if mode == "ref" {
                                format!(".{} = &({})", name, value)
                            } else {
                                format!(".{} = {}", name, value)
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let env_init = if captures.is_empty() {
                "0".to_string()
            } else {
                captures
            };
            format!(
                "(RornClosure){{ .env = &({}){{ {} }}, .call = {} }}",
                environment, env_init, function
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
            CType::Option | CType::Result | CType::Closure | CType::Tuple => {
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
        Expr::Call { callee, args }
            if matches!(callee.as_str(), "move_value" | "borrow" | "borrow_mut" | "non_send" | "arena_scope")
                && args.len() == 1 =>
        {
            infer_expr_type(&args[0], env)
        }
        Expr::Call { .. } => CType::Int,
        Expr::Binary { .. } => CType::Int,
        Expr::Range { .. } => CType::Int,
        Expr::Tuple(_) => CType::Tuple,
        Expr::Match { arms, .. } => arms
            .first()
            .map(|arm| infer_expr_type(&arm.body, env))
            .unwrap_or(CType::Unknown),
        Expr::Closure { .. } => CType::Closure,
        Expr::Try(inner) => infer_expr_type(inner, env),
    }
}

fn emit_pattern_condition(
    pattern: &crate::ast::Pattern,
    value: &str,
    aliases: &HashMap<String, String>,
) -> String {
    use crate::ast::Pattern;
    match pattern {
        Pattern::Wildcard | Pattern::Binding(_) => "1".to_string(),
        Pattern::Int(n) => format!("(({}) == {})", value, n),
        Pattern::Str(text) => format!("(strcmp(({}), \"{}\") == 0)", value, escape_c_string(text)),
        Pattern::Bool(expected) => {
            format!("(({}) == {})", value, i32::from(*expected))
        }
        Pattern::Range {
            start,
            end,
            inclusive,
        } => format!(
            "((({}) >= {}) && (({}) {} {}))",
            value,
            start,
            value,
            if *inclusive { "<=" } else { "<" },
            end
        ),
        Pattern::Variant { name, fields } => {
            let tag = aliases.get(&format!("@tag:{}", name)).map(String::as_str)
                .unwrap_or_else(|| match name.as_str() {
                    "None" | "Ok" => "0",
                    "Some" | "Err" => "1",
                    _ => "-1",
                });
            let _ = fields;
            format!("(({}).tag == {})", value, tag)
        }
        Pattern::Or(patterns) => patterns
            .iter()
            .map(|pattern| emit_pattern_condition(pattern, value, aliases))
            .collect::<Vec<_>>()
            .join(" || "),
        Pattern::Struct { fields, .. } => {
            let conditions = fields
                .iter()
                .map(|(name, pattern)| {
                emit_pattern_condition(pattern, &format!("({}).{}", value, name), aliases)
            })
            .collect::<Vec<_>>()
                .join(" && ");
            if conditions.is_empty() {
                "1".to_string()
            } else {
                conditions
            }
        }
        Pattern::Tuple(patterns) => {
            let mut conditions = vec![format!("(({}).len == {})", value, patterns.len())];
            conditions.extend(patterns.iter().enumerate().map(|(index, pattern)| {
                emit_pattern_condition(
                    pattern,
                    &format!("(({}).items[{}].i64)", value, index),
                    aliases,
                )
            }));
            conditions.join(" && ")
        }
    }
}

fn bind_pattern_names(
    pattern: &crate::ast::Pattern,
    value: &str,
    aliases: &mut HashMap<String, String>,
) {
    use crate::ast::Pattern;
    match pattern {
        Pattern::Variant { name, fields } => {
            for (index, field) in fields.iter().enumerate() {
                if let Pattern::Binding(binding) = field {
                    let expression = if matches!(name.as_str(), "Some" | "Ok" | "Err") {
                        format!("({}).value.i64", value)
                    } else {
                        format!("({}).data.{}.field{}", value, name, index)
                    };
                    aliases.insert(format!("@capture:{}", binding), expression);
                } else {
                    bind_pattern_names(field, value, aliases);
                }
            }
        }
        Pattern::Struct { fields, .. } => {
            for (name, pattern) in fields {
                let field_value = format!("({}).{}", value, name);
                if let Pattern::Binding(binding) = pattern {
                    aliases.insert(format!("@capture:{}", binding), field_value);
                } else {
                    bind_pattern_names(pattern, &field_value, aliases);
                }
            }
        }
        Pattern::Tuple(patterns) => {
            for (index, pattern) in patterns.iter().enumerate() {
                let field_value = format!("({}).items[{}].i64", value, index);
                if let Pattern::Binding(binding) = pattern {
                    aliases.insert(format!("@capture:{}", binding), field_value);
                } else {
                    bind_pattern_names(pattern, &field_value, aliases);
                }
            }
        }
        Pattern::Or(patterns) => {
            if let Some(pattern) = patterns.first() {
                bind_pattern_names(pattern, value, aliases);
            }
        }
        Pattern::Wildcard
        | Pattern::Binding(_)
        | Pattern::Int(_)
        | Pattern::Str(_)
        | Pattern::Bool(_)
        | Pattern::Range { .. } => {}
    }
}

fn emit_pattern_bindings(
    out: &mut String,
    pattern: &crate::ast::Pattern,
    value: &str,
    indent: usize,
) {
    use crate::ast::Pattern;
    match pattern {
        Pattern::Variant { name, fields } => {
            for (index, field) in fields.iter().enumerate() {
                let path = if matches!(name.as_str(), "Some" | "Ok" | "Err") {
                    format!("({}).value.i64", value)
                } else {
                    format!("({}).data.{}.field{}", value, name, index)
                };
                emit_pattern_binding(out, field, &path, indent);
            }
        }
        Pattern::Tuple(patterns) => {
            for (index, pattern) in patterns.iter().enumerate() {
                emit_pattern_binding(
                    out,
                    pattern,
                    &format!("({}).items[{}].i64", value, index),
                    indent,
                );
            }
        }
        Pattern::Struct { fields, .. } => {
            for (name, pattern) in fields {
                emit_pattern_binding(out, pattern, &format!("({}).{}", value, name), indent);
            }
        }
        Pattern::Or(patterns) => {
            if let Some(pattern) = patterns.first() {
                emit_pattern_bindings(out, pattern, value, indent);
            }
        }
        Pattern::Wildcard
        | Pattern::Binding(_)
        | Pattern::Int(_)
        | Pattern::Str(_)
        | Pattern::Bool(_)
        | Pattern::Range { .. } => {}
    }
}

fn emit_pattern_binding(out: &mut String, pattern: &crate::ast::Pattern, value: &str, indent: usize) {
    match pattern {
        crate::ast::Pattern::Binding(name) => {
            let pad = "    ".repeat(indent);
            let _ = writeln!(out, "{}long long {} = {};", pad, name, value);
        }
        other => emit_pattern_bindings(out, other, value, indent),
    }
}

fn unlocated(expr: &Expr) -> &Expr {
    match expr {
        Expr::Located { expr, .. } => unlocated(expr),
        other => other,
    }
}

fn is_closure(expr: &Expr) -> bool {
    matches!(unlocated(expr), Expr::Closure { .. })
}

fn c_label(label: &str) -> String {
    format!(
        "__rorn_loop_{}",
        label
            .chars()
            .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
            .collect::<String>()
    )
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
