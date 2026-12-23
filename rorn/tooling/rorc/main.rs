use rorn_compiler::{borrowck, codegen_c, concurrency, linker_rir, modules, typecheck};
use std::env;
use std::fs;
use std::path::Path;
use std::process;

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  rorc check <file.ror> [--lock <path>]");
    eprintln!("  rorc build <file.ror> [--emit-rir <out.rir>] [--strip] [--lock <path>]");
    eprintln!("  rorc emit-c <file.ror> -o <out.c> [--lock <path>]");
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
            let (input, lock) = parse_check_args(&args[2..])?;
            let (source, _project) = load_and_parse(&input, lock.as_deref().map(Path::new))?;
            println!("OK: {} ({} bytes)", input, source.len());
            Ok(())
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

fn parse_check_args(args: &[String]) -> Result<(String, Option<String>), String> {
    let mut input = None;
    let mut lock = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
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
    ))
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {}", err);
        process::exit(1);
    }
}
