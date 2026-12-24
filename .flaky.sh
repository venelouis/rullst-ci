cargo test -p rullst-core --lib --no-run 2>&1 | tail -n 3
bin=$(ls -t target/debug/build/rullst-core/*/out/rullst_core-* target/debug/deps/rullst_core-* 2>/dev/null | grep -v '\.d$' | head -n 1)
count() { f=0; for i in $(seq 60); do (cd rullst-core; ../$bin --test-threads=4 "$@" > /tmp/out 2>&1) || { f=$((f+1)); grep -E "^    [a-z_:]+$" /tmp/out | sort -u; }; done; echo "$1: $f of 60 runs failed"; }
echo "== after"; count server::limits; count server::; (cd rullst-core; ../$bin an_event_another_thread | tail -n 4)
sed -i 's/let default = set_default(subscriber);/let default = set_default(subscriber); return Capturing { _default: default, _second: Dispatch::none() };/; s/#\[must_use\]/#[must_use] #[allow(unreachable_code)]/' rullst-core/src/test_logging.rs
cargo test -p rullst-core --lib --no-run 2>&1 | tail -n 3
bin=$(ls -t target/debug/build/rullst-core/*/out/rullst_core-* target/debug/deps/rullst_core-* 2>/dev/null | grep -v '\.d$' | head -n 1)
echo "== plain set_default"; count server::limits; count server::; (cd rullst-core; ../$bin an_event_another_thread | tail -n 8)
