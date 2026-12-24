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
for v in base new pool; do build $v rullst-ai; done
for v in base new; do build $v rullst-security; done
for r in 1 2 3; do for v in base new pool; do $B/rullst-ai-$v lat $v; done; done
for r in 1 2; do for v in base new pool; do $B/rullst-ai-$v steady $v 2100; done; done
for v in base new; do $B/rullst-ai-$v steady $v 60; done
for r in 1 2; do for v in base new; do for k in "1 1" "8 1" "32 1" "8 16"; do $B/rullst-ai-$v fair $v $k; done; done; done
for v in base new; do for n in 100 400; do $B/rullst-ai-$v mem $v $n; done; done
for v in base new; do $B/rullst-ai-$v deadline $v; $B/rullst-ai-$v cancel $v; done
for v in base new; do $B/rullst-security-$v fair $v; done
for v in base new; do $B/rullst-ai-$v nothread $v; done
docker pull -q ubuntu:24.04
for v in base new; do echo "== container: 1 CPU, 128 MB, 14 processes, $v"; for c in "steady $v 2100" "fair $v 8 1 10"; do docker run --rm --cpus 1 --memory 128m --pids-limit 14 -e WORKERS=1 -v $B:/b:ro ubuntu:24.04 /b/rullst-ai-$v $c; done; done
for v in base new; do echo "== container: 0.25 CPU, 6 processes, $v"; docker run --rm --cpus 0.25 --memory 128m --pids-limit 6 -e WORKERS=2 -v $B:/b:ro ubuntu:24.04 /b/rullst-ai-$v steady $v 2100; done
