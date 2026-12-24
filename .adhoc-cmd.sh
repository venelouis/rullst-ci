set -x
uname -m; rustc -vV
cargo test -p rullst-core --features drivers-all --lib db::backup 2>&1 | grep -E 'test result|FAILED|panicked|error'
