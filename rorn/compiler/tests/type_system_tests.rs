use rorn_compiler::ir::{compile_to_rir, decode_header_and_symbols};
use rorn_compiler::ir::OP_TRY;
use rorn_compiler::lexer::tokenize;
use rorn_compiler::mono::{mangle_name, monomorphize};
use rorn_compiler::parser::Parser;
use rorn_compiler::typecheck::check_program;

fn parse(source: &str) -> rorn_compiler::ast::Program {
    Parser::new(tokenize(source).expect("source should lex"))
        .parse_program()
        .expect("source should parse")
}

#[test]
fn generic_call_is_checked_and_monomorphized_deterministically() {
    let program = parse(
        "f identity<T>(value: T): T { r value; } \
         f main(): i64 { r identity(7); }",
    );
    check_program(&program).expect("identity call should infer i64");
    let instances = monomorphize(&program);
    assert_eq!(instances.len(), 1);
    assert_eq!(instances[0].mangled_name, "identity__i64");
    assert_eq!(mangle_name("identity", &["i64".into()]), "identity__i64");

    let rir = compile_to_rir(&program, false);
    let (_, symbols, _) = decode_header_and_symbols(&rir).expect("emitted RIR should decode");
    assert!(symbols.entries().iter().any(|name| name == "identity__i64"));
}

#[test]
fn type_mismatches_have_source_location_diagnostics() {
    let program = parse("f main(): i64 {\n  r \"wrong\";\n}");
    let diagnostics = check_program(&program).expect_err("wrong return type must fail");
    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic.line == 2 && diagnostic.col == 5));
}

#[test]
fn nested_builtin_generic_types_round_trip_through_typechecking() {
    let program = parse(
        "f wrap<T>(value: T): Option<T> { r Some(value); } \
         f main(): i64 { v wrapped: Option<i64> = wrap(2); r 0; }",
    );
    check_program(&program).expect("Option<T> should be inferred and unified");

    let result_program = parse(include_str!("../../tests/typecheck/pass/04_option_result.ror"));
    let rir = compile_to_rir(&result_program, false);
    let (_, _, instructions) = decode_header_and_symbols(&rir).expect("RIR should decode");
    assert!(instructions.contains(&OP_TRY));
}

#[test]
fn generic_struct_and_enum_specializations_are_named_deterministically() {
    let program = parse(include_str!("../../tests/typecheck/pass/02_generics.ror"));
    let instances = monomorphize(&program);
    assert!(instances.iter().any(|instance| {
        instance.kind == rorn_compiler::mono::MonoKind::Struct
            && instance.mangled_name == "Box__i64"
    }));
    assert!(instances.iter().any(|instance| {
        instance.kind == rorn_compiler::mono::MonoKind::Enum
            && instance.mangled_name == "Wrapped__i64"
    }));
    assert!(instances.iter().any(|instance| {
        instance.kind == rorn_compiler::mono::MonoKind::Function
            && instance.mangled_name == "wrap__i64"
    }));
    let c_source = rorn_compiler::codegen_c::emit_c(&program);
    assert!(c_source.contains("typedef struct Box__i64"));
    assert!(c_source.contains("typedef struct Wrapped__i64"));
    assert!(c_source.contains("int tag;"));
}

#[test]
fn option_codegen_uses_a_tagged_union_and_constructor() {
    let program = parse(
        "f maybe(value: i64): Option<i64> { r Some(value); } \
         f main(): i64 { v result: Option<i64> = maybe(3); r 0; }",
    );
    check_program(&program).expect("Option constructor should type-check");
    let c_source = rorn_compiler::codegen_c::emit_c(&program);
    assert!(c_source.contains("typedef struct { int tag; RornPayload value; } RornOption;"));
    assert!(c_source.contains("rorn_option_some(value)"));
}

#[test]
fn trait_implementation_signatures_must_match() {
    let program = parse(
        "trait Display { f display(self): str; } \
         impl Display for i64 { f display(self): i64 { r 0; } } \
         f main(): i64 { r 0; }",
    );
    let diagnostics = check_program(&program).expect_err("wrong trait method return must fail");
    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message.contains("return type does not match trait")));
}
