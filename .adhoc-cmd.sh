nproc; R=$PWD
git worktree add -q ../head 28baa37a1; mkdir -p ../head/rullst-auth/examples; cp rullst-auth/examples/zz_pw.rs ../head/rullst-auth/examples/; cp rullst-auth/Cargo.toml ../head/rullst-auth/; mkdir -p ../bin; B=$R/../bin
for v in head new; do d=$R; [ $v = new ] || d=$R/../head; (cd $d; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q -p rullst-auth --example zz_pw); cp $R/../t-$v/release/examples/zz_pw $B/pw-$v; done
CARGO_TARGET_DIR=$R/../t-new cargo build --release -q -p rullst-core --example zz_q; cp $R/../t-new/release/examples/zz_q $B/q-new
st() { for t in 1 2 3 4 5 6; do if "$@" > so 2>&1; then cat so; return; fi; tail -n 3 so; grep -q "OS can't spawn worker thread" so || return 1; echo "(Tokio itself could not start a thread; again)"; done; echo "gave up"; return 1; }
for r in 1 2 3; do for p in 1 2 4; do st $B/q-new stress $p 20 1; done; st env WORKERS=2 taskset -c 0,1 $B/q-new stress 4 20 1; done; $B/q-new runtimes
docker pull -q ubuntu:24.04
for r in 1 2; do for c in "--pids-limit 7" "--pids-limit 6" "--pids-limit 5"; do for v in head new; do echo "== container $c"; docker run -d --name z$v $c --cpus 1 --memory 128m -e WORKERS=4 -v $B:/b:ro ubuntu:24.04 /b/pw-$v small $v 60 > /dev/null; timeout 45 docker wait z$v > /dev/null || echo "NOT FINISHED after 45 s"; docker logs z$v 2>&1 | tail -n 1 | cut -c1-260; docker rm -f z$v > /dev/null; done; done; done
