cargo test -p cargo-rullst --lib generators::consumer_files 2>&1 | grep -E "test result|FAILED|panicked|^error"
