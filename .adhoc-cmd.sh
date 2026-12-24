set -e
git worktree add -q --detach /tmp/cand ac882187a; mkdir -p /tmp/cand/rullst-core/examples; cp rullst-core/examples/zz_restore.rs /tmp/cand/rullst-core/examples/
gcc -shared -fPIC -O1 -o /tmp/shim.so zz-review/shim.c -ldl
CARGO_TARGET_DIR=/tmp/t1 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore
(cd /tmp/cand && CARGO_TARGET_DIR=/tmp/t2 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore)
set +e
for v in 1 2; do N=$(echo BRANCH CANDIDATE | cut -d' ' -f$v)
echo; echo "################################ $N"
python3 zz-review/drive.py /tmp/t$v/debug/examples/zz_restore /tmp/shim.so /tmp/work$v kill,fail_eio,fail_full,cancel,hook_die,hook_stay,hook_restore /tmp/res$v.json 2>&1 | cut -c1-330
python3 zz-review/window.py /tmp/res$v.json
echo "######## extra $N"; python3 zz-review/extra.py /tmp/t$v/debug/examples/zz_restore /tmp/xwork$v 2>&1 | cut -c1-420
done
CARGO_TARGET_DIR=/tmp/t1 cargo test -p rullst-core --features strict-sqlite --lib db::backup 2>&1 | grep -E 'test result|FAILED|panicked|^error'
