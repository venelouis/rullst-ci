export RULLST_DISABLE_UPDATE_CHECK=true CARGO_TARGET_DIR=$PWD/target T=$PWD
cargo build -q -p cargo-rullst --bin cargo-rullst
P=/tmp/w/rev-pix; mkdir -p /tmp/w
./target/debug/cargo-rullst new $P --default --blueprint blank --skip-initial-migration >/dev/null
cp Cargo.lock $P/Cargo.lock; python3 .github/dast-generated-app.py registry-patch $P
sed -i '/^mod ui;/d; /^mod security_tests;/d; /^#\[cfg(test)\]$/d' .adhoc-pix/*.rs
try() { if cargo build --manifest-path $P/Cargo.toml > /tmp/b.log 2>&1; then echo "$1: COMPILES"; else echo "$1: DOES NOT COMPILE"; grep -A9 "^error" /tmp/b.log; fi; }
cp .adhoc-pix/a.rs $P/src/main.rs; try "A as written, rullst::Router, generated Cargo.toml"
cp $P/Cargo.toml /tmp/Cargo.keep; sed -i 's/^serde_json = .*/&\naxum = "0.8"/' $P/Cargo.toml
try "A2 as written, rullst::Router, axum added"
cp .adhoc-pix/a3.rs $P/src/main.rs; try "A3 as written, axum::Router, axum added"
cp /tmp/Cargo.keep $P/Cargo.toml
cp .adhoc-pix/b2.rs $P/src/main.rs; try "B2 corrected, nested router, late route"
cd $P; RULLST_ENV=production $T/target/debug/rev-pix > /tmp/log 2>&1 & sleep 5
for u in /customer /admin/customer /late /pix; do echo "--- $u"; curl -s -A "Mozilla/5.0" http://127.0.0.1:3000$u; echo; done; pkill -f rev-pix || true
