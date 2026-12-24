set -u
git worktree add -q --detach ../base ac882187
for t in "$PWD" "$PWD/../base"; do
  cp review-probes/review_probes.rs $t/rullst-core/src/server/review_probes.rs
  printf '\n#[cfg(test)]\n#[path = "review_probes.rs"]\nmod review_probes;\n' >> $t/rullst-core/src/server/limits.rs
done
for t in head base; do
  if [ $t = head ]; then d=$PWD; else d=$PWD/../base; fi
  ( cd $d; export CARGO_TARGET_DIR=$HOME/target-$t; cargo test -q -p rullst-core --lib review_probes -- --nocapture --test-threads=1 2>&1 | grep -E "^OBS|OBS p|error|panicked|test result|warning: unused" | sed 's/.*\(OBS\)/\1/' | sed "s/^/$t: /" )
done
