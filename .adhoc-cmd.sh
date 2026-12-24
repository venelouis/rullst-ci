echo "== locks"; for l in $(git ls-files '*Cargo.lock'); do cargo metadata --locked --format-version 1 --manifest-path ${l%.lock}.toml >/dev/null 2>/tmp/e && echo "ok $l" || { echo "STALE $l"; tail -3 /tmp/e; }; done
echo "== graphs"
for f in "" "--features orm" "--features strict-postgres" "--features strict-mysql" "--features queue-redis,telemetry,storage-s3" "--features strict-sqlite" "--features queue-sqlite"; do echo "core [$f]: $(cargo tree -p rullst-core -e normal,build $f -i libsqlite3-sys 2>&1 | head -4 | tr '\n' ';')"; done
for f in "" "--features orm,strict-postgres" "--features orm,drivers-all"; do echo "rullst [$f]: $(cargo tree -p rullst -e normal,build $f -i libsqlite3-sys 2>&1 | head -4 | tr '\n' ';')"; done
echo "== public api / deps"
for c in rullst-core rullst-capital rullst-connect rullst-orm; do python3 .github/public-api.py --check $c 2>&1 | tail -2; done
python3 .github/check-public-dependencies.py 2>&1 | tail -3
python3 .github/check-strict-driver-graphs.py 2>&1 | tail -3
echo "== oldest libsqlite3-sys SQLx accepts"
cp Cargo.lock /tmp/lock; cargo update -p libsqlite3-sys --precise 0.30.1 2>&1 | tail -3
CARGO_TARGET_DIR=/tmp/told cargo test -p rullst-core --features strict-sqlite --lib db::backup 2>&1 | grep -E 'Compiling libsq|test result|FAILED|panicked|^error' ; cp /tmp/lock Cargo.lock
echo "== system SQLite"
sudo apt-get install -y -q libsqlite3-dev pkg-config >/dev/null 2>&1; pkg-config --modversion sqlite3
LIBSQLITE3_SYS_USE_PKG_CONFIG=1 CARGO_TARGET_DIR=/tmp/tsys cargo test -p rullst-core --features strict-sqlite --lib db::backup 2>&1 | grep -E 'test result|FAILED|panicked|^error'
ldd $(ls /tmp/tsys/debug/deps/rullst_core-* | grep -v '\.' | head -1) | grep sqlite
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
echo "== clippy"
cargo clippy -p rullst-core --features drivers-all,queue-sqlite --all-targets -- -D warnings 2>&1 | tail -4
cargo fmt --all --check && echo fmt ok
