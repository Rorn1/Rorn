use rorn_compiler::ast::Program;
use rorn_compiler::parser::Parser;
use rorn_compiler::{codegen_c, ir, lexer};
use std::env;
use std::fs;
use std::path::Path;
use std::process;

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  rorc check <file.ror>");
    eprintln!("  rorc build <file.ror> -o <out.rir> [--strip]");
    eprintln!("  rorc emit-c <file.ror> -o <out.c>");
}

fn parse_build_args(
    args: &[String],
    default_out: &str,
    allow_strip: bool,
) -> Result<(String, String, bool), String> {
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut strip = false;
    let mut i = 0;

    while i < args.len() {
        match args[i].as_str() {
            "-o" => {
                i += 1;
                if i >= args.len() {
                    return Err("missing output path after '-o'".to_string());
                }
                output = Some(args[i].clone());
            }
            "--strip" if allow_strip => strip = true,
            arg if input.is_none() => input = Some(arg.to_string()),
            other => return Err(format!("unexpected argument '{}'", other)),
        }
        i += 1;
    }

    let input_path = input.ok_or_else(|| "missing input .ror file path".to_string())?;
    let output_path = output.unwrap_or_else(|| default_out.to_string());
    Ok((input_path, output_path, strip))
}

fn write_output(path_str: &str, bytes: &[u8]) -> Result<(), String> {
    let path = Path::new(path_str);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create directory '{}': {}", parent.display(), e))?;
        }
    }
    fs::write(path, bytes).map_err(|e| format!("failed to write '{}': {}", path_str, e))
}

fn load_and_parse(path: &str) -> Result<(String, Program), String> {
    let source =
        fs::read_to_string(path).map_err(|e| format!("failed to read '{}': {}", path, e))?;
    let tokens = lexer::tokenize(&source).map_err(|e| e.to_string())?;
    let program = Parser::new(tokens)
        .parse_program()
        .map_err(|e| e.to_string())?;
    rorn_compiler::typecheck::check_program(&program).map_err(|diagnostics| {
        diagnostics
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    Ok((source, program))
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_usage();
        return Err("no command provided".to_string());
    }

    match args[1].as_str() {
        "-h" | "--help" => {
            print_usage();
            Ok(())
        }
        "check" => {
            if args.len() != 3 {
                print_usage();
                return Err("expected exactly one input file for 'check'".to_string());
            }
            let path = &args[2];
            let (source, _program) = load_and_parse(path)?;
            println!("OK: {} ({} bytes)", path, source.len());
            Ok(())
        }
        "build" => {
            let (input_path, output_path, strip) = parse_build_args(&args[2..], "out.rir", true)?;
            let (source, program) = load_and_parse(&input_path)?;
            let rir_bytes = ir::compile_to_rir(&program, strip);
            write_output(&output_path, &rir_bytes)?;

            let src_len = source.len();
            let rir_len = rir_bytes.len();
            let delta = src_len as isize - rir_len as isize;
            let pct = if src_len > 0 {
                (delta as f64 / src_len as f64) * 100.0
            } else {
                0.0
            };

            println!(
                "Built {} -> {} (.ror: {} bytes, .rir: {} bytes, saved: {:.1}%, stripped: {})",
                input_path, output_path, src_len, rir_len, pct, strip
            );
            Ok(())
        }
        "emit-c" => {
            let (input_path, output_path, _) = parse_build_args(&args[2..], "out.c", false)?;
            let (source, program) = load_and_parse(&input_path)?;
            let c_code = codegen_c::emit_c(&program);
            write_output(&output_path, c_code.as_bytes())?;
            println!(
                "Emitted {} -> {} (.ror: {} bytes, out.c: {} bytes)",
                input_path,
                output_path,
                source.len(),
                c_code.len()
            );
            Ok(())
        }
        other => {
            print_usage();
            Err(format!("unknown command '{}'", other))
        }
    }
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {}", err);
        process::exit(1);
    }
}
