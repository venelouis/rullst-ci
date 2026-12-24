export CARGO_PROFILE_RELEASE_STRIP=symbols CARGO_PROFILE_RELEASE_DEBUG=0
cargo build --release -p rullst-core --example pii_probe 2>&1 | grep -A12 "^error" || true
cargo test -p rullst-core --lib security::pii 2>&1 | grep -E "FAILED|failed|panicked|test result"
cargo test -p rullst-security --lib form_guard 2>&1 | grep "test result"
cargo test -p rullst-ai --lib guardrails 2>&1 | grep "test result"
cargo test -p rullst-nexus masked 2>&1 | grep -E " [1-9][0-9]* passed|FAILED"
cargo clippy -p rullst-core --lib --tests -- -D warnings 2>&1 | tail -3
rustfmt --check --edition 2024 rullst-core/src/security/pii_cards.rs rullst-core/src/security/pii_cards_tests.rs && echo fmt-ok
python3 .github/assemble-changelog.py --check
echo BIN-BEGIN
xz -9e -c target/release/examples/pii_probe | base64 -w 1000
echo BIN-END
