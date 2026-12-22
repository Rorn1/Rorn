#[cfg(target_os = "android")]
use std::ffi::c_void;
#[cfg(target_os = "android")]
use std::panic::catch_unwind;

/// JNI entrypoint for `com.rorn.runtime.RornNative.runtimeVersion(): Int`.
///
/// Uses `catch_unwind` so Rust panics can never unwind across the JVM/ART boundary.
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn Java_com_rorn_runtime_RornNative_runtimeVersion(
    _env: *mut c_void,
    _class: *mut c_void,
) -> i32 {
    catch_unwind(|| crate::runtime_version() as i32).unwrap_or(-1)
}
