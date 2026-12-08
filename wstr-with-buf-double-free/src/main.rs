//! `WString::with_buf` freed the buffer twice when a string grew past
//! `WStr::MAX_LEN`: `WString::from_buf` panicked after the buffer had been
//! moved into it, unwinding freed the buffer, and then the guard in
//! `with_buf` freed its stale copy again.
//!
//! This pushes one byte onto a string of exactly `WStr::MAX_LEN` units, with
//! the buggy and the fixed `ruffle_wstr`, and counts the frees with a
//! tracking allocator. The 2 GiB buffer is zero-allocated and never touched,
//! so on Linux this needs almost no real memory.

use std::panic::{self, AssertUnwindSafe};

use common::tracking_alloc::{self, TrackingAlloc};

#[global_allocator]
static ALLOC: TrackingAlloc = TrackingAlloc;

macro_rules! run {
    ($label:literal, $wstr:ident) => {{
        use $wstr::{WStr, WString};

        tracking_alloc::reset();

        let mut s = WString::from_buf(vec![0u8; WStr::MAX_LEN]);
        let result = panic::catch_unwind(AssertUnwindSafe(|| s.push_byte(0)));
        let len = s.len();
        drop(s);

        let stats = tracking_alloc::stats();
        println!(
            "{}: panicked = {}, len afterwards = {}, frees = {}, double frees = {}",
            $label,
            result.is_err(),
            len,
            stats.frees,
            stats.double_frees,
        );

        stats.double_frees
    }};
}

#[cfg(not(target_pointer_width = "64"))]
compile_error!("this needs a 64-bit target");

fn main() {
    // Keep the expected "Too many code units" panic messages out of the way.
    panic::set_hook(Box::new(|_| {}));

    let buggy = run!("buggy (ruffle-rs/ruffle@af8e948fb5)", wstr_buggy);
    let fixed = run!("fixed (SuchAFuriousDeath/ruffle@7157387964)", wstr_fixed);

    let _ = panic::take_hook();

    if buggy > 0 && fixed == 0 {
        println!("Reproduced: the buggy version frees the buffer twice, the fixed one doesn't.");
    } else {
        println!("Not reproduced.");
        std::process::exit(1);
    }
}
