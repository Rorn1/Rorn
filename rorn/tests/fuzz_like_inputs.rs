use rorn_compiler::ir::{
    compile_to_rir, decode_header_and_symbols, decode_varint, encode_varint, IrError, IR_VERSION,
    MAGIC,
};
use rorn_compiler::lexer::tokenize;
use rorn_compiler::parser::Parser;

fn try_compile_source(source: &str) -> Result<Vec<u8>, String> {
    let tokens = tokenize(source).map_err(|e| e.to_string())?;
    let program = Parser::new(tokens)
        .parse_program()
        .map_err(|e| e.to_string())?;
    Ok(compile_to_rir(&program, false))
}

#[test]
fn empty_and_comment_only_sources_never_panic() {
    let cases = ["", "   \t\r\n  ", "// only a comment", "// line 1\n// line 2\n"];
    for src in cases {
        let rir = try_compile_source(src).expect("empty/comment input should compile cleanly");
        assert!(rir.len() >= 8);
        assert_eq!(&rir[0..4], &MAGIC);
        let (header, symbols, code) =
            decode_header_and_symbols(&rir).expect("emitted .rir header must decode");
        assert_eq!(header.version, IR_VERSION);
        assert!(symbols.is_empty());
        assert!(code.is_empty());
    }
}

#[test]
fn unclosed_strings_and_bad_escapes_return_errors() {
    let bad_sources = [
        "\"",
        "v s1 = \"unterminated",
        "v s2 = \"line1\nline2\";",
        "v s3 = \"trailing\\",
        "v s4 = \"bad\\qescape\";",
        "f main() { print(\"oops); }",
    ];
    for src in bad_sources {
        assert!(
            tokenize(src).is_err(),
            "expected lex error for malformed string input: {:?}",
            src
        );
    }
}

#[test]
fn unexpected_bytes_and_oversized_integers_return_errors() {
    let huge_int = format!("v x = {};", "9".repeat(120));
    let i64_overflow = "v x = 9223372036854775808;";
    let bad_sources = [
        "\0",
        "@#$%^&",
        "v x = 1; `backtick`",
        "f main() { r 1 + ?; }",
        "f main() { v bad = \"ok\0\"; }",
        i64_overflow,
        huge_int.as_str(),
    ];
    for src in bad_sources {
        // Non-NUL-in-string inputs must produce an error cleanly without panicking.
        let res = try_compile_source(src);
        if !src.contains("\"ok\0\"") {
            assert!(res.is_err(), "expected error for {:?}", src);
        }
    }
}

#[test]
fn truncated_declarations_fail_gracefully() {
    let cases = [
        "f",
        "f main",
        "f main(",
        "f main(a:",
        "f main() {",
        "v",
        "v x",
        "v x:",
        "v x: i =",
        "v x = 1",
        "r",
        "r 1 +",
        "r (1 + 2",
        "call(1, 2",
        "(((",
        ")))",
        "1 + * 2;",
    ];
    for src in cases {
        let res = try_compile_source(src);
        assert!(res.is_err(), "expected parse/lex error for {:?}", src);
    }
}

#[test]
fn unknown_types_are_rejected_by_typechecker() {
    let tokens = tokenize("f main(a: unknown_type) {}").expect("source should lex");
    let program = Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let diagnostics = rorn_compiler::typecheck::check_program(&program)
        .expect_err("unknown parameter type should fail type checking");
    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message.contains("unknown type")));
}

#[test]
fn deeply_nested_parens_and_blocks_do_not_crash() {
    // Kept at bounded depth (64) because Parser v0.1 uses direct recursion
    // without an explicit MAX_PARSE_DEPTH limit.
    let depth = 64usize;
    let nested_expr = format!("f m() {{ r {}1{}; }}", "(".repeat(depth), ")".repeat(depth));
    let rir = try_compile_source(&nested_expr).expect("64-deep parens should parse");
    assert!(decode_header_and_symbols(&rir).is_ok());

    let unclosed_parens = format!("f m() {{ r {}1; }}", "(".repeat(depth));
    assert!(try_compile_source(&unclosed_parens).is_err());

    let deep_args = format!("f m() {{ fn({}); }}", "1,".repeat(depth) + "1");
    assert!(try_compile_source(&deep_args).is_ok());
}

