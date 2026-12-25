set -e
gcc -shared -fPIC -O1 -o /tmp/shim.so zz-review/shim.c -ldl
git worktree add -q --detach /tmp/old 34ca401c1; mkdir -p /tmp/old/rullst-core/examples; cp rullst-core/examples/zz_restore.rs /tmp/old/rullst-core/examples/
CARGO_TARGET_DIR=/tmp/t1 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore
(cd /tmp/old && CARGO_TARGET_DIR=/tmp/t2 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore)
set +e
for v in 1 2; do echo "#### $(echo a59e990bc 34ca401c1 | cut -d' ' -f$v)"; ONLY=empty_keep,empty_nokeep,header_keep,header_nokeep python3 zz-review/drive.py /tmp/t$v/debug/examples/zz_restore /tmp/shim.so /tmp/work$v hook_die,hook_stay /tmp/res$v.json > /tmp/o 2>&1; python3 zz-review/window.py /tmp/res$v.json | cut -c1-400; done
