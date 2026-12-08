//! A global allocator that detects double frees of large allocations.
//!
//! It records every live allocation of at least [`BIG`] bytes. Freeing one
//! that isn't live is counted as a double free and is *not* passed on to the
//! system allocator, so the process survives and can report it.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

/// Allocations of at least this many bytes are tracked.
pub const BIG: usize = 1 << 30;

static LIVE: [AtomicUsize; 8] = [const { AtomicUsize::new(0) }; 8];
static FREES: AtomicUsize = AtomicUsize::new(0);
static DOUBLE_FREES: AtomicUsize = AtomicUsize::new(0);

/// The tracking allocator. Install it with `#[global_allocator]`.
pub struct TrackingAlloc;

/// Counts of the tracked allocations since the last [`reset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub frees: usize,
    pub double_frees: usize,
    pub live: usize,
}

/// Returns the counts since the last [`reset`].
pub fn stats() -> Stats {
    Stats {
        frees: FREES.load(SeqCst),
        double_frees: DOUBLE_FREES.load(SeqCst),
        live: LIVE.iter().filter(|slot| slot.load(SeqCst) != 0).count(),
    }
}

/// Resets the free counters. Live allocations stay tracked.
pub fn reset() {
    FREES.store(0, SeqCst);
    DOUBLE_FREES.store(0, SeqCst);
}

fn track(ptr: *mut u8, size: usize) {
    if size < BIG || ptr.is_null() {
        return;
    }

    let slot = LIVE.iter().find(|slot| {
        slot.compare_exchange(0, ptr as usize, SeqCst, SeqCst)
            .is_ok()
    });
    assert!(slot.is_some(), "too many live big allocations");
}

/// Returns whether `ptr` was live, i.e. whether it may be passed on to the
/// system allocator.
fn untrack(ptr: *mut u8, size: usize) -> bool {
    if size < BIG {
        return true;
    }

    let slot = LIVE.iter().find(|slot| {
        slot.compare_exchange(ptr as usize, 0, SeqCst, SeqCst)
            .is_ok()
    });

    if slot.is_some() {
        FREES.fetch_add(1, SeqCst);

        true
    } else {
        DOUBLE_FREES.fetch_add(1, SeqCst);

        false
    }
}

// SAFETY: Every method forwards to `System` with the same arguments, except
// that frees of pointers that aren't live are dropped, which only leaks.
unsafe impl GlobalAlloc for TrackingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: The caller upholds `GlobalAlloc::alloc`'s contract.
        let ptr = unsafe { System.alloc(layout) };
        track(ptr, layout.size());

        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: The caller upholds `GlobalAlloc::alloc_zeroed`'s contract.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        track(ptr, layout.size());

        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if untrack(ptr, layout.size()) {
            // SAFETY: `ptr` is live, and the caller upholds
            // `GlobalAlloc::dealloc`'s contract.
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        assert!(untrack(ptr, layout.size()), "realloc of a freed pointer");

        if layout.size() >= BIG {
            // A realloc isn't a free.
            FREES.fetch_sub(1, SeqCst);
        }

        // SAFETY: `ptr` is live, and the caller upholds
        // `GlobalAlloc::realloc`'s contract.
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        track(new_ptr, new_size);

        new_ptr
    }
}
