set -e
git worktree add -q --detach /tmp/cand ac882187a
mkdir -p /tmp/cand/rullst-core/examples; cp rullst-core/examples/zz_restore.rs /tmp/cand/rullst-core/examples/
CARGO_TARGET_DIR=/tmp/t1 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore
(cd /tmp/cand && CARGO_TARGET_DIR=/tmp/t2 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore)
gcc -shared -fPIC -O1 -o /tmp/shim.so zz-review/shim.c -ldl
set +e
for v in 1 2; do echo; echo "################ $([ $v = 1 ] && echo BRANCH || echo CANDIDATE)"; python3 zz-review/extra.py /tmp/t$v/debug/examples/zz_restore /tmp/xwork$v 2>&1 | cut -c1-700; done
