set -x
cargo test -p rullst-orm --all-features --test derive_with_imported_traits_test 2>&1 | tail -15
ls rullst-orm*/tests | grep derive_with
git checkout -q HEAD~8 -- rullst-orm-macros/src 2>/dev/null || git fetch -q --depth 60 origin; B=$(git log --format=%H --grep='prepare 13.1.0-rc.2 (#1154)' -1); git checkout -q $B -- rullst-orm-macros/src && cargo test -p rullst-orm --test derive_with_imported_traits_test 2>&1 | grep -E "^error|test result" | head; git checkout -q HEAD -- rullst-orm-macros/src
cargo test -p rullst-studio --lib listen 2>&1 | tail -8
cargo test -p cargo-rullst --lib -- format_written rustfmt migration_index orm_feature doctor 2>&1 | tail -8
time cargo test -p cargo-rullst --test generated_format_cli 2>&1 | tail -10
cargo test -p cargo-rullst --test chat_scaffold_cli -- --include-ignored 2>&1 | tail -12
for d in rullst-iot rullst; do time cargo metadata --locked --manifest-path $d/fuzz/Cargo.toml --format-version 1 >/dev/null; done
sed -n '/^serde = /p' Cargo.toml
