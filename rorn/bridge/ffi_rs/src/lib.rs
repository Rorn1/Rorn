use std::slice;

pub const RORN_OK: i32 = 0;
pub const RORN_ERR_RIR_TRUNCATED: i32 = 1;
pub const RORN_ERR_SHARD_CRC: i32 = 2;
pub const RORN_ERR_MEM_BUDGET: i32 = 3;
pub const RORN_FALLBACK_NATIVE_BRIDGE: i32 = 4;

pub const RORI_MAGIC: [u8; 4] = [0x52, 0x4F, 0x52, 0x49];
pub const RSHD_MAGIC: [u8; 4] = [0x52, 0x53, 0x48, 0x44];
pub const RSHD_HEADER_LEN: usize = 28;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RornStatus {
    Ok = RORN_OK as isize,
    ErrRirTruncated = RORN_ERR_RIR_TRUNCATED as isize,
    ErrShardCrc = RORN_ERR_SHARD_CRC as isize,
    ErrMemBudget = RORN_ERR_MEM_BUDGET as isize,
    FallbackNativeBridge = RORN_FALLBACK_NATIVE_BRIDGE as isize,
}

unsafe fn bytes_from_ptr<'a>(ptr: *const u8, len: usize) -> Option<&'a [u8]> {
    if ptr.is_null() {
        None
    } else if len == 0 {
        Some(&[])
    } else {
        Some(slice::from_raw_parts(ptr, len))
    }
}

pub fn crc32(payload: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in payload {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[no_mangle]
pub extern "C" fn rorn_abi_version() -> u32 {
    1
}

#[no_mangle]
pub extern "C" fn rorn_rir_verify(ptr: *const u8, len: usize) -> i32 {
    let bytes = unsafe { match bytes_from_ptr(ptr, len) {
        Some(bytes) => bytes,
        None => return RORN_ERR_RIR_TRUNCATED,
    }};
    if len < 8 || bytes.len() < 8 {
        return RORN_ERR_RIR_TRUNCATED;
    }
    if &bytes[0..4] != &RORI_MAGIC {
        return RORN_ERR_RIR_TRUNCATED;
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != 1 {
        return RORN_ERR_RIR_TRUNCATED;
    }
    let flags = u16::from_le_bytes([bytes[6], bytes[7]]);
    if flags > 1 {
        return RORN_ERR_RIR_TRUNCATED;
    }
    RORN_OK
}

#[no_mangle]
pub extern "C" fn rorn_shard_append_check(
    ptr: *const u8,
    len: usize,
    max_budget_bytes: usize,
) -> i32 {
    if len > max_budget_bytes {
        return RORN_ERR_MEM_BUDGET;
    }
    let bytes = unsafe { match bytes_from_ptr(ptr, len) {
        Some(bytes) => bytes,
        None => return RORN_ERR_SHARD_CRC,
    }};
    if len < RSHD_HEADER_LEN {
        return RORN_ERR_SHARD_CRC;
    }
    if &bytes[0..4] != &RSHD_MAGIC {
        return RORN_ERR_SHARD_CRC;
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != 1 {
        return RORN_ERR_SHARD_CRC;
    }
    if !matches!(bytes[6], 1 | 2 | 3) {
        return RORN_ERR_SHARD_CRC;
    }
    let payload_len_u64 = u64::from_le_bytes([
        bytes[16], bytes[17], bytes[18], bytes[19],
        bytes[20], bytes[21], bytes[22], bytes[23],
    ]);
    let payload_len = match usize::try_from(payload_len_u64) {
        Ok(payload_len) => payload_len,
        Err(_) => return RORN_ERR_SHARD_CRC,
    };
    let end = match RSHD_HEADER_LEN.checked_add(payload_len) {
        Some(end) => end,
        None => return RORN_ERR_SHARD_CRC,
    };
    if end != len {
        return RORN_ERR_SHARD_CRC;
    }
    if len > max_budget_bytes {
        return RORN_ERR_MEM_BUDGET;
    }
    let flags = bytes[7];
    if flags & 1 != 0 {
        let expected = u32::from_le_bytes([
            bytes[24], bytes[25], bytes[26], bytes[27],
        ]);
        if crc32(&bytes[RSHD_HEADER_LEN..]) != expected {
            return RORN_ERR_SHARD_CRC;
        }
    }
    RORN_OK
}

#[no_mangle]
pub extern "C" fn rorn_free_buffer(ptr: *mut u8, len: usize) {
    if ptr.is_null() {
        return;
    }
    if len == 0 {
        return;
    }
    unsafe {
        let _ = Vec::from_raw_parts(ptr, len, len);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    fn rir_valid() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&RORI_MAGIC);
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes
    }

    fn rshd_valid(payload: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&RSHD_MAGIC);
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.push(1);
        bytes.push(1);
        bytes.extend_from_slice(&32u64.to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        bytes.extend_from_slice(&crc32(payload).to_le_bytes());
        bytes.extend_from_slice(payload);
        bytes
    }

    #[test]
    fn abi_version_is_one() {
        assert_eq!(rorn_abi_version(), 1);
    }

    #[test]
    fn valid_rir_header() {
        let bytes = rir_valid();
        assert_eq!(rorn_rir_verify(bytes.as_ptr(), bytes.len()), RORN_OK);
    }

    #[test]
    fn rir_rejects_truncated_bad_magic_and_bad_version() {
        assert_eq!(rorn_rir_verify(ptr::null(), 0), RORN_ERR_RIR_TRUNCATED);
        assert_eq!(rorn_rir_verify([1u8].as_ptr(), 1), RORN_ERR_RIR_TRUNCATED);
        let mut bad_magic = rir_valid();
        bad_magic[0] = 0;
        assert_eq!(rorn_rir_verify(bad_magic.as_ptr(), bad_magic.len()), RORN_ERR_RIR_TRUNCATED);
        let mut bad_version = rir_valid();
        bad_version[4..6].copy_from_slice(&2u16.to_le_bytes());
        assert_eq!(rorn_rir_verify(bad_version.as_ptr(), bad_version.len()), RORN_ERR_RIR_TRUNCATED);
    }

    #[test]
    fn valid_and_corrupt_shards() {
        let valid = rshd_valid(b"payload");
        assert_eq!(rorn_shard_append_check(valid.as_ptr(), valid.len(), 1024), RORN_OK);

        let mut corrupt = valid.clone();
        corrupt[28] ^= 1;
        assert_eq!(
            rorn_shard_append_check(corrupt.as_ptr(), corrupt.len(), 1024),
            RORN_ERR_SHARD_CRC
        );
        assert_eq!(
            rorn_shard_append_check(valid.as_ptr(), valid.len(), 20),
            RORN_ERR_MEM_BUDGET
        );
    }

    #[test]
    fn shard_rejects_null_and_bad_magic() {
        assert_eq!(
            rorn_shard_append_check(ptr::null(), 0, 1024),
            RORN_ERR_SHARD_CRC
        );
        assert_eq!(
            rorn_shard_append_check(ptr::null(), RSHD_HEADER_LEN, 1024),
            RORN_ERR_SHARD_CRC
        );
        assert_eq!(
            rorn_shard_append_check([0u8; 28].as_ptr(), 28, 1024),
            RORN_ERR_SHARD_CRC
        );
    }

    #[test]
    fn rir_rejects_null_pointer_with_nonzero_length() {
        assert_eq!(rorn_rir_verify(ptr::null(), 8), RORN_ERR_RIR_TRUNCATED);
    }

    #[test]
    fn free_buffer_is_null_safe() {
        rorn_free_buffer(ptr::null_mut(), 0);
    }
}
