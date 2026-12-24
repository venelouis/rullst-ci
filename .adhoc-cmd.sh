set -e
cargo fmt --all --check
cargo clippy -p rullst-core -p rullst-security -p cargo-rullst --all-targets --all-features -- -D warnings
cargo test -p rullst-core --lib -- unmatched honeypot static_cache stack stream_end
cargo test -p rullst-core --test unknown_configuration_keys
cargo test -p rullst-security --test honeypot_unmatched_paths
cargo test -p rullst-security honey
cargo test -p cargo-rullst --bins --lib -- rullst_toml || cargo test -p cargo-rullst -- rullst_toml
cargo install --locked cargo-public-api 2>&1 | tail -1
rustup toolchain install nightly-2026-08-21 --profile minimal >/dev/null 2>&1
python3 .github/public-api.py --check rullst-core && echo PUBLIC-API-CORE-OK
python3 .github/public-api.py --check rullst-security && echo PUBLIC-API-SECURITY-OK
sed -i '/^        report_unknown_keys(&unknown_keys);$/s/.*/        let _ = \&unknown_keys;/' rullst-core/src/server/builder/startup.rs
git diff --stat -- rullst-core/src/server/builder/startup.rs
echo WITHOUT-CALL
if cargo test -p rullst-core --test unknown_configuration_keys; then echo STILL-PASSES; exit 1; else echo FAILS-AS-EXPECTED; fi
