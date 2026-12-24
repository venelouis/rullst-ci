set -x
cargo test -p rullst-core --features drivers-all --lib db::backup 2>&1 | tail -15
cargo test -p rullst-core --features queue-sqlite --lib db::backup 2>&1 | grep -E 'test result|FAILED|error' 
cargo test -p rullst-core --features strict-sqlite --lib test_logging 2>&1 | grep -E 'test result|FAILED|error' 
cargo test -p rullst-capital --all-features 2>&1 | grep -E 'Running|test result|FAILED|panicked|error' 
python3 .github/check-connect-sql.py 2>&1 | tail -30
python3 .github/check-unsafe-allowlist.py
python3 .github/assemble-changelog.py --check
