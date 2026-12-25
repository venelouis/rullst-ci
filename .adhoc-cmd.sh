F="REVIEW|test result|panicked|FAILED|^test |^error"
echo "=== head 20b87a7b3 ==="
cargo test -p rullst-auth --test zz_review_clock --test zz_review_nproc -- --nocapture --test-threads=1 2>&1 | grep -aE "$F" || true
echo "=== password.rs of 13.1.0-rc.2 ==="
git checkout ac882187a81096f07ebef76e08276c368af47c42 -- rullst-auth/src/auth/password.rs
cargo test -p rullst-auth --test zz_review_clock -- --nocapture --test-threads=1 2>&1 | grep -aE "$F" || true
