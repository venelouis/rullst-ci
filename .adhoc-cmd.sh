cargo clippy --locked -p cargo-rullst -p rullst-nexus --all-features --all-targets -- -D warnings > /tmp/o 2>&1 || echo EXIT; tail -12 /tmp/o