#[test]
fn oversized_and_truncated_varints_return_errors() {
    let mut offset = 0usize;
    assert_eq!(
        decode_varint(&[], &mut offset),
        Err(IrError::UnexpectedEof("truncated varint"))
    );

    // Unterminated continuation byte stream.
    let truncated = [0x80u8, 0x80, 0x80];
    let mut off = 0usize;
    assert_eq!(
        decode_varint(&truncated, &mut off),
        Err(IrError::UnexpectedEof("truncated varint"))
    );

    // 10th byte with value > 1 overflows u64 at shift == 63.
    let overflow_10th = [0x80u8, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x02];
    let mut off2 = 0usize;
    assert_eq!(
        decode_varint(&overflow_10th, &mut off2),
        Err(IrError::VarintOverflow)
    );

    // 11-byte continuation stream overflows shift > 63.
    let overflow_11 = [0xFFu8; 11];
    let mut off3 = 0usize;
    assert_eq!(
        decode_varint(&overflow_11, &mut off3),
        Err(IrError::VarintOverflow)
    );

    // Boundary check: u64::MAX round-trips cleanly.
    let mut encoded = Vec::new();
    encode_varint(u64::MAX, &mut encoded);
    let mut off4 = 0usize;
    assert_eq!(decode_varint(&encoded, &mut off4), Ok(u64::MAX));
    assert_eq!(off4, encoded.len());
}

#[test]
fn invalid_rir_headers_and_symbol_tables_are_rejected() {
    // Shorter than 8-byte header.
    for len in 0..8usize {
        let short = vec![0x52u8; len];
        assert!(matches!(
            decode_header_and_symbols(&short),
            Err(IrError::UnexpectedEof(_))
        ));
    }

    // Bad magic bytes.
    let mut bad_magic = Vec::new();
    bad_magic.extend_from_slice(b"NOPE");
    bad_magic.extend_from_slice(&IR_VERSION.to_le_bytes());
    bad_magic.extend_from_slice(&0u16.to_le_bytes());
    assert_eq!(
        decode_header_and_symbols(&bad_magic),
        Err(IrError::InvalidMagic)
    );

    // Unsupported versions.
    for bad_ver in [0u16, 2, 99, u16::MAX] {
        let mut buf = Vec::new();
        buf.extend_from_slice(&MAGIC);
        buf.extend_from_slice(&bad_ver.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        assert_eq!(
            decode_header_and_symbols(&buf),
            Err(IrError::UnsupportedVersion(bad_ver))
        );
    }

    // Unsupported flags.
    for bad_flags in [2u16, 99, u16::MAX] {
        let mut buf = Vec::new();
        buf.extend_from_slice(&MAGIC);
        buf.extend_from_slice(&IR_VERSION.to_le_bytes());
        buf.extend_from_slice(&bad_flags.to_le_bytes());
        assert_eq!(
            decode_header_and_symbols(&buf),
            Err(IrError::UnsupportedFlags(bad_flags))
        );
    }

    // Huge symbol count must fail promptly with UnexpectedEof instead of allocating.
    let mut huge_count = Vec::new();
    huge_count.extend_from_slice(&MAGIC);
    huge_count.extend_from_slice(&IR_VERSION.to_le_bytes());
    huge_count.extend_from_slice(&0u16.to_le_bytes());
    encode_varint(u64::MAX, &mut huge_count);
    assert!(matches!(
        decode_header_and_symbols(&huge_count),
        Err(IrError::UnexpectedEof(_))
    ));

    // Huge symbol length overflowing offset + len.
    let mut huge_len = Vec::new();
    huge_len.extend_from_slice(&MAGIC);
    huge_len.extend_from_slice(&IR_VERSION.to_le_bytes());
    huge_len.extend_from_slice(&0u16.to_le_bytes());
    encode_varint(1, &mut huge_len);
    encode_varint(u64::MAX, &mut huge_len);
    assert!(matches!(
        decode_header_and_symbols(&huge_len),
        Err(IrError::VarintOverflow | IrError::UnexpectedEof(_))
    ));

    // Invalid UTF-8 bytes in symbol table entry.
    let mut bad_utf8 = Vec::new();
    bad_utf8.extend_from_slice(&MAGIC);
    bad_utf8.extend_from_slice(&IR_VERSION.to_le_bytes());
    bad_utf8.extend_from_slice(&0u16.to_le_bytes());
    encode_varint(1, &mut bad_utf8);
    encode_varint(2, &mut bad_utf8);
    bad_utf8.extend_from_slice(&[0xFF, 0xFE]);
    assert_eq!(
        decode_header_and_symbols(&bad_utf8),
        Err(IrError::InvalidUtf8)
    );
}
