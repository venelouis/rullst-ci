nproc; R=$PWD
git worktree add -q ../head 28baa37a1; mkdir -p ../head/rullst-core/examples ../head/rullst-auth/examples; cp rullst-core/examples/zz_q.rs ../head/rullst-core/examples/; cp rullst-auth/examples/zz_pw.rs ../head/rullst-auth/examples/; cp rullst-auth/Cargo.toml ../head/rullst-auth/; mkdir -p ../bin; B=$R/../bin
for v in head part; do d=$R; [ $v = part ] || d=$R/../head; (cd $d; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q -p rullst-core --example zz_q; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q -p rullst-auth --example zz_pw); cp $R/../t-$v/release/examples/zz_pw $B/pw-$v; cp $R/../t-$v/release/examples/zz_q $B/q-$v; done
cargo test -q -p rullst-core --lib work_queue 2>&1 | grep "test result"
( cd zzq; bash gen.sh; cargo build -q --release --features loom 2>/dev/null; cp target/release/zzq l; cargo build -q --release --features shuttle 2>/dev/null; cp target/release/zzq s
  ( ./l two 3 > two 2>&1; echo "exit $?" >> two ) & ( ./l unpolled 3 > unpolled 2>&1; echo "exit $?" >> unpolled ) & ( ./l three 2 > three 2>&1; echo "exit $?" >> three ) & ( timeout 1500 ./s 500000 > sh 2>&1; echo "exit $?" >> sh ) & wait
  for f in two unpolled three; do echo "loom $f: $(grep -c COMPLETE $f) complete, $(grep -c 'cut short' $f) cut short, $(tail -n 1 $f)"; done; grep "^shuttle\|^exit\|^deadlock\|assert" sh | head -5 )
for p in 1 2 4; do $B/q-part stress $p 20 1; done; WORKERS=2 taskset -c 0,1 $B/q-part stress 4 20 1; $B/q-part runtimes
for l in 0.5 0.8 0.95; do for v in head part; do echo "$v"; $B/q-$v held 4 $l 15; done; done
docker pull -q ubuntu:24.04
for r in 1 2; do for c in "--pids-limit 7" "--pids-limit 6" "--pids-limit 5"; do for v in head part; do echo "== container $c"; docker run -d --name z$v $c --cpus 1 --memory 128m -e WORKERS=4 -v $B:/b:ro ubuntu:24.04 /b/pw-$v small $v 60 > /dev/null; timeout 45 docker wait z$v > /dev/null || echo "NOT FINISHED after 45 s"; docker logs z$v 2>&1 | tail -n 1 | cut -c1-260; docker rm -f z$v > /dev/null; done; done; done
