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
git worktree add -q ../short 08e4cba87; cp -r rullst-ai/examples ../short/rullst-ai/; cp rullst-ai/examples/zz_short.rs.txt ../short/rullst-ai/src/ai/guardrails/off_worker.rs
for v in base new short; do build $v rullst-ai; done
for r in 1 2; do for k in "0 1" "8 1" "32 1" "8 16"; do for v in base new short; do timeout 300 $B/rullst-ai-$v open $v $k || true; done; done; done
for v in short; do timeout 120 $B/rullst-ai-$v unpolled $v 1; for n in 1 2 3 4 5 6 7; do timeout 60 $B/rullst-ai-$v deadlock $v $n || true; done; $B/rullst-ai-$v cancel $v; $B/rullst-ai-$v deadline $v; $B/rullst-ai-$v steady $v; done
$B/rullst-ai-base diff x 12000 > ../d-base; $B/rullst-ai-short diff x 12000 > ../d-new; cmp ../d-base ../d-new && echo "verdicts identical"
