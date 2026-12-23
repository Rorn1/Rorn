pub mod shard_reader;

pub use shard_reader::{QuantTag, ShardHeader, ShardReader, SHARD_HEADER_SIZE, SHARD_MAGIC};

/// Validates raw `.rshard` bytes and returns the decoded `ShardHeader`.
pub fn verify_shard_bytes(bytes: &[u8]) -> Result<ShardHeader, &'static str> {
    ShardHeader::parse(bytes)
}

#[cfg(test)]
mod tests {
    use super::shard_reader::read_payload_slice;
    use super::{verify_shard_bytes, QuantTag, ShardHeader, SHARD_MAGIC};

    #[test]
    fn encode_parse_and_bounds_check_shard() {
        let payload = b"rorn-weights-block-0";
        let bytes = ShardHeader::encode_with_payload(QuantTag::Q8_0, 32, payload);
        assert_eq!(&bytes[0..4], &SHARD_MAGIC);

        let header = verify_shard_bytes(&bytes).expect("valid shard should pass verification");
        assert_eq!(header.quant, QuantTag::Q8_0);
        assert_eq!(header.param_delta, 32);
        assert_eq!(
            read_payload_slice(&bytes, &header, 5, 7).expect("slice read should succeed"),
            b"weights"
        );
        assert!(read_payload_slice(&bytes, &header, 16, 16).is_err());

        // Flip a payload byte and verify CRC-32 catches corruption.
        let mut corrupted = bytes.clone();
        let last = corrupted.len() - 1;
        corrupted[last] ^= 0xFF;
        assert!(verify_shard_bytes(&corrupted).is_err());

        let mut trailing = bytes;
        trailing.push(0);
        assert_eq!(
            verify_shard_bytes(&trailing),
            Err("unexpected trailing bytes after .rshard payload")
        );
    }
}
