cargo fetch --locked; cargo test --locked -p cargo-rullst --features maintainer-tools --test chat_scaffold_cli; cargo test --locked -p cargo-rullst --features maintainer-tools --lib -- chat upgrade
