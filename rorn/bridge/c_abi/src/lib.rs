pub mod error;
mod runtime_shim;
pub mod types;

pub use error::RornStatus;
pub use types::RornBuf;

use std::ffi::c_char;

pub const RORN_ABI_VERSION: u32 = 1;

#[no_mangle]
pub extern "C" fn rorn_abi_version() -> u32 {
    RORN_ABI_VERSION
}

#[no_mangle]
pub extern "C" fn rorn_check_src(src: *const c_char, len: usize) -> RornStatus {
    runtime_shim::check_src_safe(src, len)
}

#[no_mangle]
pub extern "C" fn rorn_compile_to_rir(
    src: *const c_char,
    len: usize,
    strip_debug: u8,
    out_buf: *mut RornBuf,
) -> RornStatus {
    runtime_shim::compile_to_rir_safe(src, len, strip_debug, out_buf)
}

#[no_mangle]
pub extern "C" fn rorn_emit_c(
    src: *const c_char,
    len: usize,
    out_buf: *mut RornBuf,
) -> RornStatus {
    runtime_shim::emit_c_safe(src, len, out_buf)
}

#[no_mangle]
pub extern "C" fn rorn_free_buf(buf: RornBuf) {
    runtime_shim::free_buf_safe(buf);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;
    use std::slice;

    const HELLO: &str = "f main() {\n  v msg = \"Hello Rorn\";\n  print(msg);\n  r 0;\n}\n";

    #[test]
    fn abi_version_matches_contract() {
        assert_eq!(rorn_abi_version(), 1);
    }

    #[test]
    fn null_inputs_return_err_null() {
        assert_eq!(rorn_check_src(ptr::null(), 5), RornStatus::ErrNull);
        let mut buf = RornBuf::empty();
        assert_eq!(
            rorn_compile_to_rir(ptr::null(), 5, 0, &mut buf),
            RornStatus::ErrNull
        );
        assert_eq!(
            rorn_compile_to_rir(HELLO.as_ptr().cast(), HELLO.len(), 0, ptr::null_mut()),
            RornStatus::ErrNull
        );
        assert_eq!(
            rorn_emit_c(HELLO.as_ptr().cast(), HELLO.len(), ptr::null_mut()),
            RornStatus::ErrNull
        );
    }

    #[test]
    fn compile_and_emit_round_trip() {
        let src_ptr = HELLO.as_ptr().cast::<c_char>();
        assert_eq!(rorn_check_src(src_ptr, HELLO.len()), RornStatus::Ok);

        let mut rir_buf = RornBuf::empty();
        assert_eq!(
            rorn_compile_to_rir(src_ptr, HELLO.len(), 0, &mut rir_buf),
            RornStatus::Ok
        );
        let rir = unsafe { slice::from_raw_parts(rir_buf.ptr, rir_buf.len) };
        assert!(rir.len() >= 8);
        assert_eq!(&rir[0..4], b"RORI");
        rorn_free_buf(rir_buf);

        let mut c_buf = RornBuf::empty();
        assert_eq!(rorn_emit_c(src_ptr, HELLO.len(), &mut c_buf), RornStatus::Ok);
        let c_bytes = unsafe { slice::from_raw_parts(c_buf.ptr, c_buf.len) };
        let c_text = std::str::from_utf8(c_bytes).expect("C output must be UTF-8");
        assert!(c_text.contains("#include <stdio.h>"));
        assert!(c_text.contains("printf(\"%s\\n\", msg);"));
        rorn_free_buf(c_buf);
    }

    #[test]
    fn free_empty_buf_is_safe() {
        rorn_free_buf(RornBuf::empty());
    }
}
