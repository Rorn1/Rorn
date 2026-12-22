use rorn_compiler::codegen_c;
use rorn_compiler::ir::{
    self, decode_header_and_symbols, decode_varint, decode_zigzag, encode_varint, encode_zigzag,
    SymbolTable, FLAG_DEFAULT, FLAG_STRIPPED, MAGIC, OP_ADD, OP_CONST_INT, OP_DIV, OP_MUL, OP_RET,
    OP_STORE_VAR, OP_SUB,
};
use rorn_compiler::lexer::{self, TokenKind};
use rorn_compiler::parser::Parser;

const HELLO_ROR: &str = include_str!("../../examples/hello.ror");

#[test]
fn lex_var_decl_exact_tokens() {
    let tokens = lexer::tokenize("v msg = \"Hi\";").expect("lexing should succeed");
    let kinds: Vec<TokenKind> = tokens.into_iter().map(|t| t.kind).collect();
    assert_eq!(
        kinds,
        vec![
            TokenKind::Var,
            TokenKind::Ident("msg".to_string()),
            TokenKind::Equal,
            TokenKind::Str("Hi".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn parse_hello_ror_succeeds() {
    let tokens = lexer::tokenize(HELLO_ROR).expect("lexing hello.ror should succeed");
    let program = Parser::new(tokens)
        .parse_program()
        .expect("parsing hello.ror should succeed");
    assert_eq!(program.statements.len(), 1);
}

#[test]
fn hello_ror_rir_magic_and_size_comparison() {
    let tokens = lexer::tokenize(HELLO_ROR).expect("lexing hello.ror should succeed");
    let program = Parser::new(tokens)
        .parse_program()
        .expect("parsing hello.ror should succeed");

    let rir_default = ir::compile_to_rir(&program, false);
    let rir_stripped = ir::compile_to_rir(&program, true);
    let c_code = codegen_c::emit_c(&program);

    assert!(rir_default.len() >= 8);
    assert_eq!(&rir_default[0..4], &MAGIC);
    assert_eq!(&rir_default[0..4], &[0x52, 0x4F, 0x52, 0x49]);
    assert_eq!(&rir_stripped[0..4], &MAGIC);

    let (hdr_def, syms_def, stream_def) =
        decode_header_and_symbols(&rir_default).expect("decoding default .rir should succeed");
    assert_eq!(hdr_def.version, ir::IR_VERSION);
    assert_eq!(hdr_def.flags, FLAG_DEFAULT);
    assert_eq!(syms_def.entries(), &["Hello Rorn", "msg", "print"]);
    assert!(!stream_def.is_empty());

    let (hdr_strip, syms_strip, _) =
        decode_header_and_symbols(&rir_stripped).expect("decoding stripped .rir should succeed");
    assert_eq!(hdr_strip.flags, FLAG_STRIPPED);
    assert_eq!(syms_strip.entries(), &["Hello Rorn", "print"]);
    assert!(rir_stripped.len() < rir_default.len());

    assert!(c_code.contains("#include <stdio.h>"));
    assert!(c_code.contains("printf(\"%s\\n\", msg);"));

    println!(
        "[size report] hello.ror: {} bytes | out.rir: {} bytes (stripped: {} bytes) | out.c: {} bytes",
        HELLO_ROR.len(),
        rir_default.len(),
        rir_stripped.len(),
        c_code.len()
    );
}

#[test]
fn varint_and_zigzag_round_trip() {
    let unsigned_cases = [0u64, 1, 127, 128, 300, 16_384, 1_000_000, u64::MAX];
    for &val in &unsigned_cases {
        let mut buf = Vec::new();
        encode_varint(val, &mut buf);
        let mut offset = 0;
        let decoded = decode_varint(&buf, &mut offset).expect("varint decode should succeed");
        assert_eq!(decoded, val);
        assert_eq!(offset, buf.len());
    }

    let signed_cases = [i64::MIN, -1_000_000, -64, -1, 0, 1, 64, 1_000_000, i64::MAX];
    for &val in &signed_cases {
        assert_eq!(decode_zigzag(encode_zigzag(val)), val);
    }
}

#[test]
fn symbol_table_deduplicates_identifiers() {
    let mut table = SymbolTable::new();
    let first = table.intern("msg");
    let second = table.intern("print");
    let third = table.intern("msg");
    assert_eq!(first, 0);
    assert_eq!(second, 1);
    assert_eq!(third, 0);
    assert_eq!(table.len(), 2);
}

#[test]
fn operator_precedence_ir_and_c_codegen() {
    let src = "f main() { v x: i = 2 + 3 * 4 - 8 / 2; print(x); r x; }";
    let tokens = lexer::tokenize(src).expect("lexing should succeed");
    let program = Parser::new(tokens)
        .parse_program()
        .expect("parsing should succeed");
    let rir = ir::compile_to_rir(&program, false);
    let (_, _, stream) = decode_header_and_symbols(&rir).expect("IR decode should succeed");

    assert!(stream.contains(&OP_CONST_INT));
    assert!(stream.contains(&OP_STORE_VAR));
    assert!(stream.contains(&OP_MUL));
    assert!(stream.contains(&OP_DIV));
    assert!(stream.contains(&OP_ADD));
    assert!(stream.contains(&OP_SUB));
    assert!(stream.contains(&OP_RET));

    let c_code = codegen_c::emit_c(&program);
    assert!(c_code.contains("long long x = ((2 + (3 * 4)) - (8 / 2));"));
    assert!(c_code.contains("printf(\"%lld\\n\", (long long)(x));"));
}

#[test]
fn lexer_reports_line_and_column_on_error() {
    let err = lexer::tokenize("v x = \"unterminated").expect_err("should fail on open string");
    assert_eq!(err.line, 1);
    assert_eq!(err.col, 7);
}
