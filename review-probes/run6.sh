set -u
git worktree add -q --detach ../base ac882187
for t in head base; do
  if [ $t = head ]; then d=$PWD; else d=$PWD/../base; fi
  cp review-probes/review_start.rs $d/rullst-core/tests/review_start.rs
  sed -i 's/^\[dev-dependencies\]$/[dev-dependencies]\nhyper = { workspace = true }\nhyper-util = { workspace = true, features = ["server-auto"] }/' $d/rullst-core/Cargo.toml
  ( cd $d; export CARGO_TARGET_DIR=$HOME/target-$t; cargo test -q -p rullst-core --test review_start -- --nocapture 2>&1 | grep -aE "OBS|^error|panicked|test result| --> " | sed "s/^/$t: /" )
done
cargo test -q -p cargo-rullst rullst_toml 2>&1 | grep -aE "^test result|FAILED|^error" | sort | uniq -c
