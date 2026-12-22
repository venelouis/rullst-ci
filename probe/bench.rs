extern crate rullst_core as rullst;
use rullst_macros::{memoize, memoize_old};
use std::{hint::black_box, time::Instant};
#[memoize_old] fn o1(a: u32, b: &str) -> String { format!("{a}{b}") }
#[memoize] fn n1(a: u32, b: &str) -> String { format!("{a}{b}") }
#[memoize_old] fn o0() -> u32 { 7 }
#[memoize] fn n0() -> u32 { 7 }
fn t(f: impl Fn()) -> f64 { let s = Instant::now(); for _ in 0..300_000 { f() } s.elapsed().as_nanos() as f64 / 300_000.0 }
fn main() {
    let mut r = [vec![], vec![], vec![], vec![]];
    for _ in 0..15 {
        r[0].push(t(|| { black_box(o1(black_box(5), black_box("hello"))); }));
        r[1].push(t(|| { black_box(n1(black_box(5), black_box("hello"))); }));
        r[2].push(t(|| { black_box(o0()); }));
        r[3].push(t(|| { black_box(n0()); }));
    }
    for (n, v) in ["old 2 args", "new 2 args", "old 0 args", "new 0 args"].iter().zip(&mut r) {
        v.sort_by(f64::total_cmp); println!("BENCH {n}: median {:.0} ns, min {:.0} ns", v[7], v[0]);
    }
}
