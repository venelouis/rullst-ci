set +e
cargo fetch --locked >/dev/null 2>&1
cargo install --locked cargo-mutants 2>&1 | tail -1
python3 .github/check-connect-sql.py --mutants 'mysql.rs' 2>&1 | grep -E "MISSED|TIMEOUT|FAILED|mutants tested|^ERROR"
python3 .github/check-privacy-postgres.py --mutants 'age_assurance/postgres.rs' 2>&1 | grep -E "MISSED|TIMEOUT|FAILED|mutants tested|^ERROR|error:"
