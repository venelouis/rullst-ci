#!/usr/bin/env bash
# The same checks the robot runs. Run them here before sending.
set -euo pipefail
cd "$(dirname "$0")/.."

step() { echo "== $1"; shift; "$@"; }

step "format" cargo fmt --check
step "common mistakes" cargo clippy --locked --all-targets -- -D warnings
step "tests" cargo test --locked --quiet
step "recipes" bash bin/recipes.sh .github/workflows
echo "Everything passed."
