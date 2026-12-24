set -e
for w in cand fix; do git worktree add -q --detach /tmp/$w $([ $w = cand ] && echo ac882187a || echo 3ac7363f6); mkdir -p /tmp/$w/rullst-core/examples; cp rullst-core/examples/zz_restore.rs /tmp/$w/rullst-core/examples/; done
(cd /tmp/fix && git apply $OLDPWD/zz-review/fix.patch && git diff --stat)
gcc -shared -fPIC -O1 -o /tmp/shim.so zz-review/shim.c -ldl
CARGO_TARGET_DIR=/tmp/t1 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore
(cd /tmp/cand && CARGO_TARGET_DIR=/tmp/t2 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore)
(cd /tmp/fix && CARGO_TARGET_DIR=/tmp/t3 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore)
set +e
for v in 1 2 3; do N=$(echo BRANCH CANDIDATE PATCHED | cut -d' ' -f$v)
echo; echo "################################ $N kill"
ONLY=header_keep,header_nokeep,empty_keep,empty_nokeep,pages_keep,hotpages_keep python3 zz-review/drive.py /tmp/t$v/debug/examples/zz_restore /tmp/shim.so /tmp/work$v kill,fail_eio,fail_full,cancel,hook_die,hook_stay /tmp/res$v.json 2>&1 | cut -c1-420
echo "######## extra $N"; python3 zz-review/extra.py /tmp/t$v/debug/examples/zz_restore /tmp/xwork$v 2>&1 | cut -c1-500
done
echo "######## the author's tests on the patched tree"
(cd /tmp/fix && CARGO_TARGET_DIR=/tmp/t3 cargo test -p rullst-core --features strict-sqlite --lib db::backup 2>&1 | grep -E 'test result|FAILED|panicked|^error')
