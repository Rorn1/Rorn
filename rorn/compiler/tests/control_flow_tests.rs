use rorn_compiler::ir::{
    compile_to_rir, decode_header_and_symbols, OP_CLOSURE_BODY, OP_JUMP, OP_JUMP_IF_FALSE,
    OP_MAKE_CLOSURE, OP_MATCH_TAG, OP_MAKE_TUPLE, OP_OR, OP_RANGE,
};
use rorn_compiler::lexer::tokenize;
use rorn_compiler::parser::Parser;
use rorn_compiler::typecheck::check_program;

fn parse(source: &str) -> rorn_compiler::ast::Program {
    Parser::new(tokenize(source).expect("fixture should lex"))
        .parse_program()
        .expect("fixture should parse")
}

#[test]
fn control_flow_fixtures_typecheck_and_encode_deterministically() {
    for source in [
        include_str!("../../tests/control_flow/pass/01_match_enums.ror"),
        include_str!("../../tests/control_flow/pass/02_closures_captures.ror"),
        include_str!("../../tests/control_flow/pass/03_iter_loops.ror"),
        include_str!("../../tests/control_flow/pass/04_question_mark.ror"),
        include_str!("../../tests/control_flow/pass/05_inline_closure.ror"),
    ] {
        let program = parse(source);
        check_program(&program).expect("positive control-flow fixture should type-check");
        let first = compile_to_rir(&program, false);
        let second = compile_to_rir(&program, false);
        assert_eq!(first, second, "control-flow RIR should be deterministic");
        let (_, _, code) =
            decode_header_and_symbols(&first).expect("emitted RIR header should decode");
        assert!(!code.is_empty());
    }

    let match_program = parse(include_str!(
        "../../tests/control_flow/pass/01_match_enums.ror"
    ));
    let match_rir = compile_to_rir(&match_program, false);
    let (_, _, match_code) = decode_header_and_symbols(&match_rir)
        .expect("match RIR header should decode");
    assert!(match_code.contains(&OP_MATCH_TAG));
    assert!(match_code.contains(&OP_MAKE_TUPLE));
    assert!(match_code.contains(&OP_OR));

    let closure_program = parse(include_str!(
        "../../tests/control_flow/pass/02_closures_captures.ror"
    ));
    let closure_rir = compile_to_rir(&closure_program, false);
    let (_, _, closure_code) = decode_header_and_symbols(&closure_rir)
        .expect("closure RIR header should decode");
    assert!(closure_code.contains(&OP_MAKE_CLOSURE));
    assert!(closure_code.contains(&OP_CLOSURE_BODY));
    let c_source = rorn_compiler::codegen_c::emit_c(&closure_program);
    assert!(c_source.contains("ClosureEnv__main__0"));
    assert!(c_source.contains("ClosureEnv__main__1"));
    let inline_closure_program = parse(include_str!(
        "../../tests/control_flow/pass/05_inline_closure.ror"
    ));
    let inline_c_source = rorn_compiler::codegen_c::emit_c(&inline_closure_program);
    assert!(inline_c_source.contains("ClosureEnv__main__0"));

    let loop_program = parse(include_str!(
        "../../tests/control_flow/pass/03_iter_loops.ror"
    ));
    let loop_rir = compile_to_rir(&loop_program, false);
    let (_, _, loop_code) = decode_header_and_symbols(&loop_rir)
        .expect("loop RIR header should decode");
    assert!(loop_code.contains(&OP_JUMP));
    assert!(loop_code.contains(&OP_JUMP_IF_FALSE));
    assert!(loop_code.contains(&OP_RANGE));
}

#[test]
fn malformed_match_and_try_fixtures_have_span_diagnostics() {
    for source in [
        include_str!("../../tests/control_flow/fail/01_non_exhaustive_match.ror"),
        include_str!("../../tests/control_flow/fail/02_unreachable_arm.ror"),
        include_str!("../../tests/control_flow/fail/03_bad_try_return_type.ror"),
    ] {
        let program = parse(source);
        let diagnostics =
            check_program(&program).expect_err("negative control-flow fixture must fail");
        assert!(diagnostics
            .iter()
            .all(|diagnostic| diagnostic.line > 0 && diagnostic.col > 0));
    }

}

#[test]
fn continue_skips_labeled_blocks_and_unlabeled_break_requires_a_loop() {
    let nested_continue =
        parse("f main(): i64 { 'outer: loop { 'block: { continue; } break 'outer; } r 0; }");
    check_program(&nested_continue).expect("continue should target the enclosing loop");

    let block_break = parse("f main(): i64 { 'block: { break; } r 0; }");
    let diagnostics = check_program(&block_break)
        .expect_err("an unlabeled break cannot target a labeled block");
    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message.contains("break is not inside")));
}
