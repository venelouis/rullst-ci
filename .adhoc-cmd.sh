cargo test -p rullst-orm-macros 2>&1 | grep -E "^test |result|panicked|mismatch"; cargo test -p rullst-mail --all-features --lib facade 2>&1 | grep -E "result|FAILED|panicked"
