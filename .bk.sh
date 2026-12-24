set +e
T() { cargo test -p rullst-core --features drivers-all --lib db::backup 2>&1 | grep -E "^error|FAILED|panicked|test result|left:|right:|keep:" -A4 | cut -c1-240; }
echo "=== new"; T
echo "=== product code of HEAD~1"; for f in previous restore; do git show HEAD~1:rullst-core/src/db/backup/$f.rs > rullst-core/src/db/backup/$f.rs; done; sed -i 's/^struct TempRestoreGuard(/pub(super) struct TempRestoreGuard(pub(super) /' rullst-core/src/db/backup/restore.rs; T
if [ "$RUNNER_OS" = Linux ]; then git checkout -q -- rullst-core; 
echo "=== strict-postgres,queue-sqlite without the dependency"; sed -i 's/queue-sqlite = \["dep:sqlx", "dep:libsqlite3-sys", /queue-sqlite = ["dep:sqlx", /' rullst-core/Cargo.toml; cargo check -p rullst-core --no-default-features --features strict-postgres,queue-sqlite 2>&1 | tail -12; fi
