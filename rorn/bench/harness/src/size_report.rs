use rorn_compiler::parser::Parser;
use rorn_compiler::{codegen_c, ir, lexer};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SizeMetrics {
    pub ror_bytes: usize,
    pub rir_bytes: usize,
    pub c_bytes: usize,
    pub ratio_rir_to_ror: f64,
}

/// Compiles Rorn source in-memory to `.rir` and portable C99, returning exact uncompressed byte sizes.
pub fn measure_source(src: &str, strip_debug: bool) -> Result<SizeMetrics, String> {
    let tokens = lexer::tokenize(src).map_err(|e| e.to_string())?;
    let program = Parser::new(tokens)
        .parse_program()
        .map_err(|e| e.to_string())?;

    let rir_bytes = ir::compile_to_rir(&program, strip_debug).len();
    let c_bytes = codegen_c::emit_c(&program).len();
    let ror_bytes = src.len();
    let ratio_rir_to_ror = if ror_bytes == 0 {
        0.0
    } else {
        rir_bytes as f64 / ror_bytes as f64
    };

    Ok(SizeMetrics {
        ror_bytes,
        rir_bytes,
        c_bytes,
        ratio_rir_to_ror,
    })
}
