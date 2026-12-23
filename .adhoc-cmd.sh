export DB='sqlite' NEWARGS='--blueprint saas' G='make:oauth google;make:oauth github;make:mfa;make:privacy --purpose-version v1 --validity-seconds 86400 --tenant-ref main;make:age-gate --minimum-age 18 --policy-version v1 --tenant-ref main --replay-store sqlite;make:chat;make:resource Product;make:resource Invoice --api;make:chat-session;make:mail-invoice;make:mail-dunning;make:pwa;make:jwt;make:cors;make:scalar;make:worker Report;add ai;add browser-tests;ui add --all;generate:openapi'
set +e
export RULLST_DISABLE_UPDATE_CHECK=1 RULLST_UPDATE_CHECK=0 CI=true GIT_PAGER=cat
export CARGO_TARGET_DIR=$RUNNER_TEMP/target
W=$PWD; R=$RUNNER_TEMP/g; L=$R/logs; mkdir -p "$L"
NEW=13.1.0-rc.2
( cd "$W"; git grep -lz '13\.1\.0-rc\.1' -- '*Cargo.toml' '*Cargo.lock' | xargs -0 sed -i "s/13\.1\.0-rc\.1/$NEW/g" )
step(){ local n=$1; shift; local t=$SECONDS; "$@" >"$L/$n.log" 2>&1; local c=$?; echo "STEP $n exit=$c ($((SECONDS-t))s)"; if [ $c != 0 ] || [ -n "$SHOW" ]; then echo "--- $n"; grep -vE '^ *(Compiling|Downloaded|Downloading|Checking|Locking|Adding) ' "$L/$n.log" | tail -${T:-60} | cut -c1-300; echo "---"; fi; return $c; }
case $DB in postgres) docker run -d --name pg -e POSTGRES_PASSWORD=pw -e POSTGRES_DB=app -p 5432:5432 postgres:17 >/dev/null; URL=postgres://postgres:pw@127.0.0.1:5432/app;; mysql) docker run -d --name my -e MYSQL_ROOT_PASSWORD=pw -e MYSQL_DATABASE=app -p 3306:3306 mysql:8.4 >/dev/null; URL=mysql://root:pw@127.0.0.1:3306/app;; esac
CARGO_TARGET_DIR=$RUNNER_TEMP/target-new step build-new cargo build -p cargo-rullst --bin cargo-rullst || exit 1
C=$RUNNER_TEMP/target-new/debug/cargo-rullst
cd "$R"; mkdir -p ~/.cargo; { echo; echo '[patch.crates-io]'; for c in "$W"/rullst*/Cargo.toml; do d=$(dirname "$c"); n=$(sed -n 's/^name = "\(.*\)"/\1/p' "$c" | head -1); echo "$n = { path = \"$d\" }"; done; } >> ${CARGO_HOME:-$HOME/.cargo}/config.toml
step new "$C" new app --default $NEWARGS --skip-initial-migration || exit 1
cd app; git init -q 2>/dev/null; sv(){ git add -A; git -c user.name=R -c user.email=r@e.invalid commit -qm "$1"; }; sv new
[ -n "$URL" ] && { grep -n DATABASE .env .env.example; sed -i "s#^DATABASE_URL=.*#DATABASE_URL=$URL#" .env; }
IFS=';'; i=0; for g in $G; do i=$((i+1)); unset IFS; T=8 SHOW=1 step "gen$i-$(echo $g | tr ' /:' '___' | cut -c1-30)" "$C" $g; git diff --quiet || true; sv "$g"; IFS=';'; done; unset IFS
echo "== tree"; git ls-files | grep -v '^\(static\|assets\)' | tr '\n' ' '; echo; echo "== toml"; cat Cargo.toml Rullst.toml | grep -v '^#' | grep -v '^$'
step fmt cargo fmt --check
step check cargo check --all-targets
echo "== warnings"; grep -A6 -E '^warning' "$L/check.log" | head -60
T=100 step test cargo test; grep -E '^test result|FAILED|panicked' "$L/test.log" | sort | uniq -c
step clippy cargo clippy --all-targets -- -D warnings
step release cargo build
BIN=$CARGO_TARGET_DIR/debug/app
step migrate timeout 60 "$BIN" db:migrate; step seed timeout 60 "$BIN" db:seed; step status timeout 60 "$BIN" db:status
step audit "$C" audit --idor
SHOW=1 T=60 step doctor "$C" doctor
SHOW=1 T=40 step upgrade-dry "$C" upgrade --dry-run --all-rules
SHOW=1 T=20 step aictx "$C" generate:ai-context
T=20 step aictx-check "$C" generate:ai-context --check
( "$BIN" > "$L/server.log" 2>&1 & echo $! > $R/pid ); for i in $(seq 20); do curl -s -o /dev/null -A Mozilla/5.0 http://127.0.0.1:3000/health && break; sleep 1; done
for u in / /health /login /register /dashboard /products /products/new /docs /nexus /account/security /account/privacy /privacy /age /chat /rooms /auth/github /auth/google /billing /studio /manifest.webmanifest /sw.js /api/products /nope; do echo "GET $u $(curl -s -o $R/b -m 10 -A Mozilla/5.0 -w '%{http_code} %{redirect_url} %{size_download}' http://127.0.0.1:3000$u)"; done
for u in /products /products/1/delete /login /register /logout /api/messages /billing/checkout /dashboard /chat; do echo "POST-nocsrf $u $(curl -s -o $R/b -m 10 -A Mozilla/5.0 -d a=b -w '%{http_code} %{redirect_url}' http://127.0.0.1:3000$u) $(head -c 100 $R/b | tr '\n' ' ')"; done
for u in /products /products/1 /api/products /api/messages; do for m in POST PUT DELETE; do echo "$m csrf-pair $u $(curl -s -o $R/b -m 10 -A Mozilla/5.0 -X $m -H 'Content-Type: application/json' -H "Cookie: rullst_csrf=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" -H 'X-CSRF-Token: AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA' -H 'Origin: http://127.0.0.1:3000' -d '{"name":"x"}' -w '%{http_code}' http://127.0.0.1:3000$u) $(head -c 120 $R/b | tr '\n' ' ')"; done; done
kill -TERM $(cat $R/pid); echo "== server"; head -60 "$L/server.log" | cut -c1-240
echo "== production start"; RULLST_ENV=production timeout 15 "$BIN" 2>&1 | head -30 | cut -c1-300
echo GEN-DONE
