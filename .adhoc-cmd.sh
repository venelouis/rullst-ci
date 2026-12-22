# The text printed is the same as before, and the tests fail on the old code.
cargo test -q -p rullst-orm --features drivers-all --test closed_stdout_test
git worktree add -q ../base 79e581670
for f in rullst-orm/tests/closed_stdout_test.rs rullst-security/tests/audit_closed_stdout.rs rullst-core/tests/closed_stdout.rs rullst-auth/tests/app_key_resolution.rs; do cp $f ../base/$f; done
run() { (cd $1; mkdir -p /tmp/$2; export RULLST_TEST_CLOSED_STDOUT_DIRECTORY=1
  exe=$(cargo test -p rullst-orm --features drivers-all --test closed_stdout_test --no-run --message-format=json 2>/dev/null | grep -o '"executable":"[^"]*closed_stdout_test[^"]*"' | tail -1 | cut -d'"' -f4)
  cd /tmp/$2; $exe orm_process --exact --nocapture --test-threads=1 </dev/null > /tmp/$2.txt); }
run $PWD new; run $PWD/../base old
diff /tmp/old.txt /tmp/new.txt && echo "SAME TEXT: $(wc -l < /tmp/new.txt) lines"; cat /tmp/new.txt
cd ../base
for t in "-p rullst-orm --features drivers-all --test closed_stdout_test" "-p rullst-security --all-features --test audit_closed_stdout" "-p rullst-core --all-features --test closed_stdout" "-p rullst-auth --all-features --test app_key_resolution"; do
  echo "== old code: $t"; cargo test $t 2>&1 | grep -E "^test |^error" || true; done
