#![deny(unused_must_use, deprecated)]
extern crate rullst_core as rullst;

use rullst::memoize;

#[memoize]
#[must_use = "the total is not stored anywhere else"]
fn total(count: u32) -> u32 {
    count
}

/// # Safety
/// `count` is not zero.
#[memoize]
unsafe fn divided(count: u32) -> u32 {
    10 / count
}

fn main() {
    total(1);
    let _ = divided(1);
}
