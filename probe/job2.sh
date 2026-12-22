set +e
rm -f rullst-core/examples/old_* rullst-core/examples/new_*
mkdir -p rullst-core/examples; cp probe/bench.rs rullst-core/examples/bench.rs; cp probe/closed.rs rullst-core/examples/closed.rs; cp probe/names.rs rullst-orm/tests/names_probe.rs
echo "### bench"; cargo build -q --release -p rullst-core --example bench 2>&1 | grep -E '^error' ; ./target/release/examples/bench
echo "### names"; for f in strict-sqlite strict-sqlite,redis; do cargo test -q -p rullst-orm --no-default-features --features $f --test names_probe -- --nocapture 2>&1 | grep -E 'NAMES|^error|warning: unused|test result|-->' ; done
cargo test -q -p rullst-orm --features strict-sqlite --test missing_feature_test 2>&1 | tail -4
echo "### closed"; cargo build -q -p rullst-core --example closed; X=$PWD/target/debug/examples/closed
for e in development production; do mkdir -p /tmp/c; cd /tmp/c; rm -f closed.result
 KEY=$(head -c32 /dev/urandom|base64); (RULLST_ENV=$e APP_KEY=$KEY RULLST_APP_KEY=$KEY HOST=127.0.0.1 $X 2>&1 | true) & sleep 3
 echo "CLOSED $e http $(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:3999/) result: $(cat closed.result 2>/dev/null)"; curl -s -o /dev/null -w '%{http_code}\n' http://127.0.0.1:3999/x; pkill -INT closed; sleep 2; echo "after stop: $(cat closed.result)"; pkill -KILL closed; cd - >/dev/null; done
echo "### watchdog"; cargo test -q -p cargo-rullst --no-run 2>&1 | grep ^error
BIN=$(for b in $(ls -t target/debug/deps/cargo_rullst-* $(find target/debug/build -path '*cargo*rullst*' -type f -perm -u+x 2>/dev/null) 2>/dev/null); do [ -x $b ] && [ -f $b ] && $b --list 2>/dev/null | grep -q 'interrupted_generator:' && echo $b && break; done | head -1); echo "bin $BIN"
python3 probe/wd.py $BIN
$BIN rustfmt 2>&1 | tail -5; ps -eo args | grep -c '[r]ustfmt-watchdog'
echo "### no /proc"; sudo unshare -m env PATH=$PATH HOME=$HOME bash -c "mount -t tmpfs t /proc; ls /proc | wc -l; $PWD/$BIN rustfmt 2>&1 | tail -25; $PWD/$BIN dev::process 2>&1 | grep -E 'FAILED|failed|result'"
echo "### busybox"; docker run --rm alpine sh -c 'setsid sleep 500 & sleep 0.3; P=$(pgrep -f "sleep 500"|tail -1); echo | sh -c "read -r _; kill -KILL \"-\$1\"" w $P; echo rc $?; sleep 0.2; ps | grep "[s]leep 500" || echo BUSYBOX gone'
for s in dash bash; do setsid sleep 501 & sleep 0.3; P=$(pgrep -f 'sleep 501'|tail -1); $s -c 'read -r _; kill -KILL "-$1"' w $P </dev/null; sleep .1; pgrep -f 'sleep 501' >/dev/null && echo "$s LEFT" || echo "$s gone"; done
exit 0
