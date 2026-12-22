cargo test -p cargo-rullst --lib -- generators::rustfmt 2>&1 | tail -40; cargo test -p rullst-core --test closed_stdout 2>&1 | tail -30
