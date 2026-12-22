use crate::error::RornStatus;
use crate::types::RornBuf;
use rorn_compiler::ast::Program;
use rorn_compiler::parser::Parser;
use rorn_compiler::{codegen_c, ir, lexer};
use std::ffi::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::slice;
use std::str;

fn read_utf8_src<'a>(src: *const c_char, len: usize) -> Result<&'a str, RornStatus> {
    if src.is_null() || len > isize::MAX as usize {
        return Err(RornStatus::ErrNull);
    }
    if len == 0 {
        return Ok("");
    }
    // SAFETY: Caller guarantees `src` is valid for `len` bytes for the duration of the call.
    let bytes = unsafe { slice::from_raw_parts(src.cast::<u8>(), len) };
    str::from_utf8(bytes).map_err(|_| RornStatus::ErrLex)
}

fn parse_source(src: *const c_char, len: usize) -> Result<Program, RornStatus> {
    let text = read_utf8_src(src, len)?;
    let tokens = lexer::tokenize(text).map_err(|_| RornStatus::ErrLex)?;
    Parser::new(tokens)
        .parse_program()
        .map_err(|_| RornStatus::ErrParse)
}

pub(crate) fn check_src_safe(src: *const c_char, len: usize) -> RornStatus {
    catch_unwind(AssertUnwindSafe(|| match parse_source(src, len) {
        Ok(_) => RornStatus::Ok,
        Err(status) => status,
    }))
    .unwrap_or(RornStatus::ErrInternal)
}

pub(crate) fn compile_to_rir_safe(
    src: *const c_char,
    len: usize,
    strip_debug: u8,
    out_buf: *mut RornBuf,
) -> RornStatus {
    if out_buf.is_null() {
        return RornStatus::ErrNull;
    }
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `out_buf` was checked for null above and caller guarantees valid writable memory.
        unsafe {
            *out_buf = RornBuf::empty();
        }
        let program = match parse_source(src, len) {
            Ok(p) => p,
            Err(status) => return status,
        };
        let bytes = ir::compile_to_rir(&program, strip_debug != 0);
        // SAFETY: `out_buf` is valid for writing a `RornBuf`.
        unsafe {
            *out_buf = RornBuf::from_vec(bytes);
        }
        RornStatus::Ok
    }))
    .unwrap_or(RornStatus::ErrInternal)
}

pub(crate) fn emit_c_safe(src: *const c_char, len: usize, out_buf: *mut RornBuf) -> RornStatus {
    if out_buf.is_null() {
        return RornStatus::ErrNull;
    }
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `out_buf` was checked for null above and caller guarantees valid writable memory.
        unsafe {
            *out_buf = RornBuf::empty();
        }
        let program = match parse_source(src, len) {
            Ok(p) => p,
            Err(status) => return status,
        };
        let c_code = codegen_c::emit_c(&program);
        // SAFETY: `out_buf` is valid for writing a `RornBuf`.
        unsafe {
            *out_buf = RornBuf::from_vec(c_code.into_bytes());
        }
        RornStatus::Ok
    }))
    .unwrap_or(RornStatus::ErrInternal)
}

pub(crate) fn free_buf_safe(buf: RornBuf) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Caller transfers ownership of `buf` allocated by this library.
        unsafe {
            buf.free();
        }
    }));
}
