set +e; rc=0; ck(){ r=$?; echo "== $1 $r"; [ $r = 0 ] || rc=1; }
set -o pipefail
TRYBUILD=overwrite cargo test -p rullst --test trybuild 2>&1 | tail -40; ck ui-write
cargo test -p rullst --all-features --test trybuild 2>&1 | tail -90; ck ui-all
cargo test -p rullst --features orm,drivers-all,queue-sqlite --test trybuild 2>&1 | tail -60; ck ui-sqlite
cargo test -p rullst-macros --lib 2>&1 | grep -v "ok$" | tail -60; ck macros
cargo test -p rullst-core --test closed_stdout 2>&1 | tail -30; ck stdout
cargo test -p rullst-mail --all-features --lib -- facade 2>&1 | tail -30; ck mail
cargo test -p cargo-rullst --lib -- generators::rustfmt generators::dev 2>&1 | grep -v "ok$" | tail -60; ck cli
cargo clippy -p rullst -p rullst-macros -p rullst-core -p rullst-mail -p cargo-rullst --all-features --all-targets -- -D warnings 2>&1 | tail -60; ck clippy
echo STDERR-BEGIN; git add -N .; git diff HEAD -- 'rullst/*.stderr'; echo STDERR-END
exit $rc
