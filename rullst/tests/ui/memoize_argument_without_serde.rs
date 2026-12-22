use rullst::memoize;

// A type parameter, as in `html_value_without_escape.rs`.
#[memoize]
fn total<T>(period: T) -> u32 {
    let _ = period;
    2026
}

fn main() {
    let _ = total(1);
}
