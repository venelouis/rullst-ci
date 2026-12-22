extern crate rullst_core as rullst;

use rullst::memoize;

struct Report {
    total: u32,
}

#[memoize]
fn report(year: u32) -> Report {
    Report { total: year }
}

fn main() {
    let _ = report(2026).total;
}
