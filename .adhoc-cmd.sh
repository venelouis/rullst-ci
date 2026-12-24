set -e
nproc; lscpu | grep "Model name" || true
R=$PWD
git worktree add -q ../base ac882187a
git worktree add -q ../pool 08e4cba87
for v in base pool; do cp -r rullst-ai/examples ../$v/rullst-ai/; cp -r rullst-security/examples ../$v/rullst-security/; done
python3 - ../pool/rullst-ai/src/ai/guardrails/off_worker.rs <<'PY'
import sys,re
p=sys.argv[1]; s=open(p).read()
a=s.index("    let started = std::thread::Builder::new()"); b=s.index("/// The error for a text whose reading did not finish")
s=s[:a]+"""    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let result = read(&Caller(&|| !reply.is_closed()));
        let _ = reply.send(result);
    });
    verdict.await.map_err(|_| unread())
}

"""+s[b:]
open(p,"w").write(s)
PY
mkdir -p ../bin
build() { # variant crate
  d=$R; [ $1 = new ] || d=$R/../$1
  (cd $d; CARGO_TARGET_DIR=$R/../t-$1 cargo build --release -q --example zz_rv -p $2; cp $R/../t-$1/release/examples/zz_rv $R/../bin/$2-$1)
}
B=$R/../bin
git worktree add -q ../queue 08e4cba87; cp -r rullst-ai/examples ../queue/rullst-ai/; cp rullst-ai/examples/zz_queue.rs.txt ../queue/rullst-ai/src/ai/guardrails/off_worker.rs
for v in base new queue pool; do build $v rullst-ai; done
for v in base new queue; do for n in 0 1 2; do for r in 1 2 3; do timeout 120 $B/rullst-ai-$v unpolled $v $n || true; done; done; done
echo "-- one CPU"; for v in base new queue; do for n in 0 1; do WORKERS=1 timeout 120 taskset -c 0 $B/rullst-ai-$v unpolled $v $n || true; done; done
for n in 1 2 3 4 5 6 7; do for v in base new queue pool; do timeout 60 $B/rullst-ai-$v deadlock $v $n || true; done; done
$B/rullst-ai-base diff x 30000 > ../d-base; $B/rullst-ai-queue diff x 30000 > ../d-q; cmp ../d-base ../d-q && echo "queue variant: verdicts identical"
for r in 1 2 3; do for v in base new queue; do $B/rullst-ai-$v lat $v; done; done
for r in 1 2; do for v in base new queue; do $B/rullst-ai-$v steady $v 2100; done; done
for v in base new queue; do $B/rullst-ai-$v fair $v 8 1; $B/rullst-ai-$v nothread $v; done
