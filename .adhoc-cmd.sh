set +e; W=$PWD; R=$RUNNER_TEMP/e; mkdir -p $R; export RULLST_DISABLE_UPDATE_CHECK=1 CI=true CARGO_TARGET_DIR=$RUNNER_TEMP/target
cargo --version; cargo build -p cargo-rullst --bin cargo-rullst 2>&1 | tail -1; C=$CARGO_TARGET_DIR/debug/cargo-rullst; cp $C $R/cli
C2=${CARGO_HOME:-$HOME/.cargo}/config.toml; { echo; echo '[patch.crates-io]'; for c in "$W"/rullst*/Cargo.toml; do d=$(dirname "$c"); n=$(sed -n 's/^name = "\(.*\)"/\1/p' "$c" | head -1); echo "$n = { path = \"$d\" }"; done; } >> "$C2"
cd $R; ./cli new app --default --blueprint saas --skip-initial-migration >/dev/null 2>&1; cd app; git init -q; ../cli make:mfa >/dev/null 2>&1; echo "mfa $?"; ../cli make:jwt > /dev/null 2>&1; echo "jwt $?"
cargo clippy --all-targets -- -D warnings 2>&1 | grep -vE 'patch|Compiling|Checking|Download' | tail -12
cargo test 2>&1 | grep -E 'test result|FAILED|panicked'
B=$CARGO_TARGET_DIR/debug/app; cargo build 2>&1 | tail -1; $B db:migrate 2>&1 | tail -1
serve(){ timeout 12 "$B" > $R/s.log 2>&1 & sleep 7; echo "GET / $(curl -s -o /dev/null -m 4 -A Mozilla/5.0 -w '%{http_code}' http://127.0.0.1:3000/)"; wait; grep -E 'WARN|environment|rror|billing' $R/s.log | cut -c1-260 | head -6; }
echo "== development"; serve
cp .env $R/env; sed -i 's/^RULLST_ENV=.*/RULLST_ENV=production/' .env; grep -c RULLST_ENV=production .env; echo "== production only in .env, billing not configured"; serve; cp $R/env .env
echo "== mfa reset, URL only in Rullst.toml"; grep -n '^url\|^\[database' Rullst.toml; $B admin:mfa-reset member@example.com; echo "exit $?"; sed -i '/^DATABASE_URL=/d' .env; grep -c DATABASE_URL .env; $B admin:mfa-reset member@example.com; echo "exit $?"
mv Rullst.toml $R/; $B admin:mfa-reset member@example.com; echo "exit $?"; mv $R/Rullst.toml .; echo 'broken = [' >> Rullst.toml; $B admin:mfa-reset member@example.com; echo "exit $?"
