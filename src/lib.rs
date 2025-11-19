//! A pre-allocated buffer pool for the `bytes` crate.
//!
//! This crate provides a fixed-size pool of buffers that can be allocated
//! and automatically returned to the pool when dropped.

use bytes::buf::UninitSlice;
use bytes::BufMut;
use std::ops::{Deref, DerefMut};
use std::sync::{Arc, Mutex};
use std::{fmt, slice};

/// A pool of pre-allocated buffers.
///
/// Buffers are allocated from the pool and automatically returned when dropped.
/// The pool is thread-safe and can be cloned to share access.
#[derive(Clone)]
pub struct Pool {
    inner: Arc<PoolInner>,
}

struct PoolInner {
    /// The allocated memory block
    data: Vec<u8>,
    /// Size of each individual buffer (power of 2)
    buffer_size: usize,
    /// Bit shift for calculating buffer index (log2 of buffer_size)
    buffer_shift: u32,
    /// Total number of buffers in the pool
    buffer_count: usize,
    /// Stack of free buffer indices
    free_list: Mutex<Vec<usize>>,
}

/// A buffer allocated from a pool.
///
/// This type provides mutable access to a pre-allocated buffer. When dropped,
/// the buffer is automatically returned to the pool.
pub struct PooledBytes {
    ptr: *mut u8,
    len: usize,
    shared: Arc<PoolInner>,
}

// Safety: PooledBytes owns exclusive access to its buffer region
unsafe impl Send for PooledBytes {}
unsafe impl Sync for PooledBytes {}

/// Error returned when the pool is exhausted.
#[derive(Debug)]
pub struct AllocError {
    _private: (),
}

impl fmt::Display for AllocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "pool exhausted")
    }
}

impl std::error::Error for AllocError {}

impl Pool {
    /// Creates a new buffer pool.
    ///
    /// # Arguments
    ///
    /// * `buffer_size` - The size of each buffer in bytes (must be a power of 2)
    /// * `buffer_count` - The number of buffers in the pool
    ///
    /// # Panics
    ///
    /// Panics if:
    /// - `buffer_size` is zero or not a power of 2
    /// - `buffer_count` is zero
    /// - The total allocation size overflows
    pub fn new(buffer_size: usize, buffer_count: usize) -> Self {
        assert!(buffer_size > 0, "buffer_size must be greater than zero");
        assert!(
            buffer_size.is_power_of_two(),
            "buffer_size must be a power of 2"
        );
        assert!(buffer_count > 0, "buffer_count must be greater than zero");

        let total_size = buffer_size
            .checked_mul(buffer_count)
            .expect("total allocation size overflow");

        // Calculate shift amount for index calculation
        let buffer_shift = buffer_size.trailing_zeros();

        // Allocate the memory block
        let data = Vec::with_capacity(total_size);

        // Initialize free list with all buffer indices
        let free_list = (0..buffer_count).collect();

        Pool {
            inner: Arc::new(PoolInner {
                data,
                buffer_size,
                buffer_shift,
                buffer_count,
                free_list: Mutex::new(free_list),
            }),
        }
    }

    /// Allocates a buffer from the pool.
    ///
    /// Returns a `PooledBytes` with capacity equal to the pool's buffer size
    /// and length of zero.
    ///
    /// # Errors
    ///
    /// Returns `AllocError` if the pool is exhausted (all buffers are in use).
    pub fn alloc(&self) -> Result<PooledBytes, AllocError> {
        let index = {
            let mut free_list = self.inner.free_list.lock().unwrap();
            free_list.pop().ok_or(AllocError { _private: () })?
        };

        // Calculate pointer to this buffer's memory
        let ptr = unsafe {
            self.inner
                .data
                .as_ptr()
                .add(index << self.inner.buffer_shift) as *mut u8
        };

        Ok(PooledBytes {
            ptr,
            len: 0,
            shared: Arc::clone(&self.inner),
        })
    }

    /// Returns the size of each buffer in the pool.
    pub fn buffer_size(&self) -> usize {
        self.inner.buffer_size
    }

    /// Returns the total number of buffers in the pool.
    pub fn buffer_count(&self) -> usize {
        self.inner.buffer_count
    }

    /// Returns the number of currently available buffers.
    pub fn available(&self) -> usize {
        self.inner.free_list.lock().unwrap().len()
    }
}

impl PooledBytes {
    /// Returns the number of bytes in the buffer.
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns true if the buffer contains no data.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the capacity of the buffer.
    #[inline]
    pub fn capacity(&self) -> usize {
        self.shared.buffer_size
    }

    /// Clears the buffer, setting its length to zero.
    #[inline]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Sets the length of the buffer.
    ///
    /// # Safety
    ///
    /// The caller must ensure that the first `len` bytes of the buffer
    /// have been initialized.
    #[inline]
    pub unsafe fn set_len(&mut self, len: usize) {
        debug_assert!(len <= self.capacity());
        self.len = len;
    }
}

impl Drop for PooledBytes {
    fn drop(&mut self) {
        // Calculate buffer index from pointer offset
        let offset = self.ptr as usize - self.shared.data.as_ptr() as usize;
        let index = offset >> self.shared.buffer_shift;

        // Return buffer to the free list
        let mut free_list = self.shared.free_list.lock().unwrap();
        free_list.push(index);
    }
}

impl Deref for PooledBytes {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &[u8] {
        // Safety: ptr is valid and len bytes have been initialized
        unsafe { slice::from_raw_parts(self.ptr, self.len) }
    }
}

impl DerefMut for PooledBytes {
    #[inline]
    fn deref_mut(&mut self) -> &mut [u8] {
        // Safety: ptr is valid, we have exclusive access, and len bytes have been initialized
        unsafe { slice::from_raw_parts_mut(self.ptr, self.len) }
    }
}

impl AsRef<[u8]> for PooledBytes {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self
    }
}

impl AsMut<[u8]> for PooledBytes {
    #[inline]
    fn as_mut(&mut self) -> &mut [u8] {
        self
    }
}

// Safety: PooledBytes manages its own buffer with correct capacity tracking
unsafe impl BufMut for PooledBytes {
    #[inline]
    fn remaining_mut(&self) -> usize {
        self.capacity() - self.len
    }

    #[inline]
    unsafe fn advance_mut(&mut self, cnt: usize) {
        let new_len = self.len + cnt;
        debug_assert!(new_len <= self.capacity());
        self.len = new_len;
    }

    #[inline]
    fn chunk_mut(&mut self) -> &mut UninitSlice {
        // Safety: we have exclusive access to the uninitialized portion
        unsafe {
            let ptr = self.ptr.add(self.len);
            let len = self.capacity() - self.len;
            UninitSlice::from_raw_parts_mut(ptr, len)
        }
    }
}

impl fmt::Debug for PooledBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PooledBytes")
            .field("len", &self.len)
            .field("capacity", &self.capacity())
            .finish()
    }
}
