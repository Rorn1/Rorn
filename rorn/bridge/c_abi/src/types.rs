use std::mem::ManuallyDrop;
use std::ptr;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RornBuf {
    pub ptr: *mut u8,
    pub len: usize,
    pub cap: usize,
}

impl RornBuf {
    pub const fn empty() -> Self {
        Self {
            ptr: ptr::null_mut(),
            len: 0,
            cap: 0,
        }
    }

    pub fn from_vec(vec: Vec<u8>) -> Self {
        if vec.is_empty() {
            return Self::empty();
        }
        let mut owned = ManuallyDrop::new(vec);
        Self {
            ptr: owned.as_mut_ptr(),
            len: owned.len(),
            cap: owned.capacity(),
        }
    }

    /// Releases a buffer previously allocated by `RornBuf::from_vec`.
    ///
    /// # Safety
    /// - `self` must originate from `RornBuf::from_vec` or `RornBuf::empty`.
    /// - A non-empty buffer must not be freed more than once.
    pub unsafe fn free(self) {
        if !self.ptr.is_null() && self.cap > 0 {
            drop(Vec::from_raw_parts(self.ptr, self.len, self.cap));
        }
    }
}
