export OLD=13.1.0-rc.1 KIND=blank
# OLD and KIND are set by the first line of the command.
set +e
NEW=13.1.0-rc.2
export RULLST_DISABLE_UPDATE_CHECK=1 RULLST_UPDATE_CHECK=0 CI=true GIT_PAGER=cat
export CARGO_TARGET_DIR=$RUNNER_TEMP/target
W=$PWD; R=$RUNNER_TEMP/rehearsal; L=$R/logs; mkdir -p "$R" "$L"
step(){ local n=$1; shift; local t=$SECONDS; "$@" >"$L/$n.log" 2>&1; local c=$?; echo "STEP $n exit=$c ($((SECONDS-t))s)"; [ $c = 0 ] || { echo "--- $n"; grep -vE '^ *(Compiling|Downloaded|Downloading|Checking|Locking|Adding) ' "$L/$n.log" | tail -${T:-25} | cut -c1-300; echo "---"; }; return $c; }
save(){ git add -A; git -c user.name=R -c user.email=r@example.invalid commit -qm "$1"; }
( cd "$W"; git grep -lz '13\.1\.0-rc\.1' -- '*Cargo.toml' '*Cargo.lock' | xargs -0 sed -i "s/13\.1\.0-rc\.1/$NEW/g" )
( cd "$W" && cargo --version; cd "$R" && cargo --version )
step install-old cargo install cargo-rullst --version "=$OLD" --locked --root "$R/old" & 
( cd "$W" && CARGO_TARGET_DIR=$RUNNER_TEMP/target-new step build-new cargo build -p cargo-rullst --bin cargo-rullst ) & wait
OLDC=$R/old/bin/cargo-rullst; NEWC=$RUNNER_TEMP/target-new/debug/cargo-rullst
"$NEWC" --version; cd "$R"
case $KIND in
 blank) step new "$OLDC" new app --default --blueprint blank --database sqlite --skip-initial-migration;;
 api) step new "$OLDC" new app --default --blueprint blank --api --database sqlite --skip-initial-migration;;
 saas) step new "$OLDC" new app --default --blueprint saas --skip-initial-migration;;
esac
cd app || exit 1; git init -q 2>/dev/null
case $KIND in
 blank) G="make:resource Product;auth;make:mail Welcome --welcome;make:worker Report;make:cors;make:scalar;make:middleware Audit;make:mfa;make:chat-session";;
 api) G="make:resource Product --api;make:jwt;make:scalar;make:worker Report;make:iot Sensor";;
 saas) G="make:resource Product;make:mfa;make:chat;make:mail-invoice;make:mail-dunning;make:privacy;make:pwa";;
esac
IFS=';'; i=0; for g in $G; do i=$((i+1)); unset IFS; T=6 step "gen$i-${g%% *}" "$OLDC" $g; IFS=';'; done; unset IFS
save old
echo "== pins"; grep -E '^rullst' Cargo.toml | cut -c1-150; grep -n behavior Rullst.toml
step old-test cargo test
step old-clippy cargo clippy --all-targets -- -D warnings
BIN=$CARGO_TARGET_DIR/debug/app; step old-build cargo build
step old-migrate "$BIN" db:migrate; T=8 step old-seed "$BIN" db:seed; T=8 step old-backup "$BIN" db:backup
save old-run
find . -name '*.db*' -o -name '*.sqlite*' -o -path '*backup*' -type f | grep -v '^./.git/' | grep -v target | head
DB=$(find . -name '*.db' -not -path './.git/*' -not -path '*backup*' | head -1); [ -n "$DB" ] && { cp "$DB" "$R/old.db"; sqlite3 "$DB" .schema | sort > "$R/schema.old"; for t in $(sqlite3 "$DB" .tables); do echo "$t $(sqlite3 "$DB" "select count(*) from \"$t\"")"; done > "$R/rows.old"; }
# The candidate replaces the registry through Cargo's own configuration, so
# the project's files stay as the old CLI wrote them.
mkdir -p "$CARGO_HOME" ~/.cargo; C=${CARGO_HOME:-$HOME/.cargo}/config.toml; { echo; echo '[patch.crates-io]'; for c in "$W"/rullst*/Cargo.toml; do d=$(dirname "$c"); n=$(sed -n 's/^name = "\(.*\)"/\1/p' "$c" | head -1); echo "$n = { path = \"$d\" }"; done; } >> "$C"
step plan "$NEWC" rullst upgrade --dry-run; cut -c1-400 "$L/plan.log" | head -90
step upgrade "$NEWC" rullst upgrade --keep-on-failure
echo "== files the upgrade changed"; git status --short | head -20; git diff -- '*.toml' ':!Cargo.lock' | grep -E '^[+-]' | cut -c1-160 | head -40
grep -A1 -E '^name = "rullst(-core|-orm)?"' Cargo.lock
step new-check cargo check --all-targets
echo "== warnings"; grep -A6 -E '^warning' "$L/new-check.log" | head -40
step new-test cargo test
step new-clippy cargo clippy --all-targets -- -D warnings
step new-build cargo build
step new-status "$BIN" db:status; step new-migrate "$BIN" db:migrate
[ -n "$DB" ] && { sqlite3 "$DB" .schema | sort | diff "$R/schema.old" - && echo "schema unchanged"; for t in $(sqlite3 "$DB" .tables); do echo "$t $(sqlite3 "$DB" "select count(*) from \"$t\"")"; done | diff "$R/rows.old" - && echo "rows unchanged"; }
B=$(find storage/backups -type f -name '*.db' 2>/dev/null | head -1); [ -n "$B" ] && { echo "backup $B"; T=10 step new-restore "$BIN" db:restore "${B#storage/backups/}" --force; T=10 step new-restore-plain "$BIN" db:restore "${B#storage/backups/}"; T=10 step new-backup "$BIN" db:backup; for t in $(sqlite3 "$DB" .tables); do echo "$t $(sqlite3 "$DB" "select count(*) from \"$t\"")"; done | diff "$R/rows.old" - && echo "rows unchanged after restore"; }
( "$BIN" > "$L/server.log" 2>&1 & echo $! > "$R/pid" ); sleep 8; for u in / /health /login /products /docs /nexus; do echo "GET $u $(curl -s -o /dev/null -m 10 -A Mozilla/5.0 -w '%{http_code}' http://127.0.0.1:3000$u)"; done; kill -TERM "$(cat "$R/pid")"; sleep 2; echo "== server"; head -40 "$L/server.log" | cut -c1-220
step new-doctor "$NEWC" rullst doctor; tail -40 "$L/new-doctor.log" | cut -c1-200
step new-ai-context "$NEWC" rullst generate:ai-context --check
echo REHEARSAL-DONE
