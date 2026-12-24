set -u
git worktree add -q --detach ../base ac882187
cp review-probes/review_bench.rs rullst-core/src/server/review_bench.rs
printf '\n#[cfg(test)]\n#[path = "review_bench.rs"]\nmod review_bench;\n' >> rullst-core/src/server/limits.rs
date
CARGO_TARGET_DIR=$HOME/target-head cargo test -q -p rullst-core --lib --no-run 2>&1 | tail -20
date
for k in bare prod; do for d in 1 32; do echo "== $k $d"; date; KIND=$k DEPTH=$d BATCHES=500 CARGO_TARGET_DIR=$HOME/target-head timeout 60 cargo test -q -p rullst-core --lib bench_serve -- --nocapture 2>&1 | grep -v "GET /" | tail -8 | cut -c1-300; done; done
date
