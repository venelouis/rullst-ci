set +e
cargo install --locked cargo-mutants 2>&1 | tail -1
python3 .github/check-connect-sql.py --mutants 'mysql.rs' 2>&1 | grep -vE "Pull|Download|Compiling" | tail -40
find . -name missed.txt -o -name timeout.txt | xargs -r tail -n +1
