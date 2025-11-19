# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Build Commands

```bash
# Check compilation
cargo check

# Run all tests
cargo test

# Run a specific test
cargo test test_name

# Build in release mode
cargo build --release
```

## Architecture

This is a small, focused crate providing a pre-allocated buffer pool for the `bytes` crate. The design prioritizes zero-cost buffer recycling for high-performance applications.

### Core Types

- **Pool**: Thread-safe pool manager using `Arc<PoolInner>`. Clonable to share access across threads.
- **PoolInner**: Contains the contiguous memory block (`Vec<u8>`), buffer metadata, and a mutex-protected free list (stack of available buffer indices).
- **PooledBytes**: A buffer handle with raw pointer access to its region. Implements `BufMut`, `Deref<Target=[u8]>`, and `DerefMut`. Automatically returns to pool on drop.
- **AllocError**: Returned when pool is exhausted.

### Key Design Decisions

- Buffer sizes must be powers of 2 to enable fast index calculation via bit shifting (`buffer_shift`)
- Buffers start with length 0 and grow via `BufMut::put_*` methods
- Free list uses LIFO (stack) for cache locality
- `PooledBytes` contains raw pointers with manual `Send`/`Sync` implementations (safety relies on exclusive buffer access)

### Memory Layout

Pool allocates a single contiguous `Vec<u8>` of size `buffer_size * buffer_count`. Each buffer's offset is calculated as `index << buffer_shift`.
