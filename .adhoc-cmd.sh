for i in 1 2 3 4 5; do cargo test --locked -p rullst-ai --all-features --lib guardrails 2>&1 | grep -E "FAILED|^test result: .* [1-9][0-9]* passed"; done; true
