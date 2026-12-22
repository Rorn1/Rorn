use crate::manifest::ShardEntry;
use std::collections::HashSet;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShardRecord {
    pub entry: ShardEntry,
    pub active: bool,
}

/// Tracks registered `.rshard` segments, active/inactive state, and integrity checks.
#[derive(Debug, Default, Clone)]
pub struct ShardRegistry {
    records: Vec<ShardRecord>,
    ids: HashSet<String>,
}

impl ShardRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a shard as active, rejecting duplicate shard IDs.
    pub fn register(&mut self, entry: ShardEntry) -> Result<(), String> {
        if entry.id.is_empty() {
            return Err("shard id must be non-empty".to_string());
        }
        if !self.ids.insert(entry.id.clone()) {
            return Err(format!("duplicate shard id '{}'", entry.id));
        }
        self.records.push(ShardRecord {
            entry,
            active: true,
        });
        Ok(())
    }

    /// Registers a shard after confirming its backing file exists under `base_dir`.
    pub fn register_verified(&mut self, entry: ShardEntry, base_dir: &Path) -> Result<(), String> {
        let full_path = base_dir.join(&entry.file);
        if !full_path.is_file() {
            return Err(format!("missing shard file '{}'", full_path.display()));
        }
        self.register(entry)
    }

    /// Enables or disables a shard without deleting its immutable record.
    pub fn set_active(&mut self, id: &str, active: bool) -> Result<(), String> {
        for record in &mut self.records {
            if record.entry.id == id {
                record.active = active;
                return Ok(());
            }
        }
        Err(format!("unknown shard id '{}'", id))
    }

    /// Returns cumulative parameters across currently active shards.
    pub fn active_params(&self) -> u64 {
        self.records
            .iter()
            .filter(|r| r.active)
            .fold(0u64, |acc, r| acc.saturating_add(r.entry.param_delta))
    }

    /// Returns cumulative parameters across all registered shards (active + inactive).
    pub fn total_params(&self) -> u64 {
        self.records
            .iter()
            .fold(0u64, |acc, r| acc.saturating_add(r.entry.param_delta))
    }

    /// Returns references to all active shard entries in registration order.
    pub fn active_shards(&self) -> Vec<&ShardEntry> {
        self.records
            .iter()
            .filter(|r| r.active)
            .map(|r| &r.entry)
            .collect()
    }

    /// Validates that every registered shard has a present file on disk under `base_dir`.
    pub fn validate_dir(&self, base_dir: &Path) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        for record in &self.records {
            let full_path = base_dir.join(&record.entry.file);
            if !full_path.is_file() {
                errors.push(format!(
                    "shard '{}' references missing file '{}'",
                    record.entry.id,
                    full_path.display()
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}
