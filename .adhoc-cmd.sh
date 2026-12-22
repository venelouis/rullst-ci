set +e
cargo test -p rullst-mail --all-features --test log_driver_closed_stdout 2>&1 | grep -E "^test |result|^error"
cargo test -p rullst-mail --test log_driver_closed_stdout 2>&1 | grep -E "^test |result|^error"
true
