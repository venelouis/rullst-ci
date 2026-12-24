set -u
git worktree add -q --detach ../base ac882187
for t in head base; do
  if [ $t = head ]; then d=$PWD; else d=$PWD/../base; fi
  cp review-probes/review_e2e.rs $d/rullst-security/tests/review_e2e.rs
  ( cd $d; export CARGO_TARGET_DIR=$HOME/target-$t; cargo test -q -p rullst-security --test review_e2e -- --nocapture 2>&1 | grep -aE "OBS|^error|panicked|test result| --> " | sed "s/^/$t: /" )
done
