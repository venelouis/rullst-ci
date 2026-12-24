cargo test -p cargo-rullst --test generated_format_cli 2>&1 | tail -30; cargo test -p cargo-rullst --lib -- format_written rustfmt migration_index 2>&1 | tail -8
