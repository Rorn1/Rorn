use rorn_compiler::borrowck;
use rorn_compiler::concurrency;
use rorn_compiler::ir::{self, OP_ARENA_SCOPE, OP_ARENA_SCOPE_END, OP_DROP_VALUE};
use rorn_compiler::lexer;
use rorn_compiler::parser::Parser;

fn parse(source: &str) -> rorn_compiler::ast::Program {
    let tokens = lexer::tokenize(source).expect("source should tokenize");
    Parser::new(tokens)
        .parse_program()
        .expect("source should parse")
}

#[test]
fn cleanup_plan_uses_reverse_declaration_order() {
    let program = parse("f main(): i64 { v first = 1; v second = 2; r 0; }");
    let plan = borrowck::check_program(&program).expect("ownership checks should pass");
    assert_eq!(plan.scopes.len(), 1);
    assert_eq!(plan.scopes[0].variables, ["second", "first"]);
}

#[test]
fn rir_encodes_explicit_drop_and_arena_scope_markers() {
    let program = parse(
        "f main(): i64 { v value = 1; drop(value); r arena_scope(2); }",
    );
    let bytes = ir::compile_to_rir(&program, false);
    let (_, _, code) = ir::decode_header_and_symbols(&bytes).expect("RIR should decode");
    assert!(code.contains(&OP_DROP_VALUE));
    assert!(code.contains(&OP_ARENA_SCOPE));
    assert!(code.contains(&OP_ARENA_SCOPE_END));
}

#[test]
fn unjoined_task_handles_are_rejected_at_scope_exit() {
    let program = parse("f main(): i64 { v task = spawn(1); r 0; }");
    let diagnostics = concurrency::check_program(&program)
        .expect_err("unjoined task handle should be rejected");
    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message.contains("not joined")));
}

#[test]
fn conditional_join_does_not_discharge_task_on_every_path() {
    let program = parse(
        "f main(): i64 { v task = spawn(1); if true { join(task); } r 0; }",
    );
    let diagnostics = concurrency::check_program(&program)
        .expect_err("conditional join should not prove the task is joined");
    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message.contains("not joined")));
}
