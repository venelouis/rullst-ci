set +e
cargo clippy -q -p rullst-macros -p rullst-core -p rullst-mail -p rullst-orm --all-features --all-targets -- -D warnings; echo "clippy all $?"
for f in strict-sqlite strict-postgres strict-mysql drivers-all; do cargo clippy -q -p rullst-orm --no-default-features --features $f --all-targets -- -D warnings; echo "clippy orm $f $?"; done
cargo test -p rullst-orm --no-default-features --features strict-sqlite --test driver_contract_sqlite 2>&1 | grep -E "result|FAILED"
cargo test -p rullst-core --all-features --test closed_stdout --test memoize_left_out_parts --test memoize_functions 2>&1 | grep -E "^test |result|panicked"
cargo test -p rullst-mail --all-features --test log_driver_closed_stdout --lib drivers::log 2>&1 | grep -E "^test |result|panicked"
echo "=== with the old macros (both must fail)"
sed -i 's/crate::server::console::stderr_line(format_args!(/eprintln!((/; ' rullst-core/src/telemetry.rs
python3 - <<'P'
p='rullst-core/src/telemetry.rs'; s=open(p).read()
i=s.index("eprintln!(("); j=s.index("));",i); s=s[:i]+"eprintln!("+s[i+len("eprintln!(("):j]+");"+s[j+3:]; open(p,'w').write(s)
p='rullst-mail/src/drivers/log.rs'; s=open(p).read()
s=s.replace("let _ = writeln!(\n            std::io::stdout(),","println!("); open(p,'w').write(s)
P
git diff --stat
cargo test -p rullst-core --all-features --test closed_stdout 2>&1 | grep -E "^test |result|^error" 
cargo test -p rullst-mail --all-features --test log_driver_closed_stdout 2>&1 | grep -E "^test |result|^error"
true
