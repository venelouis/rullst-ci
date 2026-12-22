
set +e
cargo test --locked -p rullst-ai --all-features --lib durable_audit 2>&1 | tail -45
cargo test --locked -p rullst-ai --test rag_memory_allocation --test durable_audit 2>&1 | tail -30
git show HEAD^:rullst-ai/Cargo.toml >/dev/null
N=$(grep -o "nightly-[0-9-]*" .github/public-api.py | head -1); rustup toolchain install $N --profile minimal >/dev/null 2>&1
python3 .github/public-api.py rullst-ai rullst-mail rullst-core rullst-security rullst-messaging rullst 2>&1 | tail -15
echo PATCH-BEGIN; git diff -- .github/public-api; echo PATCH-END
