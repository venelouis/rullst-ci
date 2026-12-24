set -u
git worktree add -q --detach ../base ac882187
for t in head base; do
  if [ $t = head ]; then d=$PWD; else d=$PWD/../base; fi
  cd $d
  CARGO_TARGET_DIR=$PWD/target cargo test -q -p rullst-core --lib --no-run 2>&1 | tail -3
  for i in $(seq 1 25); do
    CARGO_TARGET_DIR=$PWD/target cargo test -q -p rullst-core --lib -- server::limits unmatched known_keys rate_limit 2>&1 | grep -aE "^test result|^    server|^    [a-z_]+::" | sort -u | sed "s/^/$t $i: /; s/finished in.*//"
  done
  cd - >/dev/null
done
