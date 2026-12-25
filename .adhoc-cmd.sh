nproc; lscpu | grep "Model name" || true
R=$PWD; git worktree add -q ../base ac882187a; mkdir -p ../bin ../base/rullst-auth/examples
cp rullst-auth/examples/zz_pw.rs ../base/rullst-auth/examples/; cp rullst-auth/Cargo.toml ../base/rullst-auth/Cargo.toml
for v in base new; do d=$R; [ $v = new ] || d=$R/../$v; (cd $d; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q -p rullst-auth --example zz_pw); cp $R/../t-$v/release/examples/zz_pw $R/../bin/pw-$v; done
B=$R/../bin; p() { timeout 150 $B/pw-$v $1 $v $2 || echo "$v $1 $2: exit $?"; }
docker pull -q ubuntu:24.04
echo "-- max_blocking_threads(1)"; for v in base new; do POOL=1 timeout 60 $B/pw-$v burst $v 100 || echo "$v exit $?"; done
echo "-- one CPU, one worker"; for r in 1 2; do for v in base new; do WORKERS=1 timeout 60 taskset -c 0 $B/pw-$v burst $v 100 || echo "$v exit $?"; done; done
for c in "--pids-limit 100 --cpus 1 --memory 128m" "--pids-limit 100 --cpus 0.25 --memory 128m" "--pids-limit 100 --cpus 1 --memory 90m" "--pids-limit 7 --cpus 1 --memory 128m" "--pids-limit 6 --cpus 1 --memory 128m" "--pids-limit 5 --cpus 1 --memory 128m"; do for v in base new; do echo "== container $c"; docker run -d --name z$v $c -e WORKERS=4 -v $B:/b:ro ubuntu:24.04 /b/pw-$v small $v 60 > /dev/null; timeout 45 docker wait z$v || echo "NOT FINISHED after 45 s"; docker logs z$v 2>&1 | grep -v "^note\|^$" | sed 's/([0-9]*) panicked/panicked/' | sort | uniq -c | sort -rn | cut -c1-260 | head -4 || true; docker rm -f z$v > /dev/null; done; done
