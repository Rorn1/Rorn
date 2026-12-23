use crate::ast::{MatchArm, Pattern};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternDiagnostic {
    pub arm_index: usize,
    pub message: String,
}

pub fn check_match(variants: &[String], arms: &[MatchArm]) -> (Vec<PatternDiagnostic>, bool) {
    let mut diagnostics = Vec::new();
    let mut covered_variants = std::collections::HashSet::new();
    let mut covered_literals = std::collections::HashSet::new();
    let mut covered_all = false;

    for (index, arm) in arms.iter().enumerate() {
        let atoms = atoms(&arm.pattern);
        let reachable = !covered_all
            && atoms.iter().any(|atom| match atom {
                Atom::All => true,
                Atom::Variant(name) => !covered_variants.contains(name),
                Atom::Literal(value) => !covered_literals.contains(value),
            });
        if !reachable {
            diagnostics.push(PatternDiagnostic {
                arm_index: index,
                message: "unreachable match arm".to_string(),
            });
        }

        if arm.guard.is_none() {
            for atom in atoms {
                match atom {
                    Atom::All => covered_all = true,
                    Atom::Variant(name) => {
                        covered_variants.insert(name);
                    }
                    Atom::Literal(value) => {
                        covered_literals.insert(value);
                    }
                }
            }
        }
    }

    let exhaustive = covered_all
        || (!variants.is_empty()
            && variants.iter().all(|variant| covered_variants.contains(variant)))
        || (variants.is_empty()
            && covered_literals.contains("true")
            && covered_literals.contains("false"));
    (diagnostics, exhaustive)
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Atom {
    All,
    Variant(String),
    Literal(String),
}

fn atoms(pattern: &Pattern) -> Vec<Atom> {
    match pattern {
        Pattern::Wildcard | Pattern::Binding(_) => vec![Atom::All],
        Pattern::Int(value) => vec![Atom::Literal(format!("int:{value}"))],
        Pattern::Str(value) => vec![Atom::Literal(format!("str:{value}"))],
        Pattern::Bool(value) => vec![Atom::Literal(value.to_string())],
        Pattern::Range {
            start,
            end,
            inclusive,
        } => vec![Atom::Literal(format!(
            "range:{start}:{end}:{inclusive}"
        ))],
        Pattern::Variant { name, fields } if fields.iter().all(irrefutable) => {
            vec![Atom::Variant(name.clone())]
        }
        Pattern::Tuple(items) if items.iter().all(irrefutable) => vec![Atom::All],
        Pattern::Struct { fields, .. } if fields.iter().all(|(_, pattern)| irrefutable(pattern)) => {
            vec![Atom::All]
        }
        Pattern::Variant { .. } | Pattern::Tuple(_) | Pattern::Struct { .. } => Vec::new(),
        Pattern::Or(patterns) => patterns.iter().flat_map(atoms).collect(),
    }
}

fn irrefutable(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::Wildcard | Pattern::Binding(_) => true,
        Pattern::Or(patterns) => patterns.iter().any(irrefutable),
        Pattern::Tuple(patterns) => patterns.iter().all(irrefutable),
        Pattern::Struct { fields, .. } => fields.iter().all(|(_, pattern)| irrefutable(pattern)),
        Pattern::Variant { fields, .. } => fields.iter().all(irrefutable),
        Pattern::Int(_) | Pattern::Str(_) | Pattern::Bool(_) | Pattern::Range { .. } => false,
    }
}