set +e
cargo test -q -p cargo-rullst --no-run 2>&1 | grep ^error
BIN=$(for b in $(find target/debug -path '*cargo*rullst*' -type f -perm -u+x); do $b --list 2>/dev/null | grep -q 'interrupted_generator:' && echo $b && break; done | head -1); echo "bin $BIN"
sed -i 's/range(80)/range(200)/' probe/wd.py
python3 probe/wd.py $BIN; $BIN rustfmt 2>&1 | tail -3; echo "watchdogs left $(ps -eo args | grep -c '[r]ustfmt-watchdog')"
docker run --rm alpine sh -c 'setsid sh -c "sleep 500 & echo | { read -r _; kill -KILL 0; }"; sleep 0.3; pidof sleep || echo BUSYBOX gone'
exit 0
