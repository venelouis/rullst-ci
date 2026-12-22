sudo sysctl -w net.ipv4.ip_unprivileged_port_start=0
set +e
cargo test -p rullst-mail --lib --features mail-smtp -- --nocapture --test-threads=1 zz_ 2>&1 | grep -E "^error|^ +-->|^(test .*)?(M|D|S|T|C) |panicked at raw|panicked at rullst-mail|test result|FAILED"  | grep -v "in between"
cargo test -p rullst-mail --all-features 2>&1 | grep -E "^error|FAILED|panicked|test result"
