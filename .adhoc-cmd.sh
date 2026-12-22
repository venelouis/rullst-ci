cargo fetch --locked; cargo test --no-fail-fast -p cargo-rullst --test oauth_scaffold_cli --test mail_scaffold_cli 2>&1 | grep -v Compiling
