set -e
git worktree add -q --detach /tmp/cand ac882187a
cp rullst-core/examples/zz_restore.rs /tmp/cand/rullst-core/examples/ 2>/dev/null || { mkdir -p /tmp/cand/rullst-core/examples; cp rullst-core/examples/zz_restore.rs /tmp/cand/rullst-core/examples/; }
gcc -shared -fPIC -O1 -o /tmp/shim.so zz-review/shim.c -ldl
CARGO_TARGET_DIR=/tmp/t1 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore 2>&1 | tail -20
(cd /tmp/cand && CARGO_TARGET_DIR=/tmp/t2 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore 2>&1 | tail -20)
ls -la /tmp/t1/debug/examples/zz_restore /tmp/t2/debug/examples/zz_restore
set +e
for m in kill,fail_eio,fail_full,cancel hook_die,hook_stay,hook_restore; do
for v in 1 2; do
echo; echo "################################ $([ $v = 1 ] && echo BRANCH || echo CANDIDATE) $m"
python3 zz-review/drive.py /tmp/t$v/debug/examples/zz_restore /tmp/shim.so /tmp/work$v $m /tmp/res$v.json 2>&1 | cut -c1-420
done; done
