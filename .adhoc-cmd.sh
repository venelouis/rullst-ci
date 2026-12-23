set +e; export CI=true RULLST_DISABLE_UPDATE_CHECK=1
W=$PWD; R=$RUNNER_TEMP/p; mkdir -p $R
cargo build -q -p cargo-rullst --bin cargo-rullst; C=$W/target/debug/cargo-rullst
CARGO_TARGET_DIR=$RUNNER_TEMP/t0 cargo install -q cargo-rullst --version 13.1.0-rc.1 --locked --root $R/old; O=$R/old/bin/cargo-rullst
export CARGO_TARGET_DIR=$RUNNER_TEMP/t1
cd $R
for k in api:--api saas: ; do n=${k%%:*}; a=${k#*:}; b=$n; [ $n = api ] && b=blank
 $O new $n --default --blueprint $b $a --skip-initial-migration > $n.new.log 2>&1; echo "OLDNEW $n exit=$?"; done
cd $R/api; git init -q; git add -A
for g in "make:resource Product --api" "make:chat" "make:billing" "make:jwt"; do $C $g > ../g.log 2>&1; echo "RC1PIN api $g exit=$?"; tail -3 ../g.log; done
grep rullst Cargo.toml; cargo check 2>&1 | grep -E '^(error|warning: unused)' -A5 | head -60; echo "RC1PIN api check done"
cd $R/saas; git init -q; git add -A
for g in "make:oauth github" "make:mfa" "make:chat"; do $C $g > ../g.log 2>&1; echo "RC1PIN saas $g exit=$?"; tail -3 ../g.log; done
cargo check 2>&1 | grep -E '^error' -A5 | head -60; echo "RC1PIN saas check done"
# memoize compat
mkdir -p $R/memo/src; cd $R/memo
cat > src/main.rs <<'RS'
#![allow(dead_code)]
use rullst::memoize;
use std::fmt::Display;
#[memoize] pub fn plain(a: u32, b: String) -> String { format!("{a}{b}") }
#[memoize] fn mutarg(mut a: u32) -> u32 { a += 1; a }
#[memoize] fn st(a: &str) -> usize { a.len() }
#[memoize] fn sl(a: &[u8], b: Option<&str>) -> usize { a.len() + b.map_or(0, str::len) }
#[memoize] fn imp(a: impl serde::Serialize) -> String { serde_json::to_string(&a).unwrap() }
#[memoize] async fn noawait(a: u32) -> u32 { a }
#[memoize] fn unused<T>(a: u32) -> u32 { a }
#[memoize] fn unusedw<T: Display>(a: u32) -> u32 where T: Clone { a }
#[memoize] fn life<'a>(a: u32) -> u32 { a }
#[memoize] unsafe fn uns(a: u32) -> u32 { a }
#[memoize] extern "C" fn ext(a: u32) -> u32 { a }
#[memoize] const fn con(a: u32) -> u32 { a }
#[memoize] fn res(a: u32) -> Result<u32, String> { if a == 0 { return Err("z".into()) } Ok(a) }
#[memoize] fn qm(a: String) -> Result<u32, String> { let n: u32 = a.parse().map_err(|_| "bad".to_string())?; Ok(n) }
#[memoize] fn result(result: u32, cached: u32, cache_key: u32) -> u32 { result + cached + cache_key }
#[memoize] fn unit() {}
#[memoize] fn rec(n: u64) -> u64 { if n < 2 { n } else { rec(n - 1) + rec(n - 2) } }
#[memoize] #[inline] #[must_use] fn attrs(a: u32) -> u32 { a }
/// doc
#[memoize] #[allow(clippy::too_many_arguments)] pub(crate) fn many(a:u8,b:u8,c:u8,d:u8,e:u8,f:u8,g:u8,h:u8) -> u8 { a+b+c+d+e+f+g+h }
#[memoize] #[deprecated] fn dep(a: u32) -> u32 { a }
#[memoize] fn tup((a, b): (u32, u32), c: u32) -> u32 { c }
#[memoize] fn wild(_: u32, c: u32) -> u32 { c }
#[memoize] fn html(a: String) -> rullst::html::Markup { rullst::html! { <p>{a}</p> } }
#[memoize] fn vecs(a: Vec<(String, i64)>) -> std::collections::BTreeMap<String, i64> { a.into_iter().collect() }
struct S; impl S { #[memoize] fn assoc(a: u32) -> u32 { a } #[memoize] fn selfty(a: u32) -> Self { S } }
#[derive(serde::Serialize)] struct Ser(u32);
impl serde::Serialize for S { fn serialize<X: serde::Serializer>(&self, s: X) -> Result<X::Ok, X::Error> { s.serialize_unit() } }
impl<'d> serde::Deserialize<'d> for S { fn deserialize<D: serde::Deserializer<'d>>(d: D) -> Result<S, D::Error> { <()>::deserialize(d)?; Ok(S) } }
macro_rules! mk { ($n:ident, $e:expr) => { #[memoize] fn $n(a: u32) -> u32 { a + $e } } } mk!(m1, 1);
#[memoize] fn arr<const N: usize>(a: u32) -> u32 { a }
#[memoize] fn closure(a: Vec<u32>) -> u32 { let f = async |x: u32| { x }; let _ = f; a.iter().map(|x| { x + 1 }).sum() }
fn main() {
  assert_eq!(rec(30), 832040); assert_eq!(result(1,2,3),6); assert_eq!(m1(1),2); assert_eq!(m1(1),2);
  assert_eq!(S::assoc(4),4); assert_eq!(html("<".into()).to_string(), "<p>&lt;</p>"); assert_eq!(html("<".into()).to_string(), "<p>&lt;</p>");
  assert!(res(0).is_err()); assert!(qm("a".into()).is_err()); assert_eq!(imp(1u8),"1"); assert_eq!(imp("1"),"\"1\""); println!("MEMO-RUN-OK");
}
RS
sed -i '/fn unsafe_marker/d' src/main.rs
for v in old new; do
 if [ $v = old ]; then d='rullst = "=13.1.0-rc.1"'; else d="rullst = { path = \"$W/rullst\" }"; fi
 printf '[package]\nname = "memo"\nversion = "0.1.0"\nedition = "2024"\n[workspace]\n[dependencies]\n%s\nserde = { version = "1", features = ["derive"] }\nserde_json = "1"\n' "$d" > Cargo.toml; rm -f Cargo.lock
 echo "MEMO $v"; cargo run 2>&1 | grep -E '^(error|warning)|-->|MEMO-RUN|panicked' | head -60
done
echo PROBE-DONE
