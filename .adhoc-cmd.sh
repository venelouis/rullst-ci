set +e
R=/tmp/p; mkdir -p $R
cargo build -p rullst-core --example zz_probe || exit 1
echo "== HEAD open stdout"; (cd $R; $OLDPWD/target/debug/examples/zz_probe 2>&1 | head -5)
echo "== HEAD closed stdout"; (cd $R; { sleep 1; $OLDPWD/target/debug/examples/zz_probe 2>$R/e; } | true; cat $R/e)
python3 - <<'P'
import re
p='rullst-core/src/server/builder/startup.rs'; s=open(p).read()
i=s.index('        println!(\n            "{}",\n            crate::server::project_settings::environment_notice'); j=s.index('        );\n',i)+len('        );\n')
open(p,'w').write(s[:i]+s[j:])
P
cargo build -p rullst-core --example zz_probe 2>&1 | tail -1
echo "== WITHOUT NOTICE closed stdout"; (cd $R; { sleep 1; $OLDPWD/target/debug/examples/zz_probe 2>$R/e; } | true; cat $R/e)
git checkout -q rullst-core/src/server/builder/startup.rs 2>/dev/null
cargo test -p cargo-rullst --lib rustfmt 2>&1 | tail -25
T=$(ls -t target/debug/deps/cargo_rullst-* target/debug/build/cargo-rullst/*/out/cargo_rullst-* 2>/dev/null | grep -v '\.' | head -1); echo "bin $T"
for i in $(seq 15); do $T rustfmt 2>&1 | grep "test result"; done | sort | uniq -c
echo "== SIGINT to the CLI's group"
setsid $T a_stopped_rustfmt_leaves_no_process_it_started >/dev/null 2>&1 & P=$!; sleep 1.5; kill -INT -- -$P; sleep 1; ps -eo pid,ppid,pgid,args | grep "[s]leep 60"; pkill -f "sleep 60"
for f in "" "--all-features"; do cargo test --no-fail-fast -p rullst-core -p rullst-macros -p rullst-orm-macros --test trybuild $f 2>&1 | grep -E "^test |test result|mismatch|error\b" | head -60; done
cargo test -p rullst-orm-macros --lib 2>&1 | tail -3
cargo test -p rullst-mail --all-features --lib driver 2>&1 | tail -3
cargo test -p rullst-core --lib project_settings 2>&1 | tail -3
cargo test -p cargo-rullst --lib -- deploy_doctor ai_context must_change error_report 2>&1 | tail -4
rustup toolchain install 1.96.0 --profile minimal -c clippy >/dev/null 2>&1
env -u RUSTC_WRAPPER TRYBUILD=overwrite RUSTUP_TOOLCHAIN=1.96.0 cargo test --locked -p rullst-core --all-features --test trybuild 2>&1 | grep -E "test |result|error" | head -20
git status --short | head
exit 0
