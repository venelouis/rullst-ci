cargo test -p rullst-core --lib --all-features security > o.txt 2>&1 || r=1; grep -A5 "FAILED\|panicked\|^test result\|^error" o.txt; exit ${r:-0}
