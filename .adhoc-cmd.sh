cargo fetch
cargo test -p cargo-rullst --test chat_scaffold_cli -- --include-ignored 2>&1 | tail -6
python3 .github/public-api.py --check rullst-core rullst-ai rullst-auth rullst-mail rullst-security 2>&1 | tail -5; echo "public-api exit ${PIPESTATUS[0]}"
RUSTDOCFLAGS="-D warnings" cargo doc -q --no-deps --all-features -p rullst-core -p rullst-ai -p rullst-auth -p rullst-mail -p rullst-security 2>&1 | grep -E "^(error|warning)" ; echo docs done
