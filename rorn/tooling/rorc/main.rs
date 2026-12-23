use rorn_compiler::{borrowck, codegen_c, concurrency, linker_rir, modules, typecheck};
use rorn_compiler::{lexer, parser::Parser};
use rorn_fmt_lsp::diagnostics::{diagnostics_json, Diagnostic};
use std::env;
use std::fs;
use std::io;
use std::path::Path;
use std::process;

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  rorc check <file.ror> [--lock <path>]");
    eprintln!("  rorc check <file.ror> [--diagnostics-json] [--lock <path>]");
    eprintln!("  rorc test <file.ror> [--lock <path>]");
    eprintln!("  rorc build <file.ror> [--emit-rir <out.rir>] [--strip] [--lock <path>]");
    eprintln!("  rorc emit-c <file.ror> -o <out.c> [--lock <path>]");
    eprintln!("  rorc fmt [--check] [--diff] [--diagnostics-json] <file.ror>");
    eprintln!("  rorc lsp");
}

fn parse_build_args(
    args: &[String],
    default_out: &str,
    allow_strip: bool,
    allow_emit_rir: bool,
) -> Result<(String, String, bool, Option<String>), String> {
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut lock: Option<String> = None;
    let mut strip = false;
    let mut i = 0;

    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--emit-rir" if args[i] == "-o" || allow_emit_rir => {
                i += 1;
                if i >= args.len() {
                    return Err(format!("missing output path after '{}'", args[i - 1]));
                }
                output = Some(args[i].clone());
            }
            "--strip" if allow_strip => strip = true,
            "--lock" => {
                i += 1;
                if i >= args.len() {
                    return Err("missing lockfile path after '--lock'".to_string());
                }
                lock = Some(args[i].clone());
            }
            arg if input.is_none() => input = Some(arg.to_string()),
            other => return Err(format!("unexpected argument '{}'", other)),
        }
        i += 1;
    }

    let input_path = input.ok_or_else(|| "missing input .ror file path".to_string())?;
    let output_path = output.unwrap_or_else(|| default_out.to_string());
    Ok((input_path, output_path, strip, lock))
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

