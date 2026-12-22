set +e; rc=0; ck(){ r=$?; echo "== $1 $r"; [ $r = 0 ] || rc=1; }
set -o pipefail
cargo test -p rullst-core --test closed_stdout 2>&1 | tail -30; ck stdout
cp rullst-core/src/server/builder/startup.rs /tmp/s.rs; sed -i '0,/crate::server::console::stdout_line(format_args!(/s//let _ = 0; println!("{}", format!(/' rullst-core/src/server/builder/startup.rs
cargo test -p rullst-core --test closed_stdout 2>&1 | tail -30; echo "== expected-red $?"; cp /tmp/s.rs rullst-core/src/server/builder/startup.rs
cargo test -p rullst --test trybuild 2>&1 | tail -30; ck ui
cargo test -p rullst --all-features --test trybuild 2>&1 | tail -60; ck ui-all
cargo test -p rullst-orm --no-default-features --features strict-sqlite --test missing_feature_test 2>&1 | tail -40; ck orm-ui
cargo clippy -p rullst -p rullst-macros -p rullst-core -p rullst-mail -p cargo-rullst --all-features --all-targets -- -D warnings 2>&1 | tail -60; ck clippy
exit $rc
