/// Runtime execution mode policy governing graceful degradation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionMode {
    /// Default compact `.rir` execution path; may degrade gracefully if needed.
    PrimaryCompact,
    /// Explicitly forces the host/native platform fallback path.
    NativeFallbackForced,
    /// Strictly requires the primary compact path; disables silent fallback.
    StrictPrimaryOnly,
}

/// Selects the effective execution mode from host configuration flags.
///
/// Precedence: `strict = true` always takes priority over `force_fallback = true`
/// so fail-fast deployments cannot silently downgrade execution.
pub fn select_mode(force_fallback: bool, strict: bool) -> ExecutionMode {
    if strict {
        ExecutionMode::StrictPrimaryOnly
    } else if force_fallback {
        ExecutionMode::NativeFallbackForced
    } else {
        ExecutionMode::PrimaryCompact
    }
}

/// Returns `true` if the selected execution mode permits falling back to native host code.
pub fn can_use_fallback(mode: ExecutionMode) -> bool {
    !matches!(mode, ExecutionMode::StrictPrimaryOnly)
}

#[cfg(test)]
mod tests {
    use super::{can_use_fallback, select_mode, ExecutionMode};

    #[test]
    fn selects_expected_mode_for_all_flag_combinations() {
        assert_eq!(select_mode(false, false), ExecutionMode::PrimaryCompact);
        assert_eq!(select_mode(true, false), ExecutionMode::NativeFallbackForced);
        assert_eq!(select_mode(false, true), ExecutionMode::StrictPrimaryOnly);
        assert_eq!(select_mode(true, true), ExecutionMode::StrictPrimaryOnly);
    }

    #[test]
    fn fallback_permission_matches_mode() {
        assert!(can_use_fallback(ExecutionMode::PrimaryCompact));
        assert!(can_use_fallback(ExecutionMode::NativeFallbackForced));
        assert!(!can_use_fallback(ExecutionMode::StrictPrimaryOnly));
    }
}
