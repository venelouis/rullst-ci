set +e; rc=0; ck(){ r=$?; echo "== $1 $r"; [ $r = 0 ] || rc=1; }
set -o pipefail
TRYBUILD=overwrite cargo test -p rullst-orm --no-default-features --features strict-sqlite --test missing_feature_test 2>&1 | tail -60; ck ui
cargo clippy -p rullst-orm --no-default-features --features strict-sqlite --all-targets -- -D warnings 2>&1 | tail -30; ck clippy
cargo clippy -p rullst-orm --all-features --all-targets -- -D warnings 2>&1 | tail -30; ck clippyall
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p rullst-orm -p rullst-core -p rullst-macros 2>&1 | tail -20; ck doc
echo STDERR-BEGIN; git add -N .; git diff -- 'rullst-orm/*.stderr'; echo STDERR-END
exit $rc
