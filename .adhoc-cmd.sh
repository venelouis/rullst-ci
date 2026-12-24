export CARGO_PROFILE_RELEASE_STRIP=symbols CARGO_PROFILE_RELEASE_DEBUG=0
cargo build --release -p rullst-core --example pii_probe
cargo test -p rullst-core --lib security::pii 2>&1 | tail -60
cargo test -p rullst-core --lib security 2>&1 | tail -8
cargo test -p rullst-security --lib form_guard 2>&1 | tail -30
cargo test -p rullst-ai --lib guardrails 2>&1 | tail -8
cargo test -p rullst-nexus masked 2>&1 | grep -E "test result|FAILED|failed" 
cargo clippy -p rullst-core --lib --tests -- -D warnings 2>&1 | tail -5
rustfmt --check --edition 2024 rullst-core/src/security/pii_cards.rs rullst-core/src/security/pii_cards_tests.rs && echo fmt-ok
python3 .github/assemble-changelog.py --check
ls -l target/release/examples/pii_probe
echo BIN-BEGIN
xz -9e -c target/release/examples/pii_probe | base64 -w 1000
echo BIN-END
