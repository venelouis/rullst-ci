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
( $B/rullst-ai-base diff x 30000 > ../d-base; $B/rullst-ai-new diff x 30000 > ../d-new ) 2>&1
cmp ../d-base ../d-new && echo "AI verdicts identical: $(wc -l < ../d-new) rows"; diff ../d-base ../d-new | head -20 || true
awk '{print ($2>2048)}' ../d-new | sort | uniq -c
$B/rullst-security-base diff x 6000 > ../s-base; $B/rullst-security-new diff x 6000 > ../s-new
cmp ../s-base ../s-new && echo "prompt filter answers identical: $(wc -l < ../s-new) rows"; diff ../s-base ../s-new | head || true
awk '{print ($2>65536), $3, $6}' ../s-new | sort | uniq -c
for v in base new; do $B/rullst-ai-$v polls $v; done
for v in base new; do $B/rullst-security-$v polls $v; done
$B/rullst-ai-new stack; RUST_MIN_STACK=400000 $B/rullst-ai-new stack || true
for v in new pool; do $B/rullst-ai-$v deadlock $v; done
