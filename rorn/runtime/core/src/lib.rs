pub mod arena;
pub mod channel;
pub mod fallback;
pub mod stdlib;

#[cfg(target_os = "android")]
#[path = "../../targets/android/jni_entry.rs"]
pub mod android_jni;

pub const RUNTIME_VERSION: u32 = 1;

/// Returns the ABI-stable Rorn core runtime version integer.
pub fn runtime_version() -> u32 {
    RUNTIME_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;
    use rorn_compiler::ir::MAGIC;

    #[test]
    fn runtime_version_and_compiler_link_ok() {
        assert_eq!(runtime_version(), 1);
        assert_eq!(MAGIC, [0x52, 0x4F, 0x52, 0x49]);
    }
}
