set -o pipefail; cargo clippy --locked --workspace --all-features --all-targets -- -D warnings 2>&1 | tail -6
