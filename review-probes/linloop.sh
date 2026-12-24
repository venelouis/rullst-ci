set -u
git worktree add -q --detach ../base ac882187
export CARGO_TERM_COLOR=never
for t in head base; do
  if [ $t = head ]; then d=$PWD; else d=$PWD/../base; fi
  ( cd $d; CARGO_TARGET_DIR=$HOME/target-$t cargo test -q -p rullst-core --lib --no-run --message-format=json 2>/dev/null | grep -o '"executable":"[^"]*rullst_core-[^"]*"' | tail -1 | cut -d'"' -f4 > $HOME/bin-$t )
done
for f in "server::limits" "server::limits known_keys unmatched rate_limit" ""; do
for i in $(seq 1 60); do
  [ -z "$f" ] && [ $i -gt 6 ] && break
  for t in base head; do
    if [ $t = head ]; then d=$PWD; else d=$PWD/../base; fi
    ( cd $d/rullst-core; $(cat $HOME/bin-$t) $f > $HOME/out 2>&1; grep -aE "^test .*FAILED" $HOME/out | sed "s/^/$t [$f] /" >> $HOME/fails; echo "$t [$f]" >> $HOME/runs )
  done
done; done
echo RUNS; sort $HOME/runs | uniq -c; echo FAILS; sort $HOME/fails | uniq -c
