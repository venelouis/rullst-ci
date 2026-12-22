set +e; rc=0; ck(){ r=$?; echo "== $1 $r"; [ $r = 0 ] || rc=1; }
f(){ grep -vE '^(test .* ok$| *(Compiling|Downloaded|Downloading|Checking) )' ; }
set -o pipefail
TRYBUILD=overwrite cargo test -p rullst-orm-macros 2>&1 | f | tail -60; ck ormmacros
TRYBUILD=overwrite cargo test -p rullst-core --features orm --test trybuild 2>&1 | tail -30; ck coreui
cargo test -p rullst-core --features orm --lib 2>&1 | f | tail -40; ck corelib
cargo test -p rullst-macros 2>&1 | f | tail -40; ck macros
cargo clippy -p rullst-macros -p rullst-orm-macros -p rullst-core --all-features --all-targets -- -D warnings 2>&1 | f | tail -60; ck clippy
echo STDERR-BEGIN; git add -N .; git diff -- '*.stderr'; echo STDERR-END
exit $rc
