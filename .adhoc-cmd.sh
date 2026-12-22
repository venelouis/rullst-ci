set +e; rc=0; ck(){ r=$?; echo "== $1 $r"; [ $r = 0 ] || rc=1; }
f(){ grep -vE '^(test .* ok$| *(Compiling|Downloaded|Downloading|Checking) )' ; }
set -o pipefail
cargo test -p rullst-macros 2>&1 | f | tail -60; ck macros
cargo test -p rullst-core --all-features --test memoize_functions 2>&1 | f | tail -80; ck memoize
cargo test -p rullst-core --all-features --lib -- cache 2>&1 | f | tail -40; ck cache
TRYBUILD=overwrite cargo test -p rullst-core --all-features --test trybuild 2>&1 | f | tail -15; ck ui
cargo clippy -p rullst-macros -p rullst-core --all-features --all-targets -- -D warnings 2>&1 | f | tail -80; ck clippy
echo STDERR-BEGIN; git add -N .; git diff -- '*.stderr'; echo STDERR-END
exit $rc
