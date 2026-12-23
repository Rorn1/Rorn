use crate::ast::{Expr, Param};
use crate::types::TyId;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureMode {
    ByValue,
    ByReference,
    Move,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureCapture {
    pub name: String,
    pub ty: TyId,
    pub mode: CaptureMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureInfo {
    pub environment_name: String,
    pub lifted_function_name: String,
    pub captures: Vec<ClosureCapture>,
}

pub fn analyze_closure(
    function_name: &str,
    closure_index: usize,
    params: &[Param],
    body: &Expr,
    visible_locals: &HashMap<String, TyId>,
) -> ClosureInfo {
    analyze_closure_with_mode(
        function_name,
        closure_index,
        params,
        body,
        visible_locals,
        CaptureMode::ByReference,
    )
}

pub fn analyze_closure_with_mode(
    function_name: &str,
    closure_index: usize,
    params: &[Param],
    body: &Expr,
    visible_locals: &HashMap<String, TyId>,
    mode: CaptureMode,
) -> ClosureInfo {
    let mut used = HashSet::new();
    collect_uses(body, &mut used);
    for param in params {
        used.remove(&param.name);
    }
    let mut names = used
        .into_iter()
        .filter(|name| visible_locals.contains_key(name))
        .collect::<Vec<_>>();
    names.sort();
    let captures = names
        .into_iter()
        .filter_map(|name| {
            visible_locals.get(&name).copied().map(|ty| ClosureCapture {
                name,
                ty,
                mode,
            })
        })
        .collect();
    let suffix = sanitize(function_name);
    ClosureInfo {
        environment_name: format!("ClosureEnv__{}__{}", suffix, closure_index),
        lifted_function_name: format!("ClosureFn__{}__{}", suffix, closure_index),
        captures,
    }
}

fn collect_uses(expr: &Expr, used: &mut HashSet<String>) {
    match expr {
        Expr::Located { expr, .. } | Expr::Try(expr) => collect_uses(expr, used),
        Expr::Ident(name) => {
            used.insert(name.clone());
        }
        Expr::Call { callee, args } => {
            used.insert(callee.clone());
            for arg in args {
                collect_uses(arg, used);
            }
        }
        Expr::Binary { left, right, .. } => {
            collect_uses(left, used);
            collect_uses(right, used);
        }
        Expr::Range { start, end, .. } => {
            collect_uses(start, used);
            collect_uses(end, used);
        }
        Expr::Tuple(items) => {
            for item in items {
                collect_uses(item, used);
            }
        }
        Expr::Match { scrutinee, arms } => {
            collect_uses(scrutinee, used);
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    collect_uses(guard, used);
                }
                collect_uses(&arm.body, used);
            }
        }
        Expr::Closure { params, body, .. } => {
            let mut nested = HashSet::new();
            collect_uses(body, &mut nested);
            for param in params {
                nested.remove(&param.name);
            }
            used.extend(nested);
        }
        Expr::Int(_) | Expr::Str(_) => {}
    }
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect()
}