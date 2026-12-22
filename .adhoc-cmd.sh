mkdir -p /tmp/mb && git fetch -q --depth 1 https://github.com/Rullst/Rullst main && git worktree add -q /tmp/mb/main FETCH_HEAD
HERE=$PWD
for v in main new; do
 [ $v = main ] && R=/tmp/mb/main || R=$HERE
 mkdir -p /tmp/mb/$v-app/src
 cat > /tmp/mb/$v-app/Cargo.toml <<E
[package]
name="b$v"
version="0.0.0"
edition="2024"
[dependencies]
rullst={package="rullst-core",path="$R/rullst-core"}
serde_json="1"
serde={version="1",features=["derive"]}
[profile.release]
debug=false
[workspace]
E
 cat > /tmp/mb/$v-app/src/main.rs <<'E'
use rullst::memoize; use std::{hint::black_box as b,time::Instant};
#[memoize] fn none()->u64{7}
#[memoize] fn two(a:u64,s:&str)->String{format!("{a}{s}")}
#[memoize] fn page(a:u64)->String{let _=a;"x".repeat(4000)}
#[memoize] fn floats(n:u64)->Vec<f64>{(0..n).map(|i|(i as f64)/7.0).collect()}
#[memoize] fn store_u(n:u64)->u64{n}
#[memoize] fn store_f(n:u64)->f64{n as f64/7.0}
#[memoize] fn store_v(n:u64)->Vec<f64>{(0..100).map(|i|(n+i) as f64/7.0).collect()}
fn t(n:u64,mut f:impl FnMut(u64))->f64{let s=Instant::now();for i in 0..n{f(i)}s.elapsed().as_nanos() as f64/n as f64}
fn main(){for i in 0..10{none();two(1,"ab");page(1);floats(100);let _=i;}
 print!("hit none {:.0} two {:.0} page {:.0} floats100 {:.0} | miss",t(2_000_000,|_|{b(none());}),t(2_000_000,|_|{b(two(b(1),b("ab")));}),t(500_000,|_|{b(page(b(1)));}),t(100_000,|_|{b(floats(b(100)));}));
 println!(" u64 {:.0} f64 {:.0} vec100f64 {:.0}",t(200_000,|i|{b(store_u(i));}),t(200_000,|i|{b(store_f(i));}),t(20_000,|i|{b(store_v(i));}));}
E
 (cd /tmp/mb/$v-app && CARGO_TARGET_DIR=/tmp/mb/t-$v cargo build --release -q)
done
for i in 1 2 3 4 5 6 7; do for v in main new; do echo "BENCH $v $(/tmp/mb/t-$v/release/b$v)"; done; done
