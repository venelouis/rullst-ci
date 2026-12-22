set +e; rc=0; ck(){ r=$?; echo "== $1 $r"; [ $r = 0 ] || rc=1; }
f(){ grep -vE '^(test .* ok$| *(Compiling|Downloaded|Downloading|Checking) )' ; }
set -o pipefail
cargo fmt --all --check; ck fmt
cargo test -p cargo-rullst --lib 2>&1 | f | tail -60; ck cli
cargo test -p rullst-mail --features mail-smtp --lib 2>&1 | f | tail -40; ck mail
cargo clippy -p cargo-rullst -p rullst-mail --all-features --all-targets -- -D warnings 2>&1 | f | tail -60; ck clippy
exit $rc
