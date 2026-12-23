cargo fmt --all --check && echo fmt ok
cargo clippy --workspace --all-features --locked -- -D warnings 2>&1 | tail -4
cargo clippy -p rullst-capital --all-features --all-targets --locked -- -D warnings 2>&1 | tail -3
RUSTDOCFLAGS="-D warnings" cargo doc -p rullst-capital --all-features --no-deps --locked 2>&1 | tail -3
rustup toolchain install nightly-2026-08-21 --profile minimal 2>&1 | tail -1
python3 .github/public-api.py --check rullst-capital && echo public api ok
