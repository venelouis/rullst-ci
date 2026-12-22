set +e
cp probe/names.rs rullst-orm/tests/names_probe.rs; rm -rf probe/ex-saved
for f in strict-sqlite strict-sqlite,redis; do cargo test -p rullst-orm --no-default-features --features $f --test names_probe -- --nocapture 2>&1 | grep -E 'NAMES|^error|^warning: unu|test result|-->' ; done
docker run --rm alpine sh -c 'setsid sleep 500 & sleep 0.3; P=$(pidof sleep); echo "pid $P pgid $(cut -d" " -f5 /proc/$P/stat)"; sh -c "read -r _; kill -KILL \"-\$1\"" w $P </dev/null; echo rc $?; sleep 0.2; pidof sleep || echo BUSYBOX gone'
