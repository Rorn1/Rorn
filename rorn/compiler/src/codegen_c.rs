use crate::ast::{BinOp, Expr, Param, Program, Stmt};
use std::collections::HashMap;
use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CType {
    Int,
    Float,
    Str,
    Bool,
    Tensor,
    Unknown,
}

impl CType {
    fn from_rorn(name: &str) -> Self {
        match name {
            "i" => CType::Int,
            "f64" => CType::Float,
            "s" => CType::Str,
            "b" => CType::Bool,
            "t" => CType::Tensor,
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
            CType::Unknown => "long long",
        }
    }
}

/// Transpiles a parsed Rorn AST into minimal, portable C99/C11 using `<stdio.h>` only.
pub fn emit_c(program: &Program) -> String {
    let mut out = String::new();
    out.push_str("#include <stdio.h>\n");

    let mut fn_decls = Vec::new();
    let mut top_level_stmts = Vec::new();
    let mut has_main = false;

    for stmt in &program.statements {
        match stmt {
            Stmt::FnDecl { name, .. } => {
                if name == "main" {
                    has_main = true;
                }
                fn_decls.push(stmt);
            }
            other => top_level_stmts.push(other),
        }
    }

    for decl in fn_decls {
        if let Stmt::FnDecl {
            name,
            params,
            return_type,
            body,
        } = decl
        {
            out.push('\n');
            emit_function(&mut out, name, params, return_type.as_deref(), body);
        }
    }

    if !top_level_stmts.is_empty() && !has_main {
        out.push_str("\nint main(void) {\n");
        let mut env = HashMap::new();
        for stmt in top_level_stmts {
            emit_stmt(&mut out, stmt, &mut env, 1);
        }
        out.push_str("    return 0;\n}\n");
    }

    out
}

fn emit_function(
    out: &mut String,
    name: &str,
    params: &[Param],
    return_type: Option<&str>,
    body: &[Stmt],
) {
    let ret_c = match (name, return_type) {
        ("main", None) => "int",
        (_, Some(t)) => CType::from_rorn(t).as_c(),
        (_, None) => "long long",
    };

    let mut env = HashMap::new();
    let params_c = if params.is_empty() {
        "void".to_string()
    } else {
        params
            .iter()
            .map(|p| {
                let ty = p
                    .type_name
                    .as_deref()
                    .map(CType::from_rorn)
                    .unwrap_or(CType::Int);
                env.insert(p.name.clone(), ty);
                format!("{} {}", ty.as_c(), p.name)
            })
            .collect::<Vec<_>>()
            .join(", ")
    };

    let _ = writeln!(out, "{} {}({}) {{", ret_c, name, params_c);
    for stmt in body {
        emit_stmt(out, stmt, &mut env, 1);
    }
    out.push_str("}\n");
}

fn emit_stmt(out: &mut String, stmt: &Stmt, env: &mut HashMap<String, CType>, indent: usize) {
    let pad = "    ".repeat(indent);
    match stmt {
        Stmt::FnDecl {
            name,
            params,
            return_type,
            body,
        } => emit_function(out, name, params, return_type.as_deref(), body),
        Stmt::VarDecl {
            name,
            type_name,
            value,
        } => {
            let ty = type_name
                .as_deref()
                .map(CType::from_rorn)
                .unwrap_or_else(|| infer_expr_type(value, env));
            let rendered = emit_expr(value, env);
            env.insert(name.clone(), ty);
            let _ = writeln!(out, "{}{} {} = {};", pad, ty.as_c(), name, rendered);
        }
        Stmt::Return(Some(expr)) => {
            let rendered = emit_expr(expr, env);
            let _ = writeln!(out, "{}return {};", pad, rendered);
        }
        Stmt::Return(None) => {
            let _ = writeln!(out, "{}return;", pad);
        }
        Stmt::Expr(expr) => {
            let rendered = emit_expr(expr, env);
            let _ = writeln!(out, "{}{};", pad, rendered);
        }
    }
}

fn emit_expr(expr: &Expr, env: &HashMap<String, CType>) -> String {
    match expr {
        Expr::Int(n) => n.to_string(),
        Expr::Str(s) => format!("\"{}\"", escape_c_string(s)),
        Expr::Ident(name) => name.clone(),
        Expr::Call { callee, args } if callee == "print" => emit_print_call(args, env),
        Expr::Call { callee, args } => {
            let rendered_args = args
                .iter()
                .map(|a| emit_expr(a, env))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{}({})", callee, rendered_args)
        }
        Expr::Binary { left, op, right } => {
            let sym = match op {
                BinOp::Add => "+",
                BinOp::Sub => "-",
                BinOp::Mul => "*",
                BinOp::Div => "/",
            };
            format!("({} {} {})", emit_expr(left, env), sym, emit_expr(right, env))
        }
    }
}

fn emit_print_call(args: &[Expr], env: &HashMap<String, CType>) -> String {
    if args.is_empty() {
        return "printf(\"\\n\")".to_string();
    }

    let mut fmt_parts = Vec::with_capacity(args.len());
    let mut rendered_args = Vec::with_capacity(args.len());

    for arg in args {
        let ty = infer_expr_type(arg, env);
        let code = emit_expr(arg, env);
        match ty {
            CType::Str => {
                fmt_parts.push("%s");
                rendered_args.push(code);
            }
            CType::Float => {
                fmt_parts.push("%f");
                rendered_args.push(format!("(double)({})", code));
            }
            CType::Int | CType::Bool | CType::Unknown => {
                fmt_parts.push("%lld");
                rendered_args.push(format!("(long long)({})", code));
            }
            CType::Tensor => {
                fmt_parts.push("%p");
                rendered_args.push(format!("(void*)({})", code));
            }
        }
    }

    format!(
        "printf(\"{}\\n\", {})",
        fmt_parts.join(" "),
        rendered_args.join(", ")
    )
}

fn infer_expr_type(expr: &Expr, env: &HashMap<String, CType>) -> CType {
    match expr {
        Expr::Int(_) => CType::Int,
        Expr::Str(_) => CType::Str,
        Expr::Ident(name) => env.get(name).copied().unwrap_or(CType::Unknown),
        Expr::Call { .. } => CType::Int,
        Expr::Binary { .. } => CType::Int,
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
