set +e
cargo test -q -p cargo-rullst --lib --no-run
BIN=$(cargo test -p cargo-rullst --lib --no-run --message-format=json 2>/dev/null | grep -o '"executable":"[^"]*"' | tail -1 | cut -d'"' -f4)
T=$("$BIN" --list 2>/dev/null | grep -o '.*interrupted_generator' | head -1); echo "bin $BIN test $T"
grep -n "const HUNG" -A1 cargo-rullst/src/generators/rustfmt_tests.rs
V=$(grep -o 'const HUNG: &str = "[^"]*"' cargo-rullst/src/generators/rustfmt_tests.rs | cut -d'"' -f2)
mkdir -p /tmp/k; printf '#!/bin/sh\necho $$ >> /tmp/k/started\nexec sleep 98765\n' > /tmp/k/rustfmt; chmod 755 /tmp/k/rustfmt
for sig in INT TERM QUIT KILL; do left=0; : > /tmp/k/started
 for i in $(seq 250); do env "$V=/tmp/k/rustfmt" setsid "$BIN" "$T" --exact >/dev/null 2>&1 & p=$!; sleep 0.0$(printf %02d $((RANDOM%30))); kill -$sig $p 2>/dev/null; wait $p 2>/dev/null; done
 sleep 1; echo "KILLS $sig: rustfmt started $(wc -l < /tmp/k/started) times, left $(pgrep -fc 'sleep 98765'), watchdogs $(pgrep -fc rustfmt-watchdog)"; pkill -f 'sleep 98765'; done
cargo test -q -p cargo-rullst --lib rustfmt 2>&1 | tail -15; for i in 1 2 3; do cargo test -q -p cargo-rullst --lib an_interrupted 2>&1 | grep result; done; true
