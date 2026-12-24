nproc; lscpu | grep "Model name" || true
R=$PWD; git worktree add -q ../base ac882187a; mkdir -p ../bin ../base/rullst-auth/examples ../base/rullst-mail/examples
cp rullst-auth/examples/zz_pw.rs ../base/rullst-auth/examples/; cp rullst-mail/examples/zz_mail.rs ../base/rullst-mail/examples/; cp rullst-auth/Cargo.toml ../base/rullst-auth/Cargo.toml
for v in base new; do d=$R; [ $v = new ] || d=$R/../$v; (cd $d; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q -p rullst-auth --example zz_pw; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q -p rullst-mail --example zz_mail); cp $R/../t-$v/release/examples/zz_pw $R/../bin/pw-$v; cp $R/../t-$v/release/examples/zz_mail $R/../bin/mail-$v; done
B=$R/../bin; p() { $B/pw-$v $1 $v $2; }
for v in base new; do p paused; $B/mail-$v $v; done
for r in 1 2 3; do for v in base new; do p one; done; done
for r in 1 2 3; do for n in 16 200 1000; do for v in base new; do p burst $n; done; done; done
for r in 1 2; do for x in 0.5 0.9; do for v in base new; do p open $x; done; done; done
for r in 1 2; do for x in 0 16; do for v in base new; do p known $x; done; done; done
for v in base new; do p order; p left; p leave; p leave; done
echo "-- max_blocking_threads(1)"; for v in base new; do POOL=1 $B/pw-$v burst $v 100; done
echo "-- one CPU, one worker"; for r in 1 2; do for v in base new; do WORKERS=1 taskset -c 0 $B/pw-$v burst $v 100; WORKERS=1 taskset -c 0 $B/pw-$v one $v; done; done
docker pull -q ubuntu:24.04
for c in "--pids-limit 100 --cpus 1 --memory 128m" "--pids-limit 100 --cpus 0.25 --memory 128m" "--pids-limit 6 --cpus 1 --memory 128m" "--pids-limit 5 --cpus 1 --memory 128m" "--pids-limit 100 --cpus 1 --memory 90m"; do for v in base new; do echo "== container $c"; docker run --rm $c -e WORKERS=4 -v $B:/b:ro ubuntu:24.04 /b/pw-$v small $v 60 2>&1 | grep -v "^note\|^thread\|^$\|^OS can" | tail -3 || true; done; done
echo "-- no thread can be started (limit on processes)"; for v in base new; do (ulimit -u 1; $B/pw-$v small $v 5 2>&1 | tail -2) || true; done
