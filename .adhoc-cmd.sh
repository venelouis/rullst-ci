cd zzq; bash gen.sh; cp src/work_queue.rs ../good.rs
v() { case $1 in
  asis) cat ../good.rs;;
  alone) sed 's/state\.threads > 1 \&\&/state.threads >= 1 \&\&/' ../good.rs;;                         # leaves although nobody else is counted
  uncounted) awk '/state\.threads -= 1;/ && !d {d=1; next} {print}' ../good.rs;;                      # leaves without giving its place back
  twosteps) awk '/state\.threads -= 1;/ {n++} /state\.threads -= 1;/ && n==1 {print "            drop(state); self.lock().threads -= 1;"; next} {print}' ../good.rs;;  # decides and counts in two steps (own-work exit)
  lasttwo) awk '/state\.threads -= 1;/ {n++} /state\.threads -= 1;/ && n==2 {print "            drop(state); self.lock().threads -= 1;"; next} {print}' ../good.rs;;    # the same for the empty-queue exit
esac; }
for m in asis alone uncounted twosteps lasttwo; do
  v $m > src/work_queue.rs; [ $m = asis ] || { cmp -s src/work_queue.rs ../good.rs && echo "variant $m changed nothing"; diff ../good.rs src/work_queue.rs | head -6 || true; }
  cargo build -q --release --features loom 2>e1 || { tail -20 e1; exit 1; }
  for s in two unpolled three; do
    if timeout 900 ./target/release/zzq $s 2 > out 2>&1; then echo "$m $s: PASSED, $(grep -c COMPLETE out) complete, $(grep -c 'cut short' out) cut short"
    else echo "$m $s: exit $?, after $(grep -c COMPLETE out) setups | $(grep -iE 'deadlock|panicked|left:|right:|waiting, threads|more than' out | head -4 | tr '\n' ' ' | cut -c1-420)"; fi
  done
done
cp ../good.rs src/work_queue.rs; echo "--- the author's broken copy, all output"; cargo build -q --release --features loom; ./target/release/zzq broken 2>&1 | head -6 | cut -c1-300 || true
