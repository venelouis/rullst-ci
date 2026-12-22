set +e
cargo test -p rullst-macros --lib 2>&1 | grep -E "result|FAILED|panicked"
cargo test -p cargo-rullst --lib 2>&1 | grep -E "result|FAILED|panicked"
python3 .github/assemble-changelog.py --check | tail -1; true
