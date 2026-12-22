set +e; rc=0; ck(){ r=$?; echo "== $1 $r"; [ $r = 0 ] || rc=1; }
f(){ grep -vE '^(test .* ok$| *(Compiling|Downloaded|Downloading|Checking) )' ; }
set -o pipefail
cargo fmt --all --check; ck fmt
cargo test -p cargo-rullst --lib 2>&1 | f | tail -60; ck lib
cargo test -p cargo-rullst --test generated_upgrade_review --test oauth_scaffold_cli --test mail_scaffold_cli 2>&1 | f | tail -60; ck scaffolds
cargo clippy -p cargo-rullst --all-targets -- -D warnings 2>&1 | f | tail -40; ck clippy
exit $rc
