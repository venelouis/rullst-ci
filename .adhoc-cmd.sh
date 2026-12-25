cd zzq; bash gen.sh; cp src/work_queue.rs ../good.rs
v() { case $1 in
  asis) cat ../good.rs;;
  alone) sed 's/state\.threads > 1 \&\&/state.threads >= 1 \&\&/' ../good.rs;;
  uncounted) awk '/state\.threads -= 1;/ && !d {d=1; next} {print}' ../good.rs;;
  twosteps) awk '/state\.threads -= 1;/ {n++} /state\.threads -= 1;/ && n==1 {print "            drop(state); self.lock().threads -= 1;"; next} {print}' ../good.rs;;
esac; }
for m in asis twosteps alone uncounted; do
  v $m > src/work_queue.rs; echo "== $m, lines changed: $(diff ../good.rs src/work_queue.rs | grep -c '^[<>]')"
  cargo build -q --release --features loom 2>e1 || { tail -20 e1; exit 1; }; cp target/release/zzq l-$m
  cargo build -q --release --features shuttle 2>e1 || { tail -20 e1; exit 1; }; cp target/release/zzq s-$m
done
run() { timeout 1500 "${@:2}" > out-$1 2>&1; echo "$1: exit $?, $(grep -c COMPLETE out-$1) complete, $(grep -c 'cut short' out-$1) cut short | $(grep -iE '^shuttle|^ok|deadlock|left:|right:|waiting, threads|more than' out-$1 | head -12 | cut -c1-170)" > res-$1; }
for b in 2 3; do for m in asis twosteps; do run loom-crowd-$b-$m ./l-$m crowd $b & done; wait; done
for m in twosteps alone uncounted; do run shuttle-$m ./s-$m 500000 & done; wait
run shuttle-asis ./s-asis 1000000
cat res-*
