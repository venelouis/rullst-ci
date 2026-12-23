for i in 1 2; do cargo test --locked -p rullst-ai --all-features --lib measure_growth_probe -- --nocapture 2>&1 | grep PROBE; echo; done; true
