cargo test -p rullst-orm --features strict-sqlite --test derive_with_imported_traits_test
cargo test -p rullst-orm --all-features --test derive_with_imported_traits_test
cargo test -p rullst-orm-macros
cargo clippy -p rullst-orm -p rullst-orm-macros --all-features --all-targets -- -D warnings
echo EXPECT-FAILURE; git show HEAD^1:rullst-orm-macros/src/models/delete_ops.rs > rullst-orm-macros/src/models/delete_ops.rs
if cargo test -p rullst-orm --features strict-sqlite --test derive_with_imported_traits_test > o 2>&1; then echo UNEXPECTED PASS; exit 1; fi; grep -A12 "^error" o | head -40
