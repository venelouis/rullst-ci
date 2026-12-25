nproc; R=$PWD
git worktree add -q ../head 28baa37a1; mkdir -p ../head/rullst-auth/examples; cp rullst-auth/examples/zz_pw.rs ../head/rullst-auth/examples/; cp rullst-auth/Cargo.toml ../head/rullst-auth/; mkdir -p ../bin; B=$R/../bin
cargo test -q -p rullst-auth --test zz_paused -- --nocapture 2>&1 | grep -E "PAUSED|error|panicked"
cargo test -q -p rullst-ai --test zz_paused -- --nocapture 2>&1 | grep -E "PAUSED|error|panicked"
for v in head new; do d=$R; [ $v = new ] || d=$R/../head; (cd $d; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q -p rullst-auth --example zz_pw); cp $R/../t-$v/release/examples/zz_pw $B/pw-$v; done
CARGO_TARGET_DIR=$R/../t-new cargo build --release -q -p rullst-core --example zz_q; cp $R/../t-new/release/examples/zz_q $B/q-new
CARGO_TARGET_DIR=$R/../t-new cargo build --release -q -p rullst-security --example zz_reach; X=$R/../t-new/release/examples/zz_reach
for g in rasp waf; do echo "-- batch polled by its route"; timeout 90 $X $g batch-32 || echo "exit $?"; echo "-- each request in its own task"; SPAWN=1 timeout 90 $X $g batch-32 || echo "exit $?"; done
( cd zzq; bash gen.sh; cargo build -q --release --features loom 2>e1 || tail -20 e1; cp target/release/zzq l; cargo build -q --release --features shuttle 2>e2 || tail -20 e2; cp target/release/zzq s
  ./l broken 2>&1 | grep -i "assert\|waiting\|ok " | head -3 || true
  ( ./l two 3 > two 2>&1; echo "exit $?" >> two ) & ( ./l unpolled 3 > unpolled 2>&1; echo "exit $?" >> unpolled ) & ( ./l three 2 > three 2>&1; echo "exit $?" >> three ) & ( timeout 1500 ./s 500000 > sh 2>&1; echo "exit $?" >> sh ) & wait
  for f in two unpolled three; do echo "loom $f: $(grep -c COMPLETE $f) complete, $(grep -c 'cut short' $f) cut short, $(tail -n 1 $f)"; done; grep "^shuttle\|^exit\|^deadlock\|assert" sh | head -5 )
for p in 1 2 4; do $B/q-new stress $p 20 1; done; WORKERS=2 taskset -c 0,1 $B/q-new stress 4 20 1; $B/q-new runtimes
docker pull -q ubuntu:24.04
for r in 1 2; do for c in "--pids-limit 7" "--pids-limit 6" "--pids-limit 5"; do for v in head new; do echo "== container $c"; docker run -d --name z$v $c --cpus 1 --memory 128m -e WORKERS=4 -v $B:/b:ro ubuntu:24.04 /b/pw-$v small $v 60 > /dev/null; timeout 45 docker wait z$v > /dev/null || echo "NOT FINISHED after 45 s"; docker logs z$v 2>&1 | tail -n 1 | cut -c1-260; docker rm -f z$v > /dev/null; done; done; done
