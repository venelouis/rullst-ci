set +e
rustup toolchain install 1.96.0 --profile minimal >/dev/null 2>&1
cargo +1.96.0 test --locked -p rullst-security --all-features --lib form_guard 2>&1 | tail -30; echo "RC msrv ${PIPESTATUS[0]}"
cargo build --locked -p rullst-security --no-default-features 2>&1 | tail -3; echo "RC nodefault ${PIPESTATUS[0]}"
cargo clippy --locked -p rullst-security --lib --all-features -- -D warnings -D clippy::unwrap_used -D clippy::expect_used -D clippy::panic -D clippy::todo -D clippy::unimplemented 2>&1 | tail -20; echo "RC zeropanic ${PIPESTATUS[0]}"
RUSTDOCFLAGS="-D warnings" cargo doc --locked -p rullst-security --all-features --no-deps 2>&1 | tail -20; echo "RC doc ${PIPESTATUS[0]}"
