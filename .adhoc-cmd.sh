set +e; python3 .github/check-connect-sql.py 2>&1 | grep -E "test |panicked|left:|right:" -A1
