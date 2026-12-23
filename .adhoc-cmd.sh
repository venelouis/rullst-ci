cargo test --locked -p rullst-connect --all-features --lib 2>&1 | tail -4; python3 .github/check-connect-sql.py 2>&1 | tail -12; python3 .github/check-auth-session-registry.py 2>&1 | tail -8
