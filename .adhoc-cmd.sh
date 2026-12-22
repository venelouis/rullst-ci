cargo fetch --locked 2>&1 | tail -1; cargo test -p cargo-rullst --test realtime_chat_scaffold_cli 2>&1 | grep -E 'test result|FAILED|panicked|^error' -A4
