/// Minimal zero-dependency, zero-`unsafe` bump/arena allocator.
///
/// Allocations return byte offsets into the contiguous backing buffer so callers
/// avoid borrow conflicts and dangling pointers across multiple allocations.
#[derive(Debug, Clone)]
pub struct Arena {
    buf: Vec<u8>,
    offset: usize,
}

impl Arena {
    /// Creates an arena pre-allocated with `capacity` zero-initialized bytes.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            buf: vec![0u8; capacity],
            offset: 0,
        }
    }

    /// Reserves `size` bytes aligned to `align` (must be a non-zero power of two).
    /// Returns the starting byte offset, or `None` on invalid alignment, overflow, or OOM.
    pub fn alloc(&mut self, size: usize, align: usize) -> Option<usize> {
        if align == 0 || !align.is_power_of_two() {
            return None;
        }
        let mask = align - 1;
        let aligned = self.offset.checked_add(mask)? & !mask;
        let end = aligned.checked_add(size)?;
        if end > self.buf.len() {
            return None;
        }
        self.offset = end;
        Some(aligned)
    }

    /// Rewinds the bump cursor to zero in O(1) without releasing backing storage.
    pub fn reset(&mut self) {
        self.offset = 0;
    }

    /// Runs an allocation scope and rewinds its cursor on return or panic.
    ///
    /// Offsets allocated inside the scope are invalid after it completes.
    pub fn scope<R>(&mut self, operation: impl FnOnce(&mut Self) -> R) -> R {
        let marker = self.offset;
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| operation(self))) {
            Ok(value) => {
                self.offset = marker;
                value
            }
            Err(payload) => {
                self.offset = marker;
                std::panic::resume_unwind(payload)
            }
        }
    }

    /// Returns total bytes currently consumed (including alignment padding).
    pub fn used_bytes(&self) -> usize {
        self.offset
    }

    /// Returns the fixed total capacity of this arena in bytes.
    pub fn capacity(&self) -> usize {
        self.buf.len()
    }

    /// Returns remaining unallocated bytes in the arena.
    pub fn remaining_bytes(&self) -> usize {
        self.buf.len().saturating_sub(self.offset)
    }

    /// Returns an immutable slice for a previously allocated range.
    pub fn slice(&self, offset: usize, len: usize) -> Option<&[u8]> {
        let end = offset.checked_add(len)?;
        if end > self.offset {
            return None;
        }
        self.buf.get(offset..end)
    }

    /// Returns a mutable slice for a previously allocated range.
    pub fn slice_mut(&mut self, offset: usize, len: usize) -> Option<&mut [u8]> {
        let end = offset.checked_add(len)?;
        if end > self.offset {
            return None;
        }
        self.buf.get_mut(offset..end)
    }
}

#[cfg(test)]
mod tests {
    use super::Arena;

    #[test]
    fn allocates_with_alignment_and_tracks_usage() {
        let mut arena = Arena::with_capacity(64);
        assert_eq!(arena.used_bytes(), 0);
        assert_eq!(arena.capacity(), 64);

        let p1 = arena.alloc(3, 1).expect("first alloc should succeed");
        assert_eq!(p1, 0);
        assert_eq!(arena.used_bytes(), 3);

        let p2 = arena.alloc(8, 8).expect("aligned alloc should succeed");
        assert_eq!(p2, 8);
        assert_eq!(arena.used_bytes(), 16);
        assert_eq!(arena.remaining_bytes(), 48);

        let slot = arena.slice_mut(p2, 8).expect("slice_mut should succeed");
        slot.copy_from_slice(b"RornFast");
        assert_eq!(arena.slice(p2, 8), Some(&b"RornFast"[..]));
    }

    #[test]
    fn rejects_oom_overflow_and_bad_alignment() {
        let mut arena = Arena::with_capacity(16);
        assert_eq!(arena.alloc(4, 0), None);
        assert_eq!(arena.alloc(4, 3), None);
        assert_eq!(arena.alloc(usize::MAX, 8), None);
        assert_eq!(arena.alloc(17, 1), None);
        assert_eq!(arena.used_bytes(), 0);
        assert_eq!(arena.slice(0, 4), None);
    }

    #[test]
    fn reset_rewinds_cursor_for_reuse() {
        let mut arena = Arena::with_capacity(32);
        assert_eq!(arena.alloc(24, 8), Some(0));
        assert_eq!(arena.alloc(16, 8), None);
        arena.reset();
        assert_eq!(arena.used_bytes(), 0);
        assert_eq!(arena.alloc(16, 8), Some(0));
        assert_eq!(arena.used_bytes(), 16);
    }

    #[test]
    fn scope_rewinds_after_return_and_unwind() {
        let mut arena = Arena::with_capacity(32);
        assert_eq!(arena.alloc(4, 4), Some(0));
        let result = arena.scope(|arena| {
            assert_eq!(arena.alloc(8, 8), Some(8));
            7
        });
        assert_eq!(result, 7);
        assert_eq!(arena.used_bytes(), 4);

        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            arena.scope(|arena| {
                arena.alloc(12, 4).expect("allocation within scope");
                panic!("scope unwind");
            });
        }));
        assert!(panic.is_err());
        assert_eq!(arena.used_bytes(), 4);
    }
}