fn load_and_parse(path: &str, lock: Option<&Path>) -> Result<(String, modules::Project), String> {
    let source =
        fs::read_to_string(path).map_err(|e| format!("failed to read '{}': {}", path, e))?;
    let project = modules::load_project(path, lock).map_err(|error| error.to_string())?;
    linker_rir::validate_modules(&project.modules).map_err(|error| error.to_string())?;
    typecheck::check_program(&project.program).map_err(|diagnostics| {
        diagnostics
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    borrowck::check_program(&project.program).map_err(|diagnostics| {
        diagnostics
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    concurrency::check_program(&project.program).map_err(|diagnostics| {
        diagnostics
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    Ok((source, project))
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
            let (input, lock, diagnostics_json_mode) = parse_check_args(&args[2..])?;
            let source = fs::read_to_string(&input)
                .map_err(|error| format!("failed to read '{}': {}", input, error))?;
            if diagnostics_json_mode {
                let diagnostics = parse_diagnostics(&input, &source);
                if !diagnostics.is_empty() {
                    println!("{}", diagnostics_json(&diagnostics));
                    return Err("diagnostics emitted".to_string());
                }
            }
            let (source, _project) =
                match load_and_parse(&input, lock.as_deref().map(Path::new)) {
                    Ok(result) => result,
                    Err(error) if diagnostics_json_mode => {
                        let diagnostic = Diagnostic::error(
                            &input,
                            1,
                            1,
                            "RORN-CHECK-001",
                            error,
                            "cli",
                        );
                        println!("{}", diagnostics_json(&[diagnostic]));
                        return Err("diagnostics emitted".to_string());
                    }
                    Err(error) => return Err(error),
                };
            println!("OK: {} ({} bytes)", input, source.len());
            Ok(())
        }
        "test" => {
            let (input, lock, _) = parse_check_args(&args[2..])?;
            let (source, _) = load_and_parse(&input, lock.as_deref().map(Path::new))?;
            println!("OK: test target {} ({} bytes)", input, source.len());
            Ok(())
        }
        "fmt" => run_fmt(&args[2..]),
        "lsp" => {
            if args.len() != 2 {
                return Err("usage: rorc lsp (JSON-RPC over stdio)".to_string());
            }
            rorn_fmt_lsp::lsp_server::serve(io::stdin().lock(), io::stdout().lock())
        }
        "build" => {
            let (input_path, output_path, strip, lock) =
                parse_build_args(&args[2..], "out.rir", true, true)?;
            let (source, project) =
                load_and_parse(&input_path, lock.as_deref().map(Path::new))?;
            let rir_bytes = linker_rir::link_modules(&project.modules, strip)
                .map_err(|error| error.to_string())?;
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
                "Built and linked {} -> {} (.ror: {} bytes, .rir: {} bytes, saved: {:.1}%, stripped: {})",
                input_path, output_path, src_len, rir_len, pct, strip
            );
            Ok(())
        }
        "emit-c" => {
            let (input_path, output_path, _, lock) =
                parse_build_args(&args[2..], "out.c", false, false)?;
            let (source, project) =
                load_and_parse(&input_path, lock.as_deref().map(Path::new))?;
            let c_code = codegen_c::emit_c(&project.program);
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

fn parse_check_args(args: &[String]) -> Result<(String, Option<String>, bool), String> {
    let mut input = None;
    let mut lock = None;
    let mut diagnostics_json = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--diagnostics-json" => diagnostics_json = true,
            "--lock" => {
                index += 1;
                lock = Some(
                    args.get(index)
                        .ok_or_else(|| "missing lockfile path after '--lock'".to_string())?
                        .clone(),
                );
            }
            arg if input.is_none() => input = Some(arg.to_string()),
            other => return Err(format!("unexpected argument '{}'", other)),
        }
        index += 1;
    }
    Ok((
        input.ok_or_else(|| "missing input .ror file path".to_string())?,
        lock,
        diagnostics_json,
    ))
}

fn parse_diagnostics(file: &str, source: &str) -> Vec<Diagnostic> {
    match lexer::tokenize(source) {
        Ok(tokens) => {
            let (program, errors) = Parser::new(tokens).parse_program_recovering();
            let mut diagnostics = errors
                .into_iter()
                .map(|error| {
                    Diagnostic::error(
                        file,
                        error.line,
                        error.col,
                        "RORN-PARSE-001",
                        error.message,
                        "parser",
                    )
                })
                .collect::<Vec<_>>();
            if diagnostics.is_empty() {
                if let Err(errors) = typecheck::check_program(&program) {
                    diagnostics.extend(errors.into_iter().map(|error| {
                        Diagnostic::error(
                            file,
                            error.line,
                            error.col,
                            "RORN-TYPE-001",
                            error.message,
                            "typecheck",
                        )
                    }));
                } else {
                    if let Err(errors) = borrowck::check_program(&program) {
                        diagnostics.extend(errors.into_iter().map(|error| {
                            Diagnostic::error(
                                file,
                                error.line,
                                error.col,
                                "RORN-BORROW-001",
                                error.message,
                                "borrowck",
                            )
                        }));
                    }
                    if let Err(errors) = concurrency::check_program(&program) {
                        diagnostics.extend(errors.into_iter().map(|error| {
                            Diagnostic::error(
                                file,
                                error.line,
                                error.col,
                                "RORN-CONCURRENCY-001",
                                error.message,
                                "concurrency",
                            )
                        }));
                    }
                }
            }
            diagnostics
        }
        Err(error) => vec![Diagnostic::error(
            file,
            error.line,
            error.col,
            "RORN-LEX-001",
            error.message,
            "lexer",
        )],
    }
}

fn run_fmt(args: &[String]) -> Result<(), String> {
    let mut check = false;
    let mut show_diff = false;
    let mut diagnostics_json_mode = false;
    let mut file = None;
    for arg in args {
        match arg.as_str() {
            "--check" => check = true,
            "--diff" => show_diff = true,
            "--diagnostics-json" => diagnostics_json_mode = true,
            _ if file.is_none() => file = Some(arg.as_str()),
            _ => return Err(format!("unexpected fmt argument '{}'", arg)),
        }
    }
    let path = file.ok_or_else(|| "missing input .ror file path".to_string())?;
    if show_diff && !check {
        return Err("--diff requires --check".to_string());
    }
    let original = fs::read_to_string(path)
        .map_err(|error| format!("failed to read '{}': {}", path, error))?;
    let formatted = match rorn_fmt_lsp::formatter::format(&original) {
        Ok(formatted) => formatted,
        Err(error) if diagnostics_json_mode => {
            let (line, col) = line_col_at_byte(&original, error.offset);
            let diagnostic = Diagnostic::error(
                path,
                line,
                col,
                "RORN-FMT-001",
                error.to_string(),
                "fmt",
            );
            println!("{}", diagnostics_json(&[diagnostic]));
            return Err("diagnostics emitted".to_string());
        }
        Err(error) => return Err(error.to_string()),
    };
    if check {
        if original != formatted {
            if diagnostics_json_mode {
                let diagnostic = Diagnostic::error(
                    path,
                    1,
                    1,
                    "RORN-FMT-002",
                    "file is not in canonical Rorn format",
                    "fmt",
                )
                .with_hint("run `rorc fmt <file.ror>` to apply formatting");
                println!("{}", diagnostics_json(&[diagnostic]));
            } else if show_diff {
                eprint!("{}", rorn_fmt_lsp::formatter::diff(&original, &formatted));
            } else {
                eprintln!(
                    "{}",
                    rorn_fmt_lsp::formatter::diff(&original, &formatted)
                );
            }
            if diagnostics_json_mode {
                return Err("diagnostics emitted".to_string());
            }
            return Err(format!("{} is not formatted", path));
        }
        println!("OK: {} is formatted", path);
    } else {
        fs::write(path, formatted)
            .map_err(|error| format!("failed to write '{}': {}", path, error))?;
        println!("Formatted {}", path);
    }
    Ok(())
}

fn line_col_at_byte(source: &str, offset: usize) -> (usize, usize) {
    let prefix = &source[..offset.min(source.len())];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let col = prefix
        .rsplit('\n')
        .next()
        .map_or(1, |line| line.chars().count() + 1);
    (line, col)
}

fn main() {
    if let Err(err) = run() {
        if err != "diagnostics emitted" {
            eprintln!("error: {}", err);
        }
        process::exit(1);
    }
}
