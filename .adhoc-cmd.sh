cargo test -p cargo-rullst --all-features chat -- --include-ignored 2>&1 | grep -E "^test |test result: .* [1-9][0-9]* passed|FAILED|panicked|^error" 
cargo fetch -q; cargo test -p cargo-rullst --test chat_scaffold_cli -- --include-ignored 2>&1 | tail -40
python3 .github/public-api.py --check rullst-core rullst-ai rullst-auth rullst-mail rullst-security; echo "public-api exit $?"
RUSTDOCFLAGS="-D warnings" cargo doc -q --no-deps --all-features -p rullst-core -p rullst-ai -p rullst-auth -p rullst-mail -p rullst-security && echo docs ok
