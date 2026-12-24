set -e
git worktree add -q --detach /tmp/fix 3ac7363f6; mkdir -p /tmp/fix/rullst-core/examples; cp rullst-core/examples/zz_restore.rs /tmp/fix/rullst-core/examples/; P=$PWD
(cd /tmp/fix && git apply $P/zz-review/fix.patch)
gcc -shared -fPIC -O1 -o /tmp/shim.so zz-review/shim.c -ldl
(cd /tmp/fix && CARGO_TARGET_DIR=/tmp/t3 cargo test -p rullst-core --features strict-sqlite --lib db::backup 2>&1 | grep -E 'test result|FAILED|panicked|^error')
(cd /tmp/fix && CARGO_TARGET_DIR=/tmp/t3 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore)
set +e
echo "################################ PATCHED kill"
python3 zz-review/drive.py /tmp/t3/debug/examples/zz_restore /tmp/shim.so /tmp/work3 kill,fail_eio,fail_full,cancel,hook_die,hook_stay /tmp/res3.json 2>&1 | cut -c1-420
echo "######## extra PATCHED"; python3 zz-review/extra.py /tmp/t3/debug/examples/zz_restore /tmp/xwork3 2>&1 | cut -c1-500 | head -40
