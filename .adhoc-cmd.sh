cargo test -p cargo-rullst --test pwa_scaffold_cli --test age_gate_scaffold_cli --test privacy_scaffold_cli 2>&1 | grep -E "^test |test result|panicked|^error|too long"
