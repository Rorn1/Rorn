pub mod manifest;
pub mod registry;
pub mod tensor;

#[path = "../../mmap_loader/src/lib.rs"]
pub mod mmap_loader;

#[path = "../../kernels/src/lib.rs"]
pub mod kernels;

#[cfg(test)]
mod tests {
    use super::manifest::{GrowableManifest, ShardEntry};
    use super::registry::ShardRegistry;
    use rorn_runtime::runtime_version;
    use std::path::Path;

    fn sample_shard(id: &str, file: &str, delta: u64, quant: &str, bytes: u64) -> ShardEntry {
        ShardEntry {
            id: id.to_string(),
            file: file.to_string(),
            param_delta: delta,
            quant: quant.to_string(),
            bytes,
        }
    }

    #[test]
    fn cumulative_parameter_growth_across_three_appends() {
        assert_eq!(runtime_version(), 1);

        let mut manifest = GrowableManifest::new("rorn-tiny");
        manifest
            .append_shard(sample_shard("s1", "shard_0001.rshard", 1_024, "f32", 4_124))
            .expect("append 1 should succeed");
        manifest
            .append_shard(sample_shard("s2", "shard_0002.rshard", 2_048, "q8_0", 2_332))
            .expect("append 2 should succeed");
        manifest
            .append_shard(sample_shard("s3", "shard_0003.rshard", 4_096, "q4_0", 2_332))
            .expect("append 3 should succeed");

        assert_eq!(manifest.shards.len(), 3);
        assert_eq!(manifest.total_params, 7_168);

        let json = manifest.to_json();
        let decoded = GrowableManifest::from_json(&json).expect("manifest JSON round-trip failed");
        assert_eq!(decoded, manifest);
    }

    #[test]
    fn registry_rejects_duplicates_and_tracks_active_params() {
        let mut reg = ShardRegistry::new();
        reg.register(sample_shard("s1", "shard_0001.rshard", 512, "q8_0", 604))
            .expect("register s1");
        reg.register(sample_shard("s2", "shard_0002.rshard", 1_024, "q8_0", 1_180))
            .expect("register s2");
        assert!(reg
            .register(sample_shard("s1", "dup.rshard", 128, "f32", 540))
            .is_err());

        assert_eq!(reg.total_params(), 1_536);
        assert_eq!(reg.active_params(), 1_536);

        reg.set_active("s2", false).expect("deactivate s2");
        assert_eq!(reg.total_params(), 1_536);
        assert_eq!(reg.active_params(), 512);
        assert_eq!(reg.active_shards().len(), 1);

        let missing = reg.validate_dir(Path::new("/nonexistent-rorn-shard-dir"));
        assert!(missing.is_err());
    }
}
