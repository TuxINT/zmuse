//! allocator tuning for the long-running player process (glibc on Linux):
//! one malloc arena (threads would otherwise each reserve ~64 MiB of virtual
//! space) and an mmap threshold that returns freed buffers to the OS; plus an
//! explicit `malloc_trim(0)` hook called after library scan and when playback
//! stops. No-ops on non-glibc targets.

#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod imp {
    extern "C" {
        fn mallopt(param: i32, value: i32) -> i32;
        fn malloc_trim(pad: usize) -> i32;
    }
    // glibc malloc.h parameter numbers.
    const M_TRIM_THRESHOLD: i32 = -1;
    const M_MMAP_THRESHOLD: i32 = -3;
    const M_ARENA_MAX: i32 = -8;

    pub fn limit_arenas() {
        unsafe {
            mallopt(M_ARENA_MAX, 1);
            // Return freed chunks above 64 KiB back to the OS instead of
            // keeping them in the heap (TUI frames, tag parsing, scan temps).
            mallopt(M_MMAP_THRESHOLD, 64 * 1024);
            mallopt(M_TRIM_THRESHOLD, 64 * 1024);
            malloc_trim(0);
        }
    }

    pub fn trim_heap() {
        unsafe {
            malloc_trim(0);
        }
    }
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
mod imp {
    pub fn limit_arenas() {}
    pub fn trim_heap() {}
}

pub use imp::{limit_arenas, trim_heap};
