cargo clippy -p rullst-connect --all-features --all-targets -- -D warnings 2>&1 | grep -v Compiling | tail -n 60; bash .bench.sh
