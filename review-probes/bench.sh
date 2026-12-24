set -u
sudo apt-get install -y -q valgrind >/dev/null 2>&1
git worktree add -q --detach ../base ac882187
for t in "$PWD" "$PWD/../base"; do
  cp review-probes/review_bench.rs $t/rullst-core/src/server/review_bench.rs
  printf '\n#[cfg(test)]\n#[path = "review_bench.rs"]\nmod review_bench;\n' >> $t/rullst-core/src/server/limits.rs
done
export CARGO_PROFILE_RELEASE_LTO=false
for t in head base; do
  if [ $t = head ]; then d=$PWD; else d=$PWD/../base; fi
  ( cd $d; CARGO_TARGET_DIR=$HOME/target-$t cargo test -q --release -p rullst-core --lib --no-run --message-format=json 2>/dev/null | grep -o '"executable":"[^"]*rullst_core-[^"]*"' | tail -1 | cut -d'"' -f4 > $HOME/bin-$t )
  echo "$t $(cat $HOME/bin-$t)"
done
H=$(cat $HOME/bin-head); B=$(cat $HOME/bin-base); T="limits::review_bench::bench_serve --exact --nocapture"
$H --list 2>/dev/null | grep review_bench
one() { timeout 60 "$1" server::$T 2>/dev/null | grep -o "BENCH.*" | cut -d' ' -f2; }
for cfg in "bare 1 0" "bare 32 0" "prod 1 0" "prod 32 0" "bare 32 1"; do
  set -- $cfg; export KIND=$1 DEPTH=$2; if [ $3 = 1 ]; then export LIMITED=1; else unset LIMITED; fi
  if [ $DEPTH = 1 ]; then export BATCHES=20000; else export BATCHES=2000; fi
  h=(); b=()
  one $H >/dev/null; one $B > /dev/null
  for r in $(seq 1 15); do
    if [ $((r % 2)) = 0 ]; then h+=($(one $H)); b+=($(one $B)); else b+=($(one $B)); h+=($(one $H)); fi
  done
  echo "$cfg n=${#b[@]}/${#h[@]}"; python3 - "$cfg" "${b[*]}" "${h[*]}" <<'P'
import sys,statistics as s
b=[float(x) for x in sys.argv[2].split()];h=[float(x) for x in sys.argv[3].split()]
d=[y-x for x,y in zip(b,h)]
print(f"[{sys.argv[1]}] ns CPU/request base median {s.median(b):.0f} (min {min(b):.0f}) head median {s.median(h):.0f} (min {min(h):.0f}) paired diff median {s.median(d):+.0f} iqr {s.quantiles(d,n=4)[0]:+.0f}..{s.quantiles(d,n=4)[2]:+.0f} n={len(d)}")
P
done
ir() { DEPTH=$3 BATCHES=$2 KIND=$4 timeout 600 valgrind --tool=callgrind --callgrind-out-file=/dev/null "$1" server::$T 2>&1 | grep -oE "Collected : [0-9]+" | grep -oE "[0-9]+"; }
unset LIMITED
for k in bare prod; do for t in base head; do
  bin=$(cat $HOME/bin-$t); a=$(ir $bin 1000 1 $k); c=$(ir $bin 11000 1 $k)
  echo "callgrind $k $t: instructions per request (client included) $(( (c - a) / 11000 ))"
done; done
