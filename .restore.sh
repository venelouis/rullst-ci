set -e
git worktree add -q --detach /tmp/old 3ac7363f6; mkdir -p /tmp/old/rullst-core/examples; cp rullst-core/examples/zz_restore.rs /tmp/old/rullst-core/examples/
gcc -shared -fPIC -O1 -o /tmp/shim.so zz-review/shim.c -ldl
CARGO_TARGET_DIR=/tmp/t1 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore 2>&1 | tail -40
(cd /tmp/old && CARGO_TARGET_DIR=/tmp/t2 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore 2>&1 | tail -40)
set +e
for v in 1 2; do N=$(echo NOW REVIEWED | cut -d' ' -f$v)
echo; echo "################################ $N kill"
ONLY=header_keep,header_nokeep,empty_keep,empty_nokeep,pages_keep,hotpages_keep python3 zz-review/drive.py /tmp/t$v/debug/examples/zz_restore /tmp/shim.so /tmp/work$v kill,fail_eio,fail_full,cancel,hook_die,hook_stay /tmp/res$v.json 2>&1 | cut -c1-420
echo "######## extra $N"; python3 zz-review/extra.py /tmp/t$v/debug/examples/zz_restore /tmp/xwork$v 2>&1 | cut -c1-500
done
