set +e
for c in rullst-core rullst-capital rullst-connect rullst-orm; do python3 .github/public-api.py --check $c >/tmp/o 2>&1; echo "public api $c: $?"; done
sudo apt-get update -q >/dev/null 2>&1; sudo apt-get install -y -q libsqlite3-dev pkg-config >/dev/null 2>&1
echo "== application with its own rusqlite"
mkdir -p /tmp/own/src; cat > /tmp/own/Cargo.toml <<T
[package]
name = "own"
version = "0.1.0"
edition = "2024"
[dependencies]
rullst-core = { path = "$PWD/rullst-core", features = ["strict-sqlite"] }
rusqlite = { version = "0.32.1", features = ["bundled"] }
[workspace]
T
echo 'fn main() { println!("{} {:?}", rusqlite::version(), rullst_core::db::backup::SqliteRestoreOptions::new()); }' > /tmp/own/src/main.rs
(cd /tmp/own && CARGO_TARGET_DIR=/tmp/town cargo run -q 2>&1 | tail -8; grep -A1 'name = "libsqlite3-sys"' Cargo.lock)
echo "== system library linked"; (cd /tmp/own && sed -i '/rusqlite/d' Cargo.toml && echo 'fn main() { println!("{:?}", rullst_core::db::backup::SqliteRestoreOptions::new()); }' > src/main.rs && LIBSQLITE3_SYS_USE_PKG_CONFIG=1 CARGO_TARGET_DIR=/tmp/town2 cargo build -q 2>&1 | tail -5; ldd /tmp/town2/debug/own | grep -i sqlite)
echo "== clippy"
cargo clippy -p rullst-core --features drivers-all,queue-sqlite --all-targets -- -D warnings >/tmp/o 2>&1; echo "clippy core $?"; tail -3 /tmp/o
rm -f rullst-capital/examples/zz_load.rs rullst-core/examples/zz_restore.rs
cargo clippy -p rullst-core --features drivers-all,queue-sqlite --all-targets -- -D warnings >/tmp/o 2>&1; echo "clippy core without the probe $?"; tail -3 /tmp/o
cargo clippy -p rullst-capital -p rullst-connect --all-features --all-targets -- -D warnings >/tmp/o 2>&1; echo "clippy capital connect $?"; tail -3 /tmp/o
cargo fmt --all --check >/dev/null; echo "fmt $?"
echo "== the flaky log assertion, 60 runs"
cargo test -p rullst-core --lib --no-run >/dev/null 2>&1; T=$(ls -t target/debug/deps/rullst_core-* target/debug/build/rullst-core/*/out/rullst_core-* 2>/dev/null | grep -v '\.' | head -1); echo $T
f=0; for i in $(seq 60); do $T server:: >/tmp/o 2>&1 || { f=$((f+1)); grep -E 'FAILED|panicked' /tmp/o | head -5; }; done; echo "failures $f of 60"
