export OLD=13.1.0-rc.1 KIND=blank
# OLD and KIND are set by the first line of the command.
set +e
NEW=13.1.0-rc.2
export RULLST_DISABLE_UPDATE_CHECK=1 RULLST_UPDATE_CHECK=0 CI=true GIT_PAGER=cat
export CARGO_TARGET_DIR=$RUNNER_TEMP/target
W=$PWD; R=$RUNNER_TEMP/rehearsal; L=$R/logs; mkdir -p "$R" "$L"
step(){ local n=$1; shift; local t=$SECONDS; "$@" >"$L/$n.log" 2>&1; local c=$?; echo "STEP $n exit=$c ($((SECONDS-t))s)"; [ $c = 0 ] || { echo "--- $n"; grep -vE '^ *(Compiling|Downloaded|Downloading|Checking|Locking|Adding) ' "$L/$n.log" | tail -${T:-25} | cut -c1-300; echo "---"; }; return $c; }
dump(){ for d in db.sqlite rullst.db; do [ -f $d ] && { echo "== $d"; sqlite3 $d .dump | sort; }; done; }
up(){ ( "$BIN" > "$L/$1.log" 2>&1 & echo $! > "$R/pid" ); for i in $(seq 20); do curl -s -o /dev/null -A Mozilla/5.0 http://127.0.0.1:3000/health && break; sleep 1; done; }
down(){ kill -TERM "$(cat "$R/pid")"; for i in $(seq 15); do kill -0 "$(cat "$R/pid")" 2>/dev/null || break; sleep 1; done; kill -9 "$(cat "$R/pid")" 2>/dev/null; }
c(){ curl -s -m 10 -A Mozilla/5.0 "$@"; }
tok(){ awk '$6=="rullst_csrf"{print $7}' "$1"; }
page_tok(){ c -b "$1" -c "$1" "http://127.0.0.1:3000$2" | grep -oE 'name="_token" value="[^"]*"' | head -1 | cut -d'"' -f4; }
post(){ local jar=$1 path=$2 t; t=$(page_tok $jar $path); shift 2; c -o "$R/body" -w '%{http_code} %{redirect_url}' -b $jar -c $jar -H 'Origin: http://127.0.0.1:3000' --data-urlencode "_token=$t" "$@" "http://127.0.0.1:3000$path"; }
account_old(){ [ $KIND = saas ] || return 0; echo "OLD register $(post $R/jar /register -d name=Ana -d email=ana@example.com --data-urlencode 'password=Correct-Horse-9-Battery')"; echo "OLD dashboard $(c -o /dev/null -w '%{http_code}' -b $R/jar http://127.0.0.1:3000/dashboard)"; }
account_new(){ [ $KIND = saas ] || return 0; echo "NEW dashboard with the old session $(c -o /dev/null -w '%{http_code}' -b $R/jar http://127.0.0.1:3000/dashboard)"; rm -f $R/jar2; echo "NEW login with the old password $(post $R/jar2 /login -d email=ana@example.com --data-urlencode 'password=Correct-Horse-9-Battery')"; echo "NEW dashboard $(c -o /dev/null -w '%{http_code}' -b $R/jar2 http://127.0.0.1:3000/dashboard)"; rm -f $R/jar3; echo "NEW wrong password $(post $R/jar3 /login -d email=ana@example.com -d password=wrong-password-1)"; }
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
 saas) G="make:resource Product;make:mfa;make:chat-session;make:mail-invoice;make:mail-dunning;make:privacy --purpose-version v1 --validity-seconds 86400 --tenant-ref main;make:pwa";;
esac
IFS=';'; i=0; for g in $G; do i=$((i+1)); unset IFS; T=6 step "gen$i-${g%% *}" "$OLDC" $g; IFS=';'; done; unset IFS
save old
echo "== pins"; grep -E '^rullst' Cargo.toml | cut -c1-150; grep -n behavior Rullst.toml
step old-test cargo test
step old-clippy cargo clippy --all-targets -- -D warnings
BIN=$CARGO_TARGET_DIR/debug/app; step old-build cargo build
step old-migrate timeout 60 "$BIN" db:migrate; T=8 step old-seed timeout 60 "$BIN" db:seed; up old-server; account_old; down; T=8 step old-backup timeout 60 "$BIN" db:backup
save old-run
find . -name '*.db*' -o -name '*.sqlite*' -o -path '*backup*' -type f | grep -v '^./.git/' | grep -v target | head
dump > "$R/dump.old"; wc -l < "$R/dump.old"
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
step new-status timeout 60 "$BIN" db:status; step new-migrate timeout 60 "$BIN" db:migrate
dump > "$R/dump.new"; diff "$R/dump.old" "$R/dump.new" > "$R/dump.diff" && echo "databases unchanged" || { echo "databases changed:"; cut -c1-200 "$R/dump.diff" | head -30; }
B=$(find storage/backups -type f -name '*.db' 2>/dev/null | head -1); [ -n "$B" ] && { echo "backup $B"; T=10 step new-restore timeout 60 "$BIN" db:restore "${B#storage/backups/}" --force; T=10 step new-restore-plain timeout 60 "$BIN" db:restore "${B#storage/backups/}"; T=10 step new-backup timeout 60 "$BIN" db:backup; dump > "$R/dump.restored"; diff "$R/dump.new" "$R/dump.restored" > "$R/d2" && echo "databases unchanged after restore" || { echo "after restore:"; cut -c1-200 "$R/d2" | head -20; }; }
up server; account_new; for u in / /health /login /products /docs /nexus; do echo "GET $u $(curl -s -o /dev/null -m 10 -A Mozilla/5.0 -w '%{http_code}' http://127.0.0.1:3000$u)"; done; down; echo "== server"; head -40 "$L/server.log" | cut -c1-220
step new-doctor "$NEWC" rullst doctor; tail -40 "$L/new-doctor.log" | cut -c1-200
step new-ai-context "$NEWC" rullst generate:ai-context --check
echo REHEARSAL-DONE
