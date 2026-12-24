set -u
git worktree add -q --detach ../base ac882187
sudo modprobe sch_netem || true
for t in base head; do
  if [ $t = head ]; then d=$PWD; else d=$PWD/../base; fi
  cp review-probes/review_wan.rs $d/rullst-core/src/server/review_wan.rs
  printf '\n#[cfg(test)]\n#[path = "review_wan.rs"]\nmod review_wan;\n' >> $d/rullst-core/src/server/limits.rs
  ( cd $d; CARGO_TARGET_DIR=$HOME/target-$t cargo test -q -p rullst-core --lib --no-run --message-format=json 2>/dev/null | grep -o '"executable":"[^"]*rullst_core-[^"]*"' | tail -1 | cut -d'"' -f4 > $HOME/bin-$t )
done
sudo tc qdisc add dev lo root netem delay 40ms rate 20mbit limit 10000 && echo "link: 20 Mbit/s, 80 ms round trip"
for cfg in "2000 100" "20000 100" "60000 100"; do set -- $cfg; export SIZE=$1 EVERY=$2
  for t in base head; do ( cd rullst-core; $(cat $HOME/bin-$t) server::limits::review_wan --nocapture 2>&1 | grep -aoE "OBS.*|panicked.*" | sed "s/^/$t: /" ); done
done
sudo tc qdisc del dev lo root
