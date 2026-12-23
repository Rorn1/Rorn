use crate::ast::{Program, Stmt};
use crate::ir;
use crate::modules::ModuleUnit;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkError(pub String);

impl std::fmt::Display for LinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LinkError {}

pub fn link_modules(units: &[ModuleUnit], strip_debug: bool) -> Result<Vec<u8>, LinkError> {
    validate_modules(units)?;
    let mut ordered = units.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|unit| unit.path.to_string_lossy().replace('\\', "/"));
    let mut statements = Vec::new();
    for unit in ordered {
        for statement in &unit.program.statements {
            statements.push(statement.clone());
        }
    }
    let program = Program { statements };
    Ok(ir::compile_to_rir(&program, strip_debug))
}

pub fn validate_modules(units: &[ModuleUnit]) -> Result<(), LinkError> {
    let mut ordered = units.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|unit| unit.path.to_string_lossy().replace('\\', "/"));
    let mut definitions = HashMap::<String, (String, usize, usize)>::new();
    for unit in ordered {
        for statement in &unit.program.statements {
            let (name, line, col) = match statement {
                Stmt::FnDecl { name, line, col, .. }
                | Stmt::StructDecl { name, line, col, .. }
                | Stmt::EnumDecl { name, line, col, .. }
                | Stmt::TraitDecl { name, line, col, .. } => (name, *line, *col),
                _ => continue,
            };
            if let Some((previous_path, previous_line, previous_col)) = definitions.insert(
                name.clone(),
                (unit.path.to_string_lossy().into_owned(), line, col),
            ) {
                return Err(LinkError(format!(
                    "duplicate linked definition '{}' at {}:{}:{} conflicts with {}:{}:{}",
                    name,
                    unit.path.display(),
                    line,
                    col,
                    previous_path,
                    previous_line,
                    previous_col
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::link_modules;
    use crate::ast::{Program, Stmt};
    use crate::modules::ModuleUnit;
    use std::collections::HashSet;
    use std::path::PathBuf;

    fn unit(path: &str, line: usize) -> ModuleUnit {
        ModuleUnit {
            path: PathBuf::from(path),
            name: path.to_string(),
            program: Program {
                statements: vec![Stmt::FnDecl {
                    name: "shared".to_string(),
                    generics: Vec::new(),
                    params: Vec::new(),
                    return_type: None,
                    body: Vec::new(),
                    line,
                    col: 3,
                }],
            },
            exports: HashSet::new(),
            crate_exports: HashSet::new(),
        }
    }

    #[test]
    fn conflicting_definitions_report_both_source_locations() {
        let error = link_modules(&[unit("a.ror", 2), unit("b.ror", 7)], false)
            .expect_err("duplicate linked declarations must be rejected");
        assert!(error.0.contains("a.ror:2:3"));
        assert!(error.0.contains("b.ror:7:3"));
    }
}
