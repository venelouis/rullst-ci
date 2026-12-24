set -e
rustup target add aarch64-apple-darwin x86_64-apple-darwin aarch64-unknown-linux-gnu >/dev/null 2>&1
cargo fetch -q
D=$(ls -d ~/.cargo/registry/src/*/libsqlite3-sys-* | head -3); echo "$D"
grep -rn -A6 'fn sqlite3_db_config' $D --include=*.rs | grep -v loadable | cut -d/ -f9- | head -24
mkdir -p /tmp/abi; cat > /tmp/abi/a.rs <<'R'
#![no_std]
use core::ffi::{c_int, c_void};
unsafe extern "C" { fn sqlite3_db_config(db: *mut c_void, op: c_int, ...) -> c_int; }
#[unsafe(no_mangle)] pub unsafe fn call(db: *mut c_void, now: *mut c_int) -> c_int { unsafe { sqlite3_db_config(db, 1006, 1 as c_int, now) } }
R
for t in aarch64-apple-darwin aarch64-unknown-linux-gnu x86_64-unknown-linux-gnu; do echo "=== $t"; rustc --edition 2024 -O --crate-type lib --emit asm --target $t -o /tmp/abi/$t.s /tmp/abi/a.rs; grep -vE '^\s*\.|^\s*;' /tmp/abi/$t.s | head -30; done
